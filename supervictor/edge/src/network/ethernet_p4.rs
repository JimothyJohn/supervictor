//! Wired Ethernet uplink for the Waveshare ESP32-P4-ETH (the P4's EMAC +
//! IP101GRI over RMII), on esp-hal's own Ethernet driver. Pin map and the
//! reasons behind it: [`crate::board::p4_eth`].
//!
//! Also the uplink of the Helmsman node-s31-poe (`board-s31-poe`): the same
//! PHY circuit on the ESP32-S31's EMAC, pins in [`crate::board::s31_poe`].
//! GPIO numbers in the text below are the P4 board's.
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
use esp_hal::ethernet::mac::{LinkState, Speed};
use esp_hal::ethernet::phy::generic::GenericPhy;
use esp_hal::ethernet::phy::{MdioBus, Phy, PhyError};
use esp_hal::ethernet::{Ethernet, EthernetDmaStorage, RmiiPinBundle};
use esp_hal::gpio::Output;
use esp_hal::peripherals::ETH;
use esp_hal::Async;
use static_cell::{ConstStaticCell, StaticCell};

use pads::{board, CrsDv, Mdc, Mdio, RefClk, Rxd0, Rxd1, TxEn, Txd0, Txd1};

/// The board's pads by the signal each carries (Waveshare ESP32-P4-ETH).
#[cfg(feature = "board-p4-eth")]
mod pads {
    pub use crate::board::p4_eth as board;
    pub use esp_hal::peripherals::{
        GPIO28 as CrsDv, GPIO29 as Rxd0, GPIO30 as Rxd1, GPIO31 as Mdc, GPIO34 as Txd0,
        GPIO35 as Txd1, GPIO49 as TxEn, GPIO50 as RefClk, GPIO52 as Mdio,
    };
}
/// The board's pads by the signal each carries (Helmsman node-s31-poe).
#[cfg(feature = "board-s31-poe")]
mod pads {
    pub use crate::board::s31_poe as board;
    pub use esp_hal::peripherals::{
        GPIO12 as TxEn, GPIO13 as RefClk, GPIO15 as CrsDv, GPIO16 as Mdc, GPIO17 as Mdio,
        GPIO18 as Rxd1, GPIO19 as Rxd0, GPIO8 as Txd0, GPIO9 as Txd1,
    };
}
use crate::config::{EMAC_RX_FRAMES, EMAC_TX_FRAMES};

pub use esp_hal::ethernet::Error;

/// The EMAC as esp-hal drives it.
type Emac = Ethernet<'static, Async, LoggedPhy>;

/// embassy-net driver over the EMAC: esp-hal's, with transmit checksums
/// computed in software.
///
/// esp-hal 1.2.2 tells the stack that the hardware inserts every checksum.
/// On the P4 that held for small frames only (bench, 2026-11-24): a TCP SYN
/// and an 8-byte UDP probe were answered, while anything over roughly 250
/// bytes that needs a TCP or ICMP checksum never reached its peer, so a TLS
/// ClientHello went unacknowledged until the socket timed out. DHCP survived
/// because a zero UDP checksum is legal.
pub struct EthDriver(Emac);

impl embassy_net_driver::Driver for EthDriver {
    type RxToken<'a>
        = <Emac as embassy_net_driver::Driver>::RxToken<'a>
    where
        Self: 'a;
    type TxToken<'a>
        = <Emac as embassy_net_driver::Driver>::TxToken<'a>
    where
        Self: 'a;

    fn receive(
        &mut self,
        cx: &mut core::task::Context<'_>,
    ) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        embassy_net_driver::Driver::receive(&mut self.0, cx)
    }

    fn transmit(&mut self, cx: &mut core::task::Context<'_>) -> Option<Self::TxToken<'_>> {
        embassy_net_driver::Driver::transmit(&mut self.0, cx)
    }

    fn link_state(&mut self, cx: &mut core::task::Context<'_>) -> embassy_net_driver::LinkState {
        embassy_net_driver::Driver::link_state(&mut self.0, cx)
    }

    fn capabilities(&self) -> embassy_net_driver::Capabilities {
        use embassy_net_driver::Checksum;
        let mut caps = embassy_net_driver::Driver::capabilities(&self.0);
        // Compute on transmit; receive verification stays with the MAC,
        // whose driver already drops frames it flags.
        caps.checksum.ipv4 = Checksum::Tx;
        caps.checksum.tcp = Checksum::Tx;
        caps.checksum.udp = Checksum::Tx;
        caps.checksum.icmpv4 = Checksum::Tx;
        caps.checksum.icmpv6 = Checksum::Tx;
        caps
    }

    fn hardware_address(&self) -> embassy_net_driver::HardwareAddress {
        embassy_net_driver::Driver::hardware_address(&self.0)
    }
}

