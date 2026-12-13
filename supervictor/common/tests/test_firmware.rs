//! `ChipId` and the image header seen from outside the crate, the way the
//! endpoint and the device meet them. The ESP32-S31 joined the fleet with
//! the Helmsman node-s31-poe board; its id is ESP-IDF's
//! `ESP_CHIP_ID_ESP32S31 = 0x0020`
//! (`components/bootloader_support/include/esp_app_format.h`).

use supervictor_common::firmware::{ChipId, ImageError, ImageHeader, HEADER_LEN, MAGIC};

/// A minimal valid header: magic, three segments, the chip id as the
/// little-endian u16 at bytes 12..14, hash appended.
fn header_with_chip_bytes(lo: u8, hi: u8) -> [u8; HEADER_LEN] {
    let mut h = [0u8; HEADER_LEN];
    h[0] = MAGIC;
    h[1] = 3;
    h[12] = lo;
    h[13] = hi;
    h[23] = 1;
    h
}

fn header(chip: u16) -> [u8; HEADER_LEN] {
    let [lo, hi] = chip.to_le_bytes();
    header_with_chip_bytes(lo, hi)
}

// ── The S31's identity ───────────────────────────────────────────────

#[test]
fn s31_id_is_esp_idf_0x0020() {
    assert_eq!(ChipId::Esp32S31.raw(), 0x0020);
    assert_eq!(ChipId::from_raw(0x0020), Some(ChipId::Esp32S31));
}

#[test]
fn s31_label_is_esp32s31() {
    assert_eq!(ChipId::Esp32S31.label(), "esp32s31");
    assert_eq!(ChipId::parse("esp32s31"), Some(ChipId::Esp32S31));
}

#[test]
fn s31_is_in_all() {
    assert!(
        ChipId::ALL.contains(&ChipId::Esp32S31),
        "ALL = {:?}",
        ChipId::ALL
    );
}

/// Every variant must be in `ALL` (the endpoint's upload check and its
/// tests iterate it). The match fails to compile when a variant is added
/// without this list, and the assert fails when `ALL` misses one.
#[test]
fn all_lists_every_variant() {
    fn listed(c: ChipId) -> ChipId {
        match c {
            ChipId::Esp32
            | ChipId::Esp32C3
            | ChipId::Esp32S3
            | ChipId::Esp32P4
            | ChipId::Esp32S31 => c,
        }
    }
    for c in [
        ChipId::Esp32,
        ChipId::Esp32C3,
        ChipId::Esp32S3,
        ChipId::Esp32P4,
        ChipId::Esp32S31,
    ] {
        assert!(ChipId::ALL.contains(&listed(c)), "{c:?} missing from ALL");
    }
}

#[test]
fn ids_and_labels_in_all_are_unique() {
    for (i, a) in ChipId::ALL.iter().enumerate() {
        for b in &ChipId::ALL[i + 1..] {
            assert_ne!(a, b, "{a:?} listed twice");
            assert_ne!(a.raw(), b.raw(), "{a:?} and {b:?} share an id");
            assert_ne!(a.label(), b.label(), "{a:?} and {b:?} share a label");
        }
    }
}

// ── Round trips ──────────────────────────────────────────────────────

#[test]
fn every_chip_round_trips_through_id_and_label() {
    for c in ChipId::ALL {
        assert_eq!(ChipId::from_raw(c.raw()), Some(c), "{c:?} by id");
        assert_eq!(ChipId::parse(c.label()), Some(c), "{c:?} by label");
        let h = ImageHeader::parse(&header(c.raw())).unwrap();
        assert_eq!(h.chip, c, "{c:?} through the image header");
    }
}

/// Exhaustive over the whole u16 space: `from_raw` knows exactly the ids
/// in `ALL`, and whatever it returns maps back to the same id.
#[test]
fn from_raw_is_exact_over_every_u16() {
    for raw in 0..=u16::MAX {
        match ChipId::from_raw(raw) {
            Some(c) => {
                assert_eq!(c.raw(), raw, "from_raw({raw:#06x}) gave {c:?}");
                assert!(ChipId::ALL.contains(&c));
            }
            None => assert!(
                ChipId::ALL.iter().all(|c| c.raw() != raw),
                "{raw:#06x} is in ALL but from_raw refuses it"
            ),
        }
    }
}

#[test]
fn near_miss_labels_are_not_the_s31() {
    for bad in [
        "esp32s310",
        "esp32s3 1",
        "esp32s31 ",
        " esp32s31",
        "esp32s31\0",
        "esp32s31\n",
        "ESP32S31",
        "Esp32S31",
        "esp32-s31",
        "esp32_s31",
        "s31",
        "esp32s",
        "esp32s32",
        "esp32s30",
        "",
    ] {
        assert_eq!(ChipId::parse(bad), None, "accepted {bad:?}");
    }
    // The S3's label is a prefix of the S31's: neither swallows the other.
    assert_eq!(ChipId::parse("esp32s3"), Some(ChipId::Esp32S3));
    assert_ne!(ChipId::parse("esp32s31"), Some(ChipId::Esp32S3));
}

// ── The image header ─────────────────────────────────────────────────

#[test]
fn s31_image_header_parses_as_the_s31() {
    let h = ImageHeader::parse(&header_with_chip_bytes(0x20, 0x00)).unwrap();
    assert_eq!(h.chip, ChipId::Esp32S31);
    assert_eq!(h.segments, 3);
    assert!(h.hash_appended);
}

#[test]
fn s31_header_is_no_other_chip_and_no_other_header_is_the_s31() {
    for c in ChipId::ALL {
        let got = ImageHeader::parse(&header(c.raw())).unwrap().chip;
        assert_eq!(
            got == ChipId::Esp32S31,
            c == ChipId::Esp32S31,
            "header for {c:?} parsed as {got:?}"
        );
    }
}

#[test]
fn chip_id_is_little_endian_and_its_neighbours_are_unknown() {
    // Big-endian misread of 0x0020 is 0x2000: not a chip.
    assert_eq!(
        ImageHeader::parse(&header_with_chip_bytes(0x00, 0x20)),
        Err(ImageError::UnknownChip(0x2000))
    );
    for raw in [0x001F_u16, 0x0021, 0x0120, 0xFF20, 0x0030, 0x0010] {
        assert_eq!(
            ImageHeader::parse(&header(raw)),
            Err(ImageError::UnknownChip(raw)),
            "{raw:#06x}"
        );
    }
}
