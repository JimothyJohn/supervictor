//! Helmsman node-s31-poe (revision A): an ESP32-S31-WROOM-3 module with an
//! IP101GRI PHY over RMII, powered over Ethernet.
//!
//! Pin map from the board's netlist (helmsman-hardware `docs/netlist.md`,
//! "M1" and "U3", 2026-12-13). The RMII pads are the ones the S31 fixes for
//! its EMAC (esp-hal 1.3 `esp-metadata/devices/esp32s31/gpio.toml`,
//! function 2 of GPIO8 to GPIO19); MDC, MDIO and the PHY reset are plain
//! GPIOs the board chose. The constants below document the map; the typed
//! pins themselves are handed over in `bin/embedded_main.rs`, because
//! esp-hal checks at compile time that each one can carry its EMAC signal.
//!
//! | Signal            | GPIO | Module pad | IP101GRI pin |
//! |-------------------|------|------------|--------------|
//! | RMII REF_CLK (in) | 13   | 19         | 50 MHz out   |
//! | TXD0              | 8    | 14         | 9            |
//! | TXD1              | 9    | 15         | 8            |
//! | TX_EN             | 12   | 18         | 5            |
//! | RXD0              | 19   | 25         | 18           |
//! | RXD1              | 18   | 24         | 17           |
//! | CRS_DV            | 15   | 21         | 19           |
//! | MDC               | 16   | 22         | 22           |
//! | MDIO              | 17   | 23         | 23           |
//! | PHY RESET (low)   | 14   | 20         | 32           |
//!
//! The PHY circuit is the Waveshare ESP32-P4-ETH's ([`super::p4_eth`]): the
//! PHY runs from its own 25 MHz crystal and drives the 50 MHz reference
//! into the chip, so nothing here makes a clock.
//!
//! Not run on hardware: no node-s31-poe board exists yet (2026-12-13).

/// RMII reference clock input (50 MHz from the PHY).
pub const RMII_REF_CLK_GPIO: u8 = 13;
/// RMII transmit data 0.
pub const RMII_TXD0_GPIO: u8 = 8;
/// RMII transmit data 1.
pub const RMII_TXD1_GPIO: u8 = 9;
/// RMII transmit enable.
pub const RMII_TX_EN_GPIO: u8 = 12;
/// RMII receive data 0.
pub const RMII_RXD0_GPIO: u8 = 19;
/// RMII receive data 1.
pub const RMII_RXD1_GPIO: u8 = 18;
/// RMII carrier sense / receive data valid.
pub const RMII_CRS_DV_GPIO: u8 = 15;
/// Management clock.
pub const MDC_GPIO: u8 = 16;
/// Management data.
pub const MDIO_GPIO: u8 = 17;
/// PHY reset, active low.
pub const PHY_RESET_GPIO: u8 = 14;

/// How long the PHY reset line is held low. The P4 board's figure, which
/// the same PHY circuit works with there.
pub const PHY_RESET_HOLD_MS: u32 = 20;
/// Wait after releasing reset before the first MDIO access (the PHY has to
/// start its crystal and latch its straps).
pub const PHY_RESET_SETTLE_MS: u32 = 100;

/// The Ethernet MAC is the efuse base MAC itself.
///
/// The S31 has two universally administered addresses in efuse, the base
/// (WiFi station) and base + 1 (Bluetooth); ESP-IDF gives Ethernet a
/// locally administered one derived from them
/// (`esp_hw_support/port/esp32s31/Kconfig.mac`). This firmware never
/// starts the radio, so the station address is never on the air and the
/// wired port can carry it: a universal address, and the one
/// `espflash board-info` prints, which is what the rack inventory records.
pub fn ethernet_mac(base: [u8; 6]) -> [u8; 6] {
    base
}
