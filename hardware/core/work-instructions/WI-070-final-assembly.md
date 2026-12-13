# WI-070 — Enclosure, label and final check

Revision A, 2026-12-03. Pre-enclosure: every dimension and the snap
sequence come from the enclosure CAD `[ENC]`.

**Purpose.** Turn a passed board into a finished unit whose label, tag and
record all name the same device.

**Inputs.** Passed board (WI-060); enclosure base and lid; label printed
from the unit record; adhesive pad; magnets if the order is the magnet
variant.

**Tools.** ESD bench, label printer, magnet press tool `[ENC]`, a phone or
handheld reader with NFC and a camera, a PoE port.

## Steps

1. Magnet variant only: press one magnet into each pocket of the base with
   the press tool until flush. Both magnets the same pole outward (the tool
   holds them the right way round).
2. Seat the board on the base posts, RJ45 into its opening, until it sits
   flat on all posts `[ENC]`. No tools, no screws.
3. Application card, if this build has one: fit it to the header and its
   posts, route its lead through the knock-out `[ENC]`. A core-only unit
   leaves the knock-out intact.
4. Close the lid: hook the RJ45 end first, press the far end until both
   snaps click `[ENC]`. The seam is even all round.
5. Print the label for **this** unit: tap the unit on the station's
   reader, which looks the tag's device id up in the unit record and prints
   its label. Nothing is typed and no label is printed ahead. Apply it in the
   recess on the lid's side `[ENC]`, not over the NFC mark or the status
   window.
6. Final check, on a PoE port:
   - the light reaches green;
   - a phone tap opens the device page, and the id on the page is the id
     printed on the label;
   - the label's QR code opens the same page;
   - nothing rattles when the unit is shaken.
7. Put the adhesive pad, liner on, in the recess of the base.
8. Place the unit in the finished tray.

## Acceptance

Step 6 passes in full. A mismatch between label, tag and page is a stop:
find the other unit with the swapped label before continuing.

## Record

Unit record: `label_checked`, `operator`.
