# WI-050 — Programme and provision

Revision A, 2026-12-03. Pre-layout, and **pre-software**: the station
script this instruction drives does not exist yet (`../CORE.md` §9 item 1).
Until it does, prototypes are flashed one at a time with
`scripts/rack-flash.sh` through a USB-UART on the test pads, which builds a
separate image per device. The steps below are the production process the
script is written to.

**Purpose.** Give the board its firmware, its identity and its NFC record.
This is the only station where a device private key exists outside a
device.

**Inputs.** Depaneled board (WI-040); the released firmware image and its
SHA-256; the provisioning host.

**Tools.**

- Test fixture: pogo pins to the six programming pads (3V3, GND, EN, GPIO0,
  TXD0, RXD0, in the Tag-Connect TC2030 pattern) `[LAYOUT]`, a 3.3 V supply
  limited to 500 mA, an **isolated** USB-UART, and an NFC reader coil under
  the board's antenna.
- Provisioning host: a computer we control, with the fleet CA's issuing
  credentials for device certificates and network access to the fleet
  endpoint. At a CM it is a sealed machine we supply (README, phase 2).

**Interlock.** The fixture supplies 3.3 V to the pads only while its PoE
port is unpowered. A board is never on PoE and on the fixture supply
together (README rule 2).

## Steps

The operator's part is steps 1, 2 and 8. The script does 3–7 and shows one
green or red result.

1. Place the board in the fixture, component side up, RJ45 toward the
   marked end. Close the clamp.
2. Start the cycle (button or foot switch).
3. Script: apply 3.3 V. Idle current within limits `[LAYOUT]`; over-current
   fails the unit before anything is written.
4. Script: enter the ROM loader (GPIO0 low, pulse EN), read the chip type
   and base MAC. The MAC becomes the unit record key. A MAC already in the
   unit record as *passed* stops the cycle: the board has been here before.
5. Script: write the partition table (OTA A/B layout,
   `supervictor/edge/partitions.csv`), the firmware image to slot A, and
   erase `otadata`. Read back and compare the image's SHA-256.
6. Script: create the identity. Derive the device id from the MAC
   `[naming rule to be fixed with the script]`, issue the device
   certificate from the fleet CA, write id, certificate, private key and
   endpoint host to the identity partition, read back and compare, then
   register the device with the endpoint as *unclaimed*. The host keeps the
   certificate and the unit record; it does not keep the private key.
7. Script: reset the board. The firmware boots, writes the NDEF URI record
   to the NFC tag and reports over UART. The fixture's reader coil reads
   the tag by RF and the script checks that the URL's device id matches
   step 6. Record the tag UID.
8. Green: move the board to the WI-060 tray. Red: red bin, with the failure
   code the script printed on its tag.

## Acceptance

All of: current in limits, image hash matches, identity read-back matches,
device registered, NFC URL read by RF matches the device id.

## Failure codes

| Code | Meaning | Disposition |
|------|---------|-------------|
| P1 | Over-current or no current | Back to WI-030 for inspection |
| P2 | ROM loader not reached | Check pad contact once, then WI-030 |
| P3 | Flash write or hash mismatch | Reject |
| P4 | Identity write or endpoint registration failed | Retry once; if the endpoint is unreachable, stop the station, do not queue boards |
| P5 | NFC not read, or wrong URL | Inspect the tag and loop; reject if the loop is intact |

A unit that failed after step 6 has a certificate and a registration. Its
registration is removed from the endpoint as part of the disposition,
whatever happens to the board, so the identity cannot uplink.

## Record

Unit record: `mac`, `device_id`, `hw_rev`, `panel_lot`, `fw_version`,
`provisioned_at`, `nfc_uid`, `operator`.