/// The generic Clause 22 PHY driver with its registers on the console: the
/// id at init, and BMCR / BMSR / ANAR / ANLPAR whenever the link state
/// changes or stays down. A dead link is otherwise indistinguishable from a
/// PHY that is held in reset, isolated or talking to nobody.
pub struct LoggedPhy {
    inner: GenericPhy,
    up: bool,
    polls_down: u32,
}

impl LoggedPhy {
    /// Address found by scanning the MDIO bus at init.
    pub const fn new() -> Self {
        Self {
            inner: GenericPhy::new_auto(),
            up: false,
            polls_down: 0,
        }
    }

    fn dump<M: MdioBus>(&self, mdio: &mut M, what: &str) {
        let a = self.inner.address();
        esp_println::println!(
            "PHY[{}] {}: id {:04x}:{:04x} bmcr {:04x} bmsr {:04x} anar {:04x} anlpar {:04x}",
            a,
            what,
            mdio.read(a, 2),
            mdio.read(a, 3),
            mdio.read(a, 0),
            mdio.read(a, 1),
            mdio.read(a, 4),
            mdio.read(a, 5)
        );
    }
}

impl Default for LoggedPhy {
    fn default() -> Self {
        Self::new()
    }
}

impl Phy for LoggedPhy {
    fn init<M: MdioBus>(&mut self, mdio: &mut M, max_speed: Speed) -> Result<(), PhyError> {
        // Every address that answers, not just the first one the generic
        // driver adopts.
        for addr in 0..32u8 {
            let id = mdio.read(addr, 2);
            if id != 0x0000 && id != 0xffff {
                esp_println::println!("MDIO: address {} answers, id1 {:04x}", addr, id);
            }
        }
        self.inner.init(mdio, max_speed)?;
        self.dump(mdio, "after init");
        Ok(())
    }

    fn poll_link<M: MdioBus>(
        &mut self,
        mdio: &mut M,
        cx: Option<&mut core::task::Context<'_>>,
    ) -> LinkState {
        let state = self.inner.poll_link(mdio, cx);
        if state.up != self.up {
            self.up = state.up;
            self.polls_down = 0;
            self.dump(mdio, if state.up { "link up" } else { "link down" });
        } else if !state.up {
            self.polls_down = self.polls_down.wrapping_add(1);
            if self.polls_down.is_multiple_of(300_000) {
                self.dump(mdio, "still down");
            }
        }
        state
    }

    fn address(&self) -> u8 {
        self.inner.address()
    }
}

/// The RMII and management pins, typed so a wrong pad is a compile error.
/// GPIO numbers are the board's ([`crate::board::p4_eth`],
/// [`crate::board::s31_poe`]).
pub struct Pins {
    /// 50 MHz reference clock from the PHY.
    pub ref_clk: RefClk<'static>,
    /// Receive data 0.
    pub rxd0: Rxd0<'static>,
    /// Receive data 1.
    pub rxd1: Rxd1<'static>,
    /// Carrier sense / receive data valid.
    pub crs_dv: CrsDv<'static>,
    /// Transmit data 0.
    pub txd0: Txd0<'static>,
    /// Transmit data 1.
    pub txd1: Txd1<'static>,
    /// Transmit enable.
    pub tx_en: TxEn<'static>,
    /// Management clock.
    pub mdc: Mdc<'static>,
    /// Management data.
    pub mdio: Mdio<'static>,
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
/// `phy_reset` must be the board's PHY reset output (`PHY_RESET_GPIO`); `seed` feeds embassy-net's TCP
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
        LoggedPhy::new(),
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
        EthDriver(eth),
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
