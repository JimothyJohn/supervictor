# SV-CORE-A work instructions

The manufacturing process for the core unit (`../CORE.md`), one numbered
instruction per station. The set is written to be handed to a contract
manufacturer for a quote as it stands, and to be run in-house later without
rewriting: each instruction names its inputs, tools, steps, acceptance
criteria and the record it leaves.

Revision A, 2026-12-03. **Status: pre-layout.** Steps that depend on the
board or enclosure design carry a marker, and the set is not releasable to
production until none remain:

- `[LAYOUT]` a value that comes from the PCB layout (coordinates, counts,
  fiducials).
- `[ENC]` a value that comes from the enclosure CAD.
- `[CM]` a parameter the manufacturer sets from its own process
  qualification (for example the reflow profile) and reports back.

## Process flow

```
WI-010 incoming ─► WI-020 SMT assembly ─► WI-030 inspection ─► WI-040 depanel
                                                                    │
WI-080 pack ◄─ WI-070 enclosure, label, final check ◄─ WI-060 functional test ◄─ WI-050 programme + provision
```

| WI | Station | Input | Output | Target cycle | Record |
|----|---------|-------|--------|--------------|--------|
| [010](WI-010-incoming.md) | Incoming inspection | Kitted parts, bare panels, enclosure parts | Accepted lots | per lot | Lot log |
| [020](WI-020-smt-assembly.md) | Paste, place, reflow | Panels, parts | Assembled panels | `[CM]` | Line traveller |
| [030](WI-030-inspection.md) | AOI and visual | Assembled panels | Passed panels, rework list | `[CM]` | AOI log |
| [040](WI-040-depanel.md) | Depanel | Passed panels | Single boards | 10 s | none |
| [050](WI-050-programme-provision.md) | Programme and provision | Board, firmware image, identity | Board with firmware, identity and NFC record | 30 s | Unit record |
| [060](WI-060-functional-test.md) | Functional test on PoE | Programmed board | Passed board | 45 s | Unit record |
| [070](WI-070-final-assembly.md) | Enclosure, label, final check | Passed board, enclosure, label | Finished unit | 30 s | Unit record |
| [080](WI-080-pack.md) | Pack | Finished units | Shipping carton | per carton | Carton manifest |

Cycle targets for 050–070 are design targets for one operator; the first
build measures them.

## Rules that apply at every station

1. **ESD.** Boards are handled at an ESD-protected station (wrist strap or
   heel straps on a dissipative floor, grounded mat) from WI-020 until the
   lid is closed in WI-070.
2. **PoE and earth never meet on the unit.** The board is not isolated
   (`../CORE.md` §3.1). No earthed instrument, programmer or scope ground
   touches a board that has a PoE cable in it. WI-050 powers the board from
   the fixture, WI-060 from PoE, and the fixture enforces that the two are
   never present together.
3. **One unit, one record.** The key is the base MAC address read from the
   module in WI-050. Every later station appends to that record. A unit
   with no passing record for the previous station is not processed.
4. **Fail means stop.** A failed unit goes to the red bin with its failure
   code written on a tag; it is not retried more than once at the same
   station and is never reworked at the station.
5. **Workmanship standard** is IPC-A-610 Class 2 unless an instruction
   says otherwise.
6. **Secrets.** Device private keys exist only on the provisioning host
   and in the unit. They are not printed, logged, copied to removable
   media or emailed. WI-050 says what the host stores.

## Unit record

One line per unit, appended to by stations 050–070, kept for the life of
the product. Tab-separated, the same style as `certs/rack-inventory.tsv`:

`mac`, `device_id`, `hw_rev`, `panel_lot`, `fw_version`, `provisioned_at`,
`nfc_uid`, `test_result`, `test_at`, `poe_class`, `idle_mw`, `label_checked`,
`operator`, `carton`.

## Bidding it out, then bringing it in

The stations split cleanly by what they need.

| Phase | At the CM | In-house | Why |
|-------|-----------|----------|-----|
| 1. Prototype (10–100) | 010–040 | 050–080 | Identity and keys stay with us while the process is being proven; the fixture is debugged on our bench |
| 2. Pilot (100–1 000) | 010–070, using our fixture and a provisioning host we supply and control | 080 and a sample audit of 060 | The CM runs the documented stations; we own the fixture design and the key material |
| 3. Volume (10 000) | 010–080 | Audit | Lowest unit cost |
| 4. In-house | none (bare boards and parts bought direct) | all | When volume or lead time justifies the SMT capital |

What each phase needs us to own:

| Station | Equipment to run it in-house | Order of cost (*estimate*, not quoted) |
|---------|------------------------------|------|
| 050, 060 | One test fixture (pogo-pin bed for the TC2030 pads and the application header, PoE switch port, isolated USB-UART, a host computer); the design is ours and published | hundreds of dollars per fixture |
| 070, 080 | Label printer, a press tool for the magnets, a bench | hundreds of dollars |
| 040 | Hand depaneler for V-scored panels | hundreds of dollars |
| 020, 030 | Stencil printer, pick-and-place, reflow oven, AOI, and someone who runs them | tens of thousands of dollars and a trained operator |

Stations 050–080 are cheap to own and are where identity, test coverage
and quality live, so they come in-house first. Stations 020–030 are capital
equipment and stay out until phase 4.

## What a CM quotes from this set

- Per-unit price at 100, 1 000 and 10 000 for 010–040 alone and for
  010–070.
- NRE: stencil, programme, AOI programme, any fixture duplication.
- Their values for every `[CM]` marker, returned in writing.
- Turnkey parts from `../bom-core.csv`, with any substitution proposed in
  writing and accepted before it is used.
- Lead time from order to first articles and to volume.

## Change control

An instruction changes by pull request to this folder. The revision letter
in the instruction's header advances with any change to steps or acceptance
criteria, and the unit record's `hw_rev` ties a unit to the board revision
it was built as.
