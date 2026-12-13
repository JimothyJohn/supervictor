//! `write_sector` against a NOR flash that keeps the real rules: programming
//! ANDs into what is there (bits only clear), takes whole 4-byte words at
//! word-aligned offsets, and nothing erases unless asked; erase takes
//! sector-aligned ranges and sets 0xFF. Every OTA sector and every settings
//! record goes through `write_sector`, and none of it has run on hardware
//! since esp-hal 1.3 stopped erasing on write, so the fake is strict and the
//! tests start from dirty flash.

extern crate std;

use super::install::*;
use proptest::prelude::*;
use std::format;
use std::string::String;
use std::vec;
use std::vec::Vec;

const SECTORS: usize = 4;
const SIZE: usize = SECTORS * SECTOR;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Op {
    Erase(u32, u32),
    Program(u32, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    /// Injected failure.
    Injected,
    /// The caller broke a NOR rule (also recorded in `violations`).
    Rule,
}

struct Nor {
    mem: Vec<u8>,
    ops: Vec<Op>,
    violations: Vec<String>,
    fail_erase: bool,
    fail_program: bool,
}

impl Nor {
    fn filled(fill: impl FnMut(usize) -> u8) -> Self {
        Self {
            mem: (0..SIZE).map(fill).collect(),
            ops: Vec::new(),
            violations: Vec::new(),
            fail_erase: false,
            fail_program: false,
        }
    }
}

impl RawFlash for Nor {
    type Error = Fault;

    fn erase(&mut self, from: u32, to: u32) -> Result<(), Fault> {
        self.ops.push(Op::Erase(from, to));
        if self.fail_erase {
            return Err(Fault::Injected);
        }
        let (f, t) = (from as usize, to as usize);
        if !f.is_multiple_of(SECTOR) || !t.is_multiple_of(SECTOR) || f > t || t > SIZE {
            self.violations.push(format!(
                "erase({from:#x}, {to:#x}) not sector aligned or out of range"
            ));
            return Err(Fault::Rule);
        }
        self.mem[f..t].fill(0xFF);
        Ok(())
    }

    fn program(&mut self, offset: u32, data: &[u8]) -> Result<(), Fault> {
        self.ops.push(Op::Program(offset, data.len()));
        if self.fail_program {
            return Err(Fault::Injected);
        }
        let o = offset as usize;
        if !o.is_multiple_of(4) || !data.len().is_multiple_of(4) || o + data.len() > SIZE {
            self.violations.push(format!(
                "program({offset:#x}, len {}) not word aligned or out of range",
                data.len()
            ));
            return Err(Fault::Rule);
        }
        for (m, d) in self.mem[o..o + data.len()].iter_mut().zip(data) {
            *m &= *d;
        }
        Ok(())
    }
}

/// Deterministic noise (xorshift64), never all-0xFF.
fn noise(seed: u64) -> impl FnMut(usize) -> u8 {
    let mut x = (seed << 1) | 1;
    move |_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x as u8
    }
}

fn content(len: usize, seed: u64) -> Vec<u8> {
    let mut n = noise(seed ^ 0xA5A5);
    (0..len).map(&mut n).collect()
}

/// Write `data` into sector `idx` of a flash pre-filled by `fill`, then check
/// the whole contract: Ok, readback is data + 0xFF, neighbours untouched, no
/// NOR rule broken, every program inside the target sector.
fn write_and_check(fill: impl FnMut(usize) -> u8, idx: usize, data: &[u8]) -> Result<(), String> {
    let mut flash = Nor::filled(fill);
    let before = flash.mem.clone();
    let off = (idx * SECTOR) as u32;
    let r = write_sector(&mut flash, off, data);
    let ctx = format!("sector {idx}, len {}, ops {:?}", data.len(), flash.ops);
    if r != Ok(()) {
        return Err(format!("returned {r:?}; {ctx}"));
    }
    if !flash.violations.is_empty() {
        return Err(format!("NOR rules broken: {:?}; {ctx}", flash.violations));
    }
    for op in &flash.ops {
        if let Op::Program(o, n) = *op {
            let (o, s) = (o as usize, off as usize);
            if o < s || o + n > s + SECTOR {
                return Err(format!("program outside the sector: {op:?}; {ctx}"));
            }
        }
    }
    let got = &flash.mem[off as usize..off as usize + SECTOR];
    if &got[..data.len()] != data {
        let at = got.iter().zip(data).position(|(g, d)| g != d).unwrap();
        return Err(format!(
            "data differs at byte {at}: got {:#04x}, wrote {:#04x}; {ctx}",
            got[at], data[at]
        ));
    }
    if let Some(at) = got[data.len()..].iter().position(|&b| b != 0xFF) {
        return Err(format!(
            "tail not erased: byte {} is {:#04x}; {ctx}",
            data.len() + at,
            got[data.len() + at]
        ));
    }
    for (i, (a, b)) in before.iter().zip(&flash.mem).enumerate() {
        if i / SECTOR != idx && a != b {
            return Err(format!(
                "neighbour byte {i:#x} changed {a:#04x} -> {b:#04x}; {ctx}"
            ));
        }
    }
    Ok(())
}

// ── Readback ─────────────────────────────────────────────────────────

const EDGE_LENGTHS: [usize; 15] = [
    0, 1, 2, 3, 4, 5, 7, 8, 2048, 4091, 4092, 4093, 4094, 4095, 4096,
];

#[test]
fn over_zeroed_flash_reads_back_data_then_erased() {
    // All-zero flash: a program without an erase leaves zeros behind.
    for len in EDGE_LENGTHS {
        for idx in [0, 1, SECTORS - 1] {
            write_and_check(|_| 0x00, idx, &content(len, len as u64)).unwrap();
        }
    }
}

