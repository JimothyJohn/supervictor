//! Supervictor embedded firmware for ESP32-family boards (primary target:
//! the Olimex ESP32-POE-ISO; also runs on ESP32-C3 / S3 devkits and the
//! Waveshare ESP32-P4-ETH).
//!
//! Uplinks telemetry over mTLS. The chip (`chip-*`) and network interface
//! are chosen at compile time: `ethernet` (primary — the POE-ISO is
//! PoE-powered, wired is the main connection; implies chip-esp32),
//! `board-p4-eth` (the P4's EMAC; implies chip-esp32p4) or `wifi`
//! (fallback for boards deployed off-cable, any chip with a radio).
//!
//! SSID, password, endpoint host and device id come from the settings
//! record in the `nvs` partition; the values the image was built with
//! (SSID/PASSWORD/HOST/DEVICE_NAME) seed it on first boot.

#![no_std]
#![no_main]

#[cfg(not(any(
    feature = "ethernet",
    feature = "wifi",
    feature = "board-p4-eth",
    feature = "board-s31-poe"
)))]
compile_error!(
    "supervictor-embedded needs a network interface: build with --features ethernet (primary), --features board-p4-eth, --features board-s31-poe or --features wifi"
);
#[cfg(all(feature = "board-p4-eth", any(feature = "ethernet", feature = "wifi")))]
compile_error!(
    "board-p4-eth is the whole interface on the ESP32-P4: it has no radio and no classic EMAC"
);
#[cfg(all(
    feature = "board-s31-poe",
    any(feature = "ethernet", feature = "wifi", feature = "board-p4-eth")
))]
compile_error!(
    "board-s31-poe is the whole interface on the node-s31-poe board: wired only, the radio is never started"
);

use embassy_time::Timer;
use esp_alloc as _;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::rng::Rng;
#[cfg(not(feature = "chip-esp32p4"))]
use esp_hal::rng::{Trng, TrngSource};
use esp_hal::rtc_cntl::{Rtc, RwdtStage};
use esp_hal::timer::timg::TimerGroup;
use esp_println::println;
use mbedtls_rs::Tls;

use supervictor::app::tasks::app;
use supervictor::config::*;
use supervictor::settings::Settings;

#[cfg(any(
    feature = "ethernet",
    feature = "board-p4-eth",
    feature = "board-s31-poe"
))]
use esp_hal::gpio::{Level, Output, OutputConfig};
#[cfg(feature = "espnow")]
use supervictor::network::espnow;
#[cfg(feature = "ethernet")]
use supervictor::network::ethernet;
#[cfg(any(feature = "board-p4-eth", feature = "board-s31-poe"))]
use supervictor::network::ethernet_p4;

#[cfg(all(feature = "wifi", not(feature = "ethernet")))]
use embassy_net::StackResources;
#[cfg(all(feature = "wifi", not(feature = "ethernet")))]
use esp_radio::wifi::{self, ControllerConfig, Interface, WifiController};
#[cfg(all(feature = "wifi", not(feature = "ethernet")))]
use supervictor::app::tasks::{connection, net_task};
#[cfg(all(feature = "wifi", not(feature = "ethernet")))]
use supervictor::network::portal;

// Application descriptor: the version is FIRMWARE_VERSION (FW_VERSION at
// build time, else the crate version) so `espflash board-info` and the
// OTA manifest agree on what a slot holds.
esp_bootloader_esp_idf::esp_app_desc!(
    supervictor::models::uplink::FIRMWARE_VERSION,
    env!("CARGO_PKG_NAME"),
    esp_bootloader_esp_idf::BUILD_TIME,
    esp_bootloader_esp_idf::BUILD_DATE,
    esp_bootloader_esp_idf::ESP_IDF_COMPATIBLE_VERSION,
    esp_bootloader_esp_idf::MMU_PAGE_SIZE,
    0,
    u16::MAX,
    esp_bootloader_esp_idf::SECURE_VERSION
);

/// Halt on fatal init error — loops forever so the watchdog can reset the device.
async fn halt() -> ! {
    println!("Halting. Device will restart if watchdog is enabled.");
    loop {
        Timer::after(embassy_time::Duration::from_secs(60)).await;
    }
}

