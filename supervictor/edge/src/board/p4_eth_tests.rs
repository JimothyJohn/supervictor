//! The Waveshare ESP32-P4-ETH pin map against the two things that constrain
//! it: the schematic and what the P4's pads can do.

use super::p4_eth::*;

#[test]
fn ethernet_mac_is_the_base_mac() {
    // What board-info prints is what shows up on the switch.
    let base = [0xe8, 0xf6, 0x0a, 0xe8, 0x16, 0xe1];
    assert_eq!(ethernet_mac(base), base);
    // No last-octet arithmetic, so no wrap to get wrong.
    let edge = [0xe8, 0xf6, 0x0a, 0xff, 0xff, 0xff];
    assert_eq!(ethernet_mac(edge), edge);
}

#[test]
fn reference_clock_enters_on_a_pad_that_can_take_it() {
    // esp-hal's ESP32-P4 clock module: EMAC_RMII_CLK inputs are GPIO32,
    // GPIO44 and GPIO50 only.
    assert!([32, 44, 50].contains(&RMII_REF_CLK_GPIO));
}

#[test]
fn no_two_signals_share_a_pin() {
    let pins = [
        RMII_REF_CLK_GPIO,
        RMII_TXD0_GPIO,
        RMII_TXD1_GPIO,
        RMII_TX_EN_GPIO,
        RMII_RXD0_GPIO,
        RMII_RXD1_GPIO,
        RMII_CRS_DV_GPIO,
        MDC_GPIO,
        MDIO_GPIO,
        PHY_RESET_GPIO,
    ];
    for (i, a) in pins.iter().enumerate() {
        for b in &pins[i + 1..] {
            assert_ne!(a, b);
        }
        // The P4 has GPIO0..=54.
        assert!(*a <= 54);
    }
}

#[test]
fn the_map_is_the_schematic() {
    // Waveshare ESP32-P4-ETH schematic, U10 (IP101GRI). A change here is a
    // different board, not a refactor.
    assert_eq!(
        (
            RMII_REF_CLK_GPIO,
            RMII_TXD0_GPIO,
            RMII_TXD1_GPIO,
            RMII_TX_EN_GPIO,
            RMII_RXD0_GPIO,
            RMII_RXD1_GPIO,
            RMII_CRS_DV_GPIO,
            MDC_GPIO,
            MDIO_GPIO,
            PHY_RESET_GPIO,
        ),
        (50, 34, 35, 49, 29, 30, 28, 31, 52, 51)
    );
}
