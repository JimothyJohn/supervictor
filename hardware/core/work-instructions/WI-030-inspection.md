# WI-030 — Inspection after reflow

Revision A, 2026-12-03. Pre-layout.

**Purpose.** Catch assembly defects before any power is applied.

**Inputs.** Reflowed panels (WI-020), assembly drawing `[LAYOUT]`.

**Tools.** AOI if available, otherwise a ring-light magnifier at 10×;
multimeter.

## Steps

1. AOI every panel with the programme for this revision, or inspect by eye
   against the assembly drawing. Standard: IPC-A-610 Class 2.
2. Look specifically for the defects this board invites:
   - reversed bridge rectifier, TVS or catch diode (a reversed TVS or
     bridge is destroyed, and may take the PD interface with it, the first
     time PoE is applied);
   - bridges on the PHY and on the module's fine-pitch edge;
   - the RJ45 lifted at the back, or contacts not wetted;
   - the transformer rotated 180° (it fits both ways);
   - solder balls or flux pooled between the PoE input parts, where the
     board carries up to 57 V.
3. On the first panel of each lot, with a multimeter and no power: 3.3 V
   rail to ground is not a short; PoE input positive to negative after the
   bridges is not a short `[LAYOUT]` (test point names).
4. Mark defective boards on the panel with a red dot at the location.
   Rework is done at a rework bench by a trained operator, once, and the
   board is inspected again. A board reworked at the module or the PHY is
   recorded as reworked in the unit record when it reaches WI-050.

## Acceptance

No Class 2 defect. No short in step 3.

## Record

AOI log or inspection sheet: panel lot, panels inspected, defects by type
and reference designator, reworked count, rejected count. Defect types are
reviewed after each lot; one that repeats goes back to WI-020 or to the
layout.