#[test]
fn over_random_flash_reads_back_data_then_erased() {
    for len in EDGE_LENGTHS {
        for idx in [0, 2, SECTORS - 1] {
            write_and_check(noise(len as u64 * 31 + idx as u64), idx, &content(len, 7)).unwrap();
        }
    }
}

#[test]
fn all_ff_and_all_zero_data_survive() {
    // 0xFF data is indistinguishable from erased; 0x00 is every bit cleared.
    for len in EDGE_LENGTHS {
        write_and_check(|_| 0x00, 1, &vec![0xFF; len]).unwrap();
        write_and_check(noise(3), 1, &vec![0x00; len]).unwrap();
    }
}

#[test]
fn rewriting_a_sector_leaves_exactly_the_second_data() {
    for (a, b) in [
        (4096, 1),
        (1, 4096),
        (4093, 4095),
        (100, 0),
        (0, 5),
        (4096, 4096),
    ] {
        let first = content(a, 1);
        let second = content(b, 2);
        let mut flash = Nor::filled(noise(9));
        let neighbours = flash.mem.clone();
        write_sector(&mut flash, SECTOR as u32, &first).unwrap();
        write_sector(&mut flash, SECTOR as u32, &second).unwrap();
        assert!(flash.violations.is_empty(), "{:?}", flash.violations);
        let got = &flash.mem[SECTOR..2 * SECTOR];
        assert_eq!(&got[..b], &second[..], "{a} then {b}");
        assert!(
            got[b..].iter().all(|&x| x == 0xFF),
            "{a} then {b}: tail not erased"
        );
        assert_eq!(&flash.mem[..SECTOR], &neighbours[..SECTOR]);
        assert_eq!(&flash.mem[2 * SECTOR..], &neighbours[2 * SECTOR..]);
    }
}

// ── Misuse ───────────────────────────────────────────────────────────

#[test]
fn unaligned_offset_is_misuse_and_touches_nothing() {
    for off in [
        1u32,
        2,
        3,
        4,
        8,
        100,
        2048,
        4092,
        4095,
        4097,
        4100,
        8192 + 4,
        12_287,
    ] {
        for len in [0usize, 4, 16, 4096] {
            let mut flash = Nor::filled(noise(off as u64));
            let before = flash.mem.clone();
            assert_eq!(
                write_sector(&mut flash, off, &content(len, 1)),
                Err(SectorError::Misuse),
                "offset {off:#x}, len {len}"
            );
            assert!(flash.ops.is_empty(), "offset {off:#x}: {:?}", flash.ops);
            assert_eq!(flash.mem, before);
        }
    }
}

#[test]
fn data_longer_than_a_sector_is_misuse_and_touches_nothing() {
    for len in [SECTOR + 1, SECTOR + 3, SECTOR + 4, 2 * SECTOR, 3 * SECTOR] {
        for off in [0u32, SECTOR as u32] {
            let mut flash = Nor::filled(noise(len as u64));
            let before = flash.mem.clone();
            assert_eq!(
                write_sector(&mut flash, off, &content(len, 1)),
                Err(SectorError::Misuse),
                "offset {off:#x}, len {len}"
            );
            assert!(flash.ops.is_empty(), "len {len}: {:?}", flash.ops);
            assert_eq!(flash.mem, before);
        }
    }
}

// ── Flash failures ───────────────────────────────────────────────────

#[test]
fn failed_erase_is_reported_and_nothing_is_programmed() {
    for len in [0usize, 1, 4096] {
        let mut flash = Nor::filled(noise(4));
        flash.fail_erase = true;
        assert_eq!(
            write_sector(&mut flash, SECTOR as u32, &content(len, 1)),
            Err(SectorError::Flash(Fault::Injected)),
            "len {len}"
        );
        assert!(
            flash.ops.iter().all(|op| matches!(op, Op::Erase(..))),
            "len {len}: programmed after a failed erase: {:?}",
            flash.ops
        );
    }
}

#[test]
fn failed_program_is_reported() {
    for len in [1usize, 3, 4, 4093, 4096] {
        let mut flash = Nor::filled(noise(5));
        flash.fail_program = true;
        assert_eq!(
            write_sector(&mut flash, 2 * SECTOR as u32, &content(len, 1)),
            Err(SectorError::Flash(Fault::Injected)),
            "len {len}"
        );
        assert!(flash.violations.is_empty(), "{:?}", flash.violations);
    }
}

// ── Properties ───────────────────────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Any length 0..=4096, any content, over any prior flash state, into
    /// any sector: the contract holds.
    #[test]
    fn any_length_any_content_any_prior_state(
        data in prop::collection::vec(any::<u8>(), 0..=SECTOR),
        prior in 0u8..3,
        seed in any::<u64>(),
        idx in 0..SECTORS,
    ) {
        let r = match prior {
            0 => write_and_check(|_| 0x00, idx, &data),
            1 => write_and_check(|_| 0xFF, idx, &data),
            _ => write_and_check(noise(seed), idx, &data),
        };
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }

    /// Any offset that is not a sector boundary is refused before the flash
    /// is touched.
    #[test]
    fn any_unaligned_offset_is_refused(
        off in (0u32..(SIZE as u32)).prop_filter("unaligned", |o| !o.is_multiple_of(SECTOR as u32)),
        len in 0usize..=SECTOR,
    ) {
        let mut flash = Nor::filled(|_| 0x5A);
        prop_assert_eq!(write_sector(&mut flash, off, &vec![0u8; len]), Err(SectorError::Misuse));
        prop_assert!(flash.ops.is_empty(), "{:?}", flash.ops);
    }
}