// Magically convert a variable into a static variable
macro_rules! make_static {
    ($t:ty,$val:expr) => {{
        static STATIC_CELL: static_cell::StaticCell<$t> = static_cell::StaticCell::new();
        #[deny(unused_attributes)]
        let x = STATIC_CELL.uninit().write($val);
        x
    }};
}

#[esp_rtos::main]
async fn main(spawner: embassy_executor::Spawner) -> ! {
    esp_println::logger::init_logger_from_env();
    esp_alloc::heap_allocator!(size: HEAP_SIZE);
    // Second heap region in the otherwise unused dram2 segment (config.rs).
    #[cfg(feature = "chip-esp32")]
    esp_alloc::heap_allocator!(#[link_section = ".dram2_uninit"] size: DRAM2_HEAP_SIZE);

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(peripherals.TIMG0);

    // RTC watchdog, armed before radio/network init: it sits in the RTC
    // power domain, so it fires even when both cores wedge (the esp-radio
    // silent-hang mode on classic ESP32). Fed only on successful uplink
    // round-trips in app() — any failure that stops uplinks resets the board.
    let mut rwdt = Rtc::new(peripherals.RTC_TIMER).rwdt;
    rwdt.set_timeout(
        RwdtStage::Stage0,
        esp_hal::time::Duration::from_secs(WATCHDOG_TIMEOUT_S),
    );
    rwdt.enable();

    // Settings (network, endpoint, device id) from the nvs partition,
    // seeded from the image on first boot (settings::device). Read before
    // OTA takes the flash driver for good; the record lives in a static for
    // the life of the board. One driver for both: esp-storage sizes the
    // flash chip when a driver is made, and on the ESP32-P4 a second one
    // made after the first had written came up unable to read (2026-11-23).
    let pt_buf = make_static!(
        [u8; esp_bootloader_esp_idf::partitions::PARTITION_TABLE_MAX_LEN],
        [0; esp_bootloader_esp_idf::partitions::PARTITION_TABLE_MAX_LEN]
    );
    let mut flash = match esp_hal::flash::Flash::new(peripherals.FLASH, Default::default()) {
        Ok(f) => f,
        Err(e) => {
            println!("FATAL: flash chip not recognised: {:?}", e);
            halt().await;
        }
    };
    let settings: &'static Settings = make_static!(
        Settings,
        supervictor::settings::device::boot(&mut flash, pt_buf)
    );
    if !settings.has_endpoint() {
        println!("FATAL: no endpoint host / device id on flash or in the image — unprovisioned; reflash with HOST and DEVICE_NAME set");
        halt().await;
    }

    // OTA: count this boot against an unconfirmed image (reverts + resets
    // when the budget is spent), before anything that could wedge. None on
    // the factory partition table — the board still uplinks.
    // Buffers and the state machine itself live in statics, not in main's
    // frame or the app task's future (see `ota::device::Ota`).
    let ota = supervictor::ota::device::Ota::new(
        flash,
        pt_buf,
        make_static!(
            [u8; supervictor::ota::install::SECTOR],
            [0; supervictor::ota::install::SECTOR]
        ),
        settings,
    );
    let mut ota = ota.map(|o| &mut *make_static!(supervictor::ota::device::Ota, o));
    if let Some(o) = ota.as_mut() {
        o.boot_check();
    }

    // Enable true RNG (needs RNG + ADC1 peripherals for entropy). Not on
    // the P4: esp-hal has no entropy source for it yet (network/tls.rs).
    // From esp-hal 1.3 the classic ESP32's entropy source also claims I2S0.
    #[cfg(not(any(feature = "chip-esp32p4", feature = "chip-esp32")))]
    let _trng_source = TrngSource::new(peripherals.RNG, peripherals.ADC1);
    #[cfg(feature = "chip-esp32")]
    let _trng_source = TrngSource::new(peripherals.RNG, peripherals.ADC1, peripherals.I2S0);
    let rng = Rng::new();
    let net_seed = (rng.random() as u64) << 32 | rng.random() as u64;
    let sim_seed = (rng.random() as u64) << 32 | rng.random() as u64;

    // esp-rtos drives its scheduler from the first CPU software interrupt.
    esp_rtos::start(timg0.timer0);

    // Hardware crypto for mbedtls. Since mbedtls-rs 0.4 nothing turns it on
    // implicitly: the accelerators are started and hooked here, before the
    // first TLS context (the portal's or the uplink's) exists, and never
    // stopped. The P4 and the S31 have no backend in mbedtls-rs-sys-esp and
    // run mbedtls in software.
    #[cfg(any(
        feature = "chip-esp32",
        feature = "chip-esp32c3",
        feature = "chip-esp32s3"
    ))]
    {
        use mbedtls_rs_sys_esp::{EspAccel, EspAccelQueue};
        let accel = EspAccel::new()
            .with_rsa(peripherals.RSA)
            .with_aes(peripherals.AES);
        // esp-hal has no driver for the classic ESP32's SHA peripheral.
        #[cfg(not(feature = "chip-esp32"))]
        let accel = accel.with_sha(peripherals.SHA);
        let accel = make_static!(EspAccel<'static>, accel);
        let queue = make_static!(EspAccelQueue<'static, 'static>, accel.start());
        // SAFETY: no mbedtls call has run yet, and the queues that service
        // the hooked algorithms live in statics, so they outlive every use.
        // The guard is leaked so the hooks are never unregistered.
        core::mem::forget(unsafe { queue.hook() });
    }

    // --- Ethernet (primary): EMAC + LAN8710A over RMII, PoE-powered ---
    #[cfg(feature = "ethernet")]
    let stack = {
        let phy_power = Output::new(peripherals.GPIO12, Level::Low, OutputConfig::default());
        let (stack, runner, emac_ptr) = match ethernet::init(phy_power, net_seed) {
            Ok(parts) => parts,
            Err(e) => {
                println!("FATAL: Ethernet init failed: {:?}", e);
                halt().await;
            }
        };
        spawner.spawn(ethernet::eth_net_task(runner).unwrap());
        spawner.spawn(ethernet::eth_link_task(emac_ptr).unwrap());
        spawner.spawn(ethernet::eth_dhcp_task(stack, emac_ptr).unwrap());
        stack
    };

    // --- Ethernet on the ESP32-P4 (Waveshare ESP32-P4-ETH): EMAC + IP101GRI ---
    // Pins: board::p4_eth. The PHY supplies the reference clock.
    // On the Helmsman node-s31-poe the same PHY circuit sits on the
    // ESP32-S31's EMAC: pins in board::s31_poe.
    #[cfg(any(feature = "board-p4-eth", feature = "board-s31-poe"))]
    let stack = {
        #[cfg(feature = "board-p4-eth")]
        let (phy_reset, pins) = (
            Output::new(peripherals.GPIO51, Level::Low, OutputConfig::default()),
            ethernet_p4::Pins {
                ref_clk: peripherals.GPIO50,
                rxd0: peripherals.GPIO29,
                rxd1: peripherals.GPIO30,
                crs_dv: peripherals.GPIO28,
                txd0: peripherals.GPIO34,
                txd1: peripherals.GPIO35,
                tx_en: peripherals.GPIO49,
                mdc: peripherals.GPIO31,
                mdio: peripherals.GPIO52,
            },
        );
        #[cfg(feature = "board-s31-poe")]
        let (phy_reset, pins) = (
            Output::new(peripherals.GPIO14, Level::Low, OutputConfig::default()),
            ethernet_p4::Pins {
                ref_clk: peripherals.GPIO13,
                rxd0: peripherals.GPIO19,
                rxd1: peripherals.GPIO18,
                crs_dv: peripherals.GPIO15,
                txd0: peripherals.GPIO8,
                txd1: peripherals.GPIO9,
                tx_en: peripherals.GPIO12,
                mdc: peripherals.GPIO16,
                mdio: peripherals.GPIO17,
            },
        );
        let (stack, runner) = match ethernet_p4::init(peripherals.ETH, pins, phy_reset, net_seed) {
            Ok(parts) => parts,
            Err(e) => {
                println!("FATAL: Ethernet init failed: {:?}", e);
                halt().await;
            }
        };
        spawner.spawn(ethernet_p4::eth_net_task(runner).unwrap());
        spawner.spawn(ethernet_p4::eth_status_task(stack).unwrap());
        stack
    };

    // --- WiFi (fallback interface) ---
    #[cfg(all(feature = "wifi", not(feature = "ethernet")))]
    let stack = {
        // Provisioning portal (network/portal): no SSID anywhere, or the
        // previous boot never joined the one it has, and the board becomes
        // an access point serving the settings form instead of a station.
        // `run` reboots the board when it is done; nothing below runs.
        if let Some(reason) = portal::should_open(settings) {
            portal::run(
                spawner,
                peripherals.WIFI,
                settings,
                ota,
                rwdt,
                net_seed,
                reason,
            )
            .await
        }
        // Station boot: on the record. `connection()` upgrades it to
        // "joined" on association; a watchdog reset before that opens
        // the portal next boot.
        portal::mark_booted();

        // The radio comes up with its station config in one step (no
        // separate init/start); the controller is running when `new`
        // returns and `connection()` only has to associate.
        let station_config = match supervictor::network::station_config(
            settings.ssid.as_str(),
            settings.password.as_str(),
        ) {
            Ok(c) => wifi::Config::Station(c),
            Err(e) => {
                println!("FATAL: stored SSID / password rejected: {:?}", e);
                halt().await;
            }
        };
        let controller = match WifiController::new(
            peripherals.WIFI,
            ControllerConfig::default().with_initial_config(station_config),
        ) {
            Ok(r) => r,
            Err(e) => {
                println!("FATAL: Failed to initialize WiFi: {:?}", e);
                halt().await;
            }
        };

        // Initialize the network stack
        let (stack, runner) = embassy_net::new(
            Interface::station(),
            embassy_net::Config::dhcpv4(Default::default()),
            make_static!(StackResources<3>, StackResources::<3>::new()),
            net_seed,
        );

        spawner.spawn(connection(controller).unwrap());
        spawner.spawn(net_task(runner).unwrap());
        stack
    };

    // --- ESP-NOW beside the EMAC (the mesh's first module, docs/MESH.md) ---
    // Radio init comes after the wired stack so a radio failure can never
    // take the uplink down with it; the uplink keeps feeding the watchdog.
    #[cfg(feature = "espnow")]
    {
        match espnow::init(peripherals.WIFI) {
            Ok((controller, esp_now)) => {
                // Dropping the controller deinits the radio: park it for good.
                let _ = make_static!(esp_radio::wifi::WifiController<'static>, controller);
                let (_manager, sender, receiver) = esp_now.split();
                spawner.spawn(
                    espnow::espnow_beacon_task(sender, settings.device_name.as_str()).unwrap(),
                );
                spawner.spawn(espnow::espnow_listen_task(receiver).unwrap());
                println!(
                    "ESP-NOW up on channel {} as {} (heap used {} free {})",
                    ESPNOW_CHANNEL,
                    settings.device_name.as_str(),
                    esp_alloc::HEAP.used(),
                    esp_alloc::HEAP.free()
                );
            }
            Err(e) => println!("ESP-NOW init failed: {:?} — wired uplink continues", e),
        }
    }

    // Initialize TLS — mbedtls-rs needs Trng (implements CryptoRng)
    #[cfg(not(feature = "chip-esp32p4"))]
    let trng_static = {
        let trng = match Trng::try_new() {
            Ok(t) => t,
            Err(e) => {
                println!("FATAL: Failed to initialize TRNG: {:?}", e);
                halt().await;
            }
        };
        make_static!(Trng, trng)
    };
    #[cfg(feature = "chip-esp32p4")]
    let trng_static = {
        use supervictor::network::tls::UnseededHardwareRng;
        println!("WARNING: ESP32-P4 TLS runs on the hardware RNG without its entropy source — bench and staging only");
        make_static!(UnseededHardwareRng, UnseededHardwareRng::new())
    };
    let mut tls = match Tls::new(trng_static) {
        Ok(t) => t,
        Err(e) => {
            println!("FATAL: Failed to create TLS context: {:?}", e);
            halt().await;
        }
    };
    tls.set_debug(TLS_DEBUG_LEVEL);

    spawner.spawn(
        app(
            stack,
            tls,
            settings,
            rwdt,
            sim_seed,
            ota,
            make_static!([u8; TCP_RX_BUFFER_SIZE], [0; TCP_RX_BUFFER_SIZE]),
            make_static!([u8; TCP_TX_BUFFER_SIZE], [0; TCP_TX_BUFFER_SIZE]),
        )
        .unwrap(),
    );

    loop {
        Timer::after(NETWORK_STATUS_POLL_INTERVAL).await;
    }
}
