//! The A/B partition tables are frozen. Changing one means one more USB
//! flash of every board on it — agreed 2026-10-26 for the 4 MB table as the
//! last one, never again; the ESP32-P4 table joined 2026-11-23 on the same
//! terms. Edit an expectation here only together with that decision, and
//! say so in the PR.

extern crate std;

use std::string::String;
use std::vec::Vec;

const TABLE: &str = include_str!("../../partitions.csv");
const TABLE_P4: &str = include_str!("../../partitions-p4.csv");

fn rows(table: &str) -> Vec<String> {
    table
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split(',').map(str::trim).collect::<Vec<_>>().join(","))
        .collect()
}

/// `(name, offset, size)` per row.
fn extents(table: &str) -> Vec<(String, u32, u32)> {
    let hex = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
    rows(table)
        .iter()
        .map(|r| {
            let c: Vec<&str> = r.split(',').collect();
            (String::from(c[0]), hex(c[3]), hex(c[4]))
        })
        .collect()
}

#[test]
fn partition_table_is_the_frozen_ab_layout() {
    assert_eq!(
        rows(TABLE),
        [
            "nvs,data,nvs,0x9000,0x6000",
            "otadata,data,ota,0xf000,0x2000",
            "phy_init,data,phy,0x11000,0x1000",
            "ota_0,app,ota_0,0x20000,0x1F0000",
            "ota_1,app,ota_1,0x210000,0x1F0000",
        ]
    );
}

#[test]
fn slot_size_matches_the_table() {
    assert_eq!(supervictor_common::firmware::SLOT_SIZE, 0x1F_0000);
}

#[test]
fn p4_partition_table_is_the_frozen_ab_layout() {
    assert_eq!(
        rows(TABLE_P4),
        [
            "nvs,data,nvs,0x9000,0x6000",
            "otadata,data,ota,0xf000,0x2000",
            "phy_init,data,phy,0x11000,0x1000",
            "ota_0,app,ota_0,0x20000,0x7F0000",
            "ota_1,app,ota_1,0x810000,0x7F0000",
        ]
    );
}

#[test]
fn p4_table_keeps_the_data_partitions_where_every_board_has_them() {
    // The settings record and otadata are found by type, but an image built
    // for one table must never be confused by the other: the first three
    // rows are byte-identical.
    assert_eq!(rows(TABLE_P4)[..3], rows(TABLE)[..3]);
}

#[test]
fn p4_slots_are_aligned_disjoint_and_inside_the_flash() {
    // The smallest flash a P4 board on the bench has (the others have 32 MB).
    const FLASH: u32 = 16 * 1024 * 1024;
    let parts = extents(TABLE_P4);
    let mut end_of_previous = 0x9000; // bootloader + the table itself below
    for (name, offset, size) in &parts {
        assert!(*offset >= end_of_previous, "{name} overlaps its neighbour");
        end_of_previous = offset + size;
        if name.starts_with("ota_") {
            // The bootloader maps app images in 64 KB MMU pages.
            assert_eq!(offset % 0x1_0000, 0, "{name} is not 64 KB aligned");
        }
    }
    assert!(end_of_previous <= FLASH);
    let slots: Vec<u32> = parts
        .iter()
        .filter(|(n, _, _)| n.starts_with("ota_"))
        .map(|(_, _, s)| *s)
        .collect();
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0], slots[1], "A and B must hold the same images");
}

#[test]
fn every_image_the_fleet_accepts_fits_a_p4_slot() {
    // The ceiling is the smallest slot in the fleet (common::firmware), so a
    // P4 slot must be at least that or an accepted image could not install.
    for (name, _, size) in extents(TABLE_P4) {
        if name.starts_with("ota_") {
            assert!(size >= supervictor_common::firmware::SLOT_SIZE);
        }
    }
}
