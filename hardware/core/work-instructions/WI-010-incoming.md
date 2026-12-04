# WI-010 — Incoming inspection

Revision A, 2026-12-03. Pre-layout.

**Purpose.** Stop wrong or damaged material before it reaches the line.

**Inputs.** Purchase order, `../bom-core.csv`, the received lots.

**Tools.** Calipers, magnifier, multimeter, a phone with NFC.

## Steps

1. Match every reel, tray and bag label to the BOM line: manufacturer part
   number, quantity, date code. A substitute that was not accepted in
   writing is rejected, even when it is "equivalent".
2. Moisture-sensitive parts (the ESP32 module, the PHY, the NFC tag, the PD
   interface): check the bag is sealed and the humidity indicator card is
   within the limit printed on the bag's label. An opened or failed bag is
   baked to the part manufacturer's instruction before use, or rejected.
3. Bare panels: count, check the revision in the silkscreen against the
   order, inspect five panels per lot for warp, scratches through the
   solder mask and plating defects on the RJ45 and module pads.
4. Bare panels, NFC loop: on one panel per lot measure continuity of the
   antenna loop between its two test points `[LAYOUT]`; an open loop
   rejects the lot.
5. Enclosure parts: five sets per lot. Lid snaps to base by hand and does
   not separate when dropped from 1 m onto a bench. A reference board
   `[ENC]` seats on its posts without force. No flash in the RJ45 opening,
   the strap slots or the keyholes. The status window transmits light from
   a torch.
6. Labels: scan three QR codes per roll; each opens a URL of the form in
   `../CORE.md` §5.
7. Record lot numbers, date codes and the result in the lot log. Label
   accepted material with the lot log line.

## Acceptance

All seven steps pass. Any failure quarantines the lot and is reported
before the line starts.

## Record

Lot log: date, PO, part number, manufacturer lot, date code, quantity,
result, inspector.
