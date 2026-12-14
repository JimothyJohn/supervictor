//! Waveshare ESP32-P4-ETH: ESP32-P4 (revision 3.x, 32 MB flash) with an
//! IP101GRI PHY over RMII.
//!
//! Pin map, read off Waveshare's schematic (`ESP32-P4-ETH-datasheet.pdf`,
//! sheet "ETHERNET", U10, 2026-11-23). The constants below document it and
//! are what the tests pin; the typed pins themselves are handed over in
//! `bin/embedded_main.rs`, because esp-hal checks at compile time that each
//! one can carry its EMAC signal.
//!
//! | Signal            | GPIO | IP101GRI pin        |
//! |-------------------|------|---------------------|
//! | RMII REF_CLK (in) | 50   | 14 `50M_CLKO` (and 10 `50M_CLKI`) |
//! | TXD0              | 34   | 9                   |
//! | TXD1              | 35   | 8                   |
//! | TX_EN             | 49   | 5                   |
//! | RXD0              | 29   | 18                  |
//! | RXD1              | 30   | 17                  |
//! | CRS_DV            | 28   | 19                  |
//! | MDC               | 31   | 22                  |
//! | MDIO              | 52   | 23 (1.5 kΩ pull-up) |
//! | PHY RESET (low)   | 51   | 32                  |
//!
//! The PHY runs from its own 25 MHz crystal and *drives* the 50 MHz
//! reference into the P4, the opposite of the Olimex boards where the ESP32
//! generates it. No clock has to be made on the chip, so nothing here
//! touches a PLL.
//!
//! The PHY's MDIO address comes from its `PHY_AD0` / `PHY_AD3` straps; the
//! firmware scans the bus instead of trusting a reading of those resistors.

/// RMII reference clock input (50 MHz from the PHY).
pub const RMII_REF_CLK_GPIO: u8 = 50;
/// RMII transmit data 0.
pub const RMII_TXD0_GPIO: u8 = 34;
/// RMII transmit data 1.
pub const RMII_TXD1_GPIO: u8 = 35;
/// RMII transmit enable.
pub const RMII_TX_EN_GPIO: u8 = 49;
/// RMII receive data 0.
pub const RMII_RXD0_GPIO: u8 = 29;
/// RMII receive data 1.
pub const RMII_RXD1_GPIO: u8 = 30;
/// RMII carrier sense / receive data valid.
pub const RMII_CRS_DV_GPIO: u8 = 28;
/// Management clock.
pub const MDC_GPIO: u8 = 31;
/// Management data.
pub const MDIO_GPIO: u8 = 52;
/// PHY reset, active low.
pub const PHY_RESET_GPIO: u8 = 51;

/// How long the PHY reset line is held low. Generous rather than taken
/// from the IP101GRI datasheet: boot is not time-critical.
pub const PHY_RESET_HOLD_MS: u32 = 20;
/// Wait after releasing reset before the first MDIO access (the PHY has to
/// start its crystal and latch its straps).
pub const PHY_RESET_SETTLE_MS: u32 = 100;

/// The Ethernet MAC is the efuse base MAC itself.
///
/// The P4 has no radio, so there is no station / access-point / Bluetooth
/// address ahead of the wired one to skip (the classic boards add 3, see
/// `poe_iso::ethernet_mac`). It is also the address `espflash board-info`
/// prints, which is what the rack inventory records.
pub fn ethernet_mac(base: [u8; 6]) -> [u8; 6] {
    base
}
