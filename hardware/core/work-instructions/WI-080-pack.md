# WI-080 — Pack

Revision A, 2026-12-03. Pre-enclosure.

**Purpose.** Ship units that can be traced from a carton label back to
their test records.

**Inputs.** Finished units (WI-070) with complete unit records.

**Tools.** Reader (NFC or QR), carton label printer, scale.

## Steps

1. Scan each unit as it goes into the carton. The station refuses a unit
   whose record lacks a passing `test_result` or `label_checked`.
2. Units go in the carton's tray or dividers, RJ45 openings not bearing on
   each other, count per carton `[ENC]`.
3. Magnet variant: cartons carry a "magnets" mark, and units are packed
   with a spacer so two units cannot clamp together.
4. Add the insert card (one per unit or one per carton, per the order):
   plug into a PoE port, wait for green, tap or scan to name the device.
   Its text is the "First use" paragraph of `../CORE.md` §5.
5. Weigh the carton; the weight is within the range for its count
   `[ENC]`. A light carton is recounted.
6. Seal, apply the carton label: carton id, count, hardware revision,
   firmware version, date.

## Acceptance

Carton count matches the scan count and the weight check.

## Record

Carton manifest: carton id, list of device ids, date, operator. The carton
id is written to each unit record.
