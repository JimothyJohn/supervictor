# WI-020 — SMT assembly

Revision A, 2026-12-03. Pre-layout.

**Purpose.** Populate the panel. The board is designed for one pass:
single-sided, every part surface-mount including the RJ45, lead-free.

**Inputs.** Accepted panels and parts (WI-010); paste layer, placement file
and assembly drawing from the released layout `[LAYOUT]`.

**Tools.** Stencil printer, pick-and-place, reflow oven, solder paste.

## Parameters

| Parameter | Value |
|-----------|-------|
| Alloy | Lead-free, SAC305 or the CM's qualified equivalent `[CM]` |
| Stencil | Laser-cut stainless; thickness and any step for the RJ45 and module pads `[CM]` |
| Reflow profile | Set by the CM inside the limits of the most restrictive part datasheet. The ESP32-WROOM-32E module datasheet's reflow section and the NFC tag's are the two to check first. Profile recorded and returned `[CM]` |
| Reflow passes | One. The module is not reflowed twice |
| Cleaning | No-clean flux, no wash |
| Placements per board | `[LAYOUT]` (about 65) |

## Steps

1. Load the programme for the board revision on the panel's silkscreen.
   The revision on the programme, the stencil and the panel must agree.
2. Print paste. Inspect the first panel and then one in ten under
   magnification: full coverage on the module's castellated pads, the PHY's
   centre pad and the RJ45 signal pads, no bridging on the PHY.
3. Place. Polarised parts and their orientation marks are listed on the
   assembly drawing `[LAYOUT]`: the two bridge rectifiers, the TVS, the
   catch diode, the RGB LED, the electrolytic or polymer bulk capacitor if
   fitted, pin 1 of each IC and of the transformer.
4. Before reflow, check the first panel against the assembly drawing by
   eye: every polarised part, the module seated flat with its antenna end
   over the copper-free area, the RJ45 pushed fully home on its pegs.
5. Reflow with the recorded profile.
6. Let panels cool on a rack. Do not stack warm panels.

## Acceptance

First-article panel passes WI-030 completely before the lot continues.

## Record

Line traveller: date, panel lot, board revision, programme and stencil
identifiers, paste lot, profile identifier, operator, count in, count out.
