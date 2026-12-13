//! The Helmsman node-s31-poe pin map against the two things that constrain
//! it: the board's netlist and what the S31's pads can do.

use super::s31_poe::*;

const PINS: [(&str, u8); 10] = [
    ("REF_CLK", RMII_REF_CLK_GPIO),
    ("TXD0", RMII_TXD0_GPIO),
    ("TXD1", RMII_TXD1_GPIO),
    ("TX_EN", RMII_TX_EN_GPIO),
    ("RXD0", RMII_RXD0_GPIO),
    ("RXD1", RMII_RXD1_GPIO),
    ("CRS_DV", RMII_CRS_DV_GPIO),
    ("MDC", MDC_GPIO),
    ("MDIO", MDIO_GPIO),
    ("PHY_RESET", PHY_RESET_GPIO),
];

#[test]
fn the_map_is_the_netlist() {
    // helmsman-hardware docs/netlist.md, "M1: Espressif ESP32-S31-WROOM-3",
    // pads 14 to 25 (2026-12-13): IO8 RMII_TXD0, IO9 RMII_TXD1,
    // IO12 RMII_TX_EN, IO13 REF_CLK, IO14 PHY_RSTN, IO15 RMII_CRS_DV,
    // IO16 MDC, IO17 MDIO, IO18 RMII_RXD1, IO19 RMII_RXD0. A change here is
    // a different board, not a refactor.
    let netlist: [(&str, u8); 10] = [
        ("REF_CLK", 13),
        ("TXD0", 8),
        ("TXD1", 9),
        ("TX_EN", 12),
        ("RXD0", 19),
        ("RXD1", 18),
        ("CRS_DV", 15),
        ("MDC", 16),
        ("MDIO", 17),
        ("PHY_RESET", 14),
    ];
    assert_eq!(PINS, netlist);
}

#[test]
fn no_two_signals_share_a_pin() {
    for (i, (na, a)) in PINS.iter().enumerate() {
        for (nb, b) in &PINS[i + 1..] {
            assert_ne!(a, b, "{na} and {nb} both on GPIO{a}");
        }
    }
}

#[test]
fn rmii_and_management_sit_in_the_emac_pin_group() {
    // esp-hal 1.3 esp-metadata, devices/esp32s31/gpio.toml: the EMAC's
    // signals are function 2 of GPIO8..=19 and nowhere else.
    for (name, pin) in &PINS[..9] {
        assert!(
            (8..=19).contains(pin),
            "{name} on GPIO{pin}, outside the EMAC group"
        );
    }
}

#[test]
fn reset_timing_is_not_zero() {
    // Checked at compile time: a zero here fails the build of the tests.
    const {
        assert!(PHY_RESET_HOLD_MS > 0);
        assert!(PHY_RESET_SETTLE_MS > 0);
    }
}

#[test]
fn ethernet_mac_is_the_base_mac() {
    // The universal address board-info prints is what the rack records.
    let base = [0x10, 0x20, 0xba, 0x00, 0x01, 0x02];
    assert_eq!(ethernet_mac(base), base);
    let edge = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
    assert_eq!(ethernet_mac(edge), edge);
}
