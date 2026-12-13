# WI-060 — Functional test on PoE

Revision A, 2026-12-03. Pre-layout. The limits marked `[LAYOUT]` are set
from the first ten prototypes (`../CORE.md` §10, V2 and V5).

**Purpose.** Prove each unit does the whole job the way a customer meets
it: powered by PoE, on the network, uplinking with its own identity,
readable by NFC.

**Inputs.** Provisioned board (WI-050) with a unit record.

**Tools.**

- The same fixture as WI-050, now in PoE mode: the fixture's 3.3 V supply
  and UART are disconnected by its interlock and a short Ethernet lead
  connects the board to a managed 802.3af switch port.
- The switch reports per-port PoE class and power to the script. The
  reference switch for the prototypes is the bench TP-Link LS108GP
  (`hardware/RFQ-prototype.md` §8); if it cannot report per-port class and
  power to a script, a managed switch is chosen with the fixture.
- An optical sensor over the status LED, and the NFC reader coil.
- An application-header loopback on pogo pins `[LAYOUT]`.
- Network path from the switch to the fleet endpoint used for test
  (staging).

## Steps

The operator plugs the Ethernet lead, starts the cycle and unplugs it. The
script does the rest and times out at 45 s.

| # | Check | Pass |
|---|-------|------|
| 1 | PoE detection and classification | Switch reports the port powered, class 2 |
| 2 | Idle power at the port after boot | Within `[LAYOUT]` limits; a carried-over budget, not a measurement, is 2.5 W peak |
| 3 | Link | 100 Mb full duplex |
| 4 | Status light | Sensor sees amber, then blue, then green, in that order |
| 5 | Uplink | The endpoint shows an uplink from this unit's device id, with the firmware version of the image released for this lot, within 30 s of power |
| 6 | Application header | Loopback script reads the I2C pull-ups high, and each of the four analog pins follows a driven level within `[LAYOUT]` tolerance |
| 7 | NFC | Reader coil reads the URI; it now carries the "uplinking" state |
| 8 | Identify | Script queues "identify" on the endpoint; sensor sees the fast blink |
| 9 | Polarity and pair set | Steps 1–3 repeated through the fixture's crossover and Mode B path (power on the spare pairs) on **one unit in fifty** |

## Acceptance

Steps 1–8 pass on every unit; step 9 on the sample.

## Failure codes

| Code | Meaning | Disposition |
|------|---------|-------------|
| T1 | Not detected or wrong class | WI-030: bridges, TVS, PD interface, signature resistor |
| T2 | Power out of limits | WI-030: buck, shorts |
| T3 | No link or 10 Mb only | WI-030: transformer orientation, PHY, RJ45 joints |
| T4 | Light sequence wrong | LED orientation; otherwise as T5 |
| T5 | No uplink | Retry once. Check the endpoint is reachable from the station before failing units; if it is not, stop the station |
| T6 | Header loopback | WI-030 at the header and the ESP32 pins named by the script |
| T7 | NFC | As P5 in WI-050 |

## Soak sample

Two units from each lot of 500 run 24 h on PoE at the station's switch:
uplink sequence numbers contiguous, no reboot, free heap flat. This is test
8 of `hardware/RFQ-prototype.md` §8. A soak failure holds the lot.

## Record

Unit record: `test_result`, `test_at`, `poe_class`, `idle_mw`, failure code
if any. The test device registrations stay on the staging endpoint as
*unclaimed*; moving a unit to a customer's endpoint is a fleet operation
(`scripts/boards-to-prod.sh` is today's version), not a factory step.
