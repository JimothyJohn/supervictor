//! Wired Ethernet uplink for the Waveshare ESP32-P4-ETH (the P4's EMAC +
//! IP101GRI over RMII), on esp-hal's own Ethernet driver. Pin map and the
//! reasons behind it: [`crate::board::p4_eth`].
//!
//! Bring-up sequence:
//!
//! 1. Pulse the PHY reset line and wait for it to settle. The PHY runs from
//!    its own crystal and drives the 50 MHz reference into GPIO50, so the
//!    MAC has no clock until the PHY is out of reset.
//! 2. `Ethernet::new`: pad muxing, MAC/DMA reset, then the PHY over MDIO
//!    (address found by scanning the bus, soft reset, auto-negotiation).
//! 3. Async mode (binds the EMAC interrupt) and the embassy-net stack with
//!    DHCP. The driver reports link state to embassy-net itself, so unlike
//!    the classic-ESP32 path nothing here polls the PHY or starts DHCP;
//!    [`eth_status_task`] only puts link and lease changes on the console.

use embassy_net::{Config, Runner, Stack, StackResources};
use esp_hal::delay::Delay;
use esp_hal::ethernet::clock::ExternalRefClock;
use esp_hal::ethernet::phy::generic::GenericPhy;
use esp_hal::ethernet::{Ethernet, EthernetDmaStorage, RmiiPinBundle};
use esp_hal::gpio::Output;
use esp_hal::peripherals::{
    ETH, GPIO28, GPIO29, GPIO30, GPIO31, GPIO34, GPIO35, GPIO49, GPIO50, GPIO52,
};
use esp_hal::Async;
use static_cell::{ConstStaticCell, StaticCell};

use crate::board::p4_eth as board;
use crate::config::{EMAC_RX_FRAMES, EMAC_TX_FRAMES};

pub use esp_hal::ethernet::Error;

/// embassy-net driver over the EMAC.
pub type EthDriver = Ethernet<'static, Async, GenericPhy>;

/// The RMII and management pins, typed so a wrong pad is a compile error.
/// GPIO numbers are the board's ([`crate::board::p4_eth`]).
pub struct Pins {
    /// 50 MHz reference clock from the PHY.
    pub ref_clk: GPIO50<'static>,
    /// Receive data 0.
    pub rxd0: GPIO29<'static>,
    /// Receive data 1.
    pub rxd1: GPIO30<'static>,
    /// Carrier sense / receive data valid.
    pub crs_dv: GPIO28<'static>,
    /// Transmit data 0.
    pub txd0: GPIO34<'static>,
    /// Transmit data 1.
    pub txd1: GPIO35<'static>,
    /// Transmit enable.
    pub tx_en: GPIO49<'static>,
    /// Management clock.
    pub mdc: GPIO31<'static>,
    /// Management data.
    pub mdio: GPIO52<'static>,
}

// DMA descriptor rings and frame buffers (about 1.5 KB per slot). Const
// initialised so the block is never built on the stack.
static DMA: ConstStaticCell<EthernetDmaStorage<EMAC_RX_FRAMES, EMAC_TX_FRAMES>> =
    ConstStaticCell::new(EthernetDmaStorage::new());
// Three sockets, as on every other interface: TCP uplink + DNS + slack.
static NET_RESOURCES: StaticCell<StackResources<3>> = StaticCell::new();

/// Output backend for the vendored C printf shim (`csrc/printf.c`) that
/// builds without a radio blob link for mbedtls (build.rs decides).
#[no_mangle]
extern "C" fn _putchar(c: u8) {
    esp_println::print!("{}", c as char);
}

/// Bring up the PHY and the EMAC and build the embassy-net stack.
///
/// `phy_reset` must be the GPIO51 output; `seed` feeds embassy-net's TCP
/// sequence randomness. Returns the stack and its runner (spawn
/// [`eth_net_task`] with it).
pub fn init(
    eth: ETH<'static>,
    pins: Pins,
    mut phy_reset: Output<'static>,
    seed: u64,
) -> Result<(Stack<'static>, Runner<'static, EthDriver>), Error> {
    let delay = Delay::new();

    // 1. Hardware reset of the PHY. The line then has to stay high for the
    //    life of the program, and dropping an esp-hal `Output` releases the
    //    pad: leak it.
    phy_reset.set_low();
    delay.delay_millis(board::PHY_RESET_HOLD_MS);
    phy_reset.set_high();
    delay.delay_millis(board::PHY_RESET_SETTLE_MS);
    core::mem::forget(phy_reset);

    // 2. MAC + PHY. The efuse base MAC is factory-programmed.
    let mut base_mac = [0u8; 6];
    base_mac.copy_from_slice(esp_hal::efuse::base_mac_address().as_bytes());
    let mac = board::ethernet_mac(base_mac);
    let eth = Ethernet::new(
        eth,
        DMA.take(),
        mac,
        GenericPhy::new_auto(),
        RmiiPinBundle {
            clock: ExternalRefClock::new(pins.ref_clk),
            rxd0: pins.rxd0,
            rxd1: pins.rxd1,
            rx_dv: pins.crs_dv,
            txd0: pins.txd0,
            txd1: pins.txd1,
            tx_en: pins.tx_en,
            mdc: pins.mdc,
            mdio: pins.mdio,
        },
    )?
    .into_async();

    // 3. embassy-net with DHCP; it starts when the driver reports link-up.
    let (stack, runner) = embassy_net::new(
        eth,
        Config::dhcpv4(Default::default()),
        NET_RESOURCES.init(StackResources::new()),
        seed,
    );
    esp_println::println!(
        "Ethernet MAC {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}, PHY answered on MDIO",
        mac[0],
        mac[1],
        mac[2],
        mac[3],
        mac[4],
        mac[5]
    );
    Ok((stack, runner))
}

/// Console lines for link and DHCP changes: with no cable in the jack the
/// board is otherwise silent about why it never uplinks.
#[embassy_executor::task]
pub async fn eth_status_task(stack: Stack<'static>) -> ! {
    loop {
        if !stack.is_link_up() {
            esp_println::println!("Ethernet link down — waiting for a cable / link partner");
            stack.wait_link_up().await;
        }
        esp_println::println!("Ethernet link up — waiting for DHCP");
        stack.wait_config_up().await;
        if let Some(config) = stack.config_v4() {
            esp_println::println!("DHCP acquired: {}", config.address);
        }
        stack.wait_link_down().await;
    }
}

/// Drives the Embassy network stack (packet rx/tx) for the Ethernet interface.
#[embassy_executor::task]
pub async fn eth_net_task(mut runner: Runner<'static, EthDriver>) -> ! {
    runner.run().await
}
