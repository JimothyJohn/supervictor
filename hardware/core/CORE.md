# SV-CORE-A — the generic IoT core Supervictor is built on

Scope D of the hardware line: after the dev kit (`HARDWARE.md`), the sensor
hat (Scope B, `hardware/hat/`) and the integrated node RFQ (Scope C,
`hardware/RFQ-prototype.md`). This file is the specification. It is
**spec-complete and schematic-pending**: requirements, architecture, the
costed BOM (`bom-core.csv`) and the manufacturing work instructions
(`work-instructions/`) are here; the KiCad schematic, layout and enclosure
CAD are the next steps (§11). Written 2026-12-03.

**Verification legend**, as in `hardware/SOURCING.md` plus one status.
*verified* = the primary source was opened that day and the fact read from
it. *snapshot* = a search summary of the source, age unknown. *mirror* = a
price read on 2026-12-03 from `jlcsearch.tscircuit.com`, a third-party
mirror of the JLCPCB parts catalogue, at the highest listed quantity break
(1 000 to 10 000 pieces); it is a catalogue price, not a 10 000-piece quote.
*estimate* = my number, no source; a vendor quote replaces it.

## 1. What it is, in one paragraph

A single small board in a sealed plastic enclosure with **one connector (an
RJ45), one status light and no buttons**. Power and network arrive on the
Ethernet cable (IEEE 802.3af PoE). A phone tapped on the enclosure reads an
NFC tag and opens the device's own page on the fleet endpoint, which is
where a person names it, sees it and fixes it. Inside, an internal header
takes an *application card* that carries whatever the job needs; Supervictor
is the first such card (the current clamp and SHT41 circuit of `hardware/hat/`).
The same firmware, pin map, mTLS identity model and OTA path as today's
Olimex rack carry over.

## 2. Requirements, traced to the six criteria

| # | Criterion (Nick, 2026-12-03) | Requirement on SV-CORE-A | Where |
|---|------------------------------|--------------------------|-------|
| R1 | All work instructions included, so the process can be bid out and then brought in-house | Every production step is a numbered work instruction with inputs, tools, steps, acceptance and record; each says what a vendor quotes and what it takes to do it in-house | `work-instructions/` |
| R2 | Minimal physical interface | One RJ45. One RGB status light behind the enclosure wall. No button, no USB, no switch, no user-accessible screw | §4 |
| R3 | Intuitive user interface | Plug in the cable: it works (DHCP, mTLS uplink, no local setup). Tap a phone: the device's page opens in the browser, no app. The light has four states | §5 |
| R4 | Open source hardware wherever possible | Derived from the Olimex ESP32-POE (hardware under Apache 2.0, *verified* on the Olimex GitHub README). KiCad sources, BOM, enclosure CAD and these instructions published. Open pinouts for expansion (UEXT) and programming (Tag-Connect) | §8 |
| R5 | Under $10 at scale | Core unit COGS at 10 000 units: assembled and tested PCB, enclosure, mount, label. Excludes the application card and its sensors, cables, the PoE source, freight and duty (decided 2026-12-03) | §7 |
| R6 | Universally mountable | One enclosure base that takes screws, a strap or cable tie, adhesive, magnets or a DIN-rail clip without a second part number for the base | §6 |

Decisions taken in the interview on 2026-12-03: it lives in `hardware/`;
the core is Ethernet/PoE, not WiFi; $10 is core COGS at 10 000; setup is by
NFC tap.

## 3. Architecture

```
 RJ45 ── LAN transformer ──(data)── LAN8720A ──RMII── ESP32-WROOM-32E ──I2C── ST25DV04KC ── PCB loop antenna
            │ centre taps                              │   │
            └─ 2 × bridge ── TVS ── PD interface ── buck 48 V→3.3 V      │   └─ RGB status LED
               (spare pairs too)   (TPS2378)       (TX4138)       │
                                                                  └─ application header (UEXT + 4 analog)
 Test pads (Tag-Connect TC2030 pattern): 3V3, GND, EN, GPIO0, TXD0, RXD0
```

| Block | Part | Why this one |
|-------|------|--------------|
| MCU + radio | ESP32-WROOM-32E-N4 | The rack is all WROOM; the edge crate, the OTA A/B layout and the RMII pin map run on it unchanged. It is the only ESP32 family with an Ethernet MAC at this price. The radio stays available for the ESP-NOW mesh root role (`docs/MESH.md`) under the module's own modular approval |
| PHY | LAN8720A | Already driven by the firmware (LAN8710A/8720A). No crystal: the ESP32 supplies the 50 MHz RMII clock on GPIO17, as on the POE-ISO |
| Magnetics and jack | Discrete H1102NL-class transformer plus a bare SMD RJ45 | A magjack with LEDs is about $1.60 (*mirror*, HR911130A); the discrete pair is about $0.27 and keeps the whole board surface-mount. This is the single largest cost decision on the board |
| PoE | Two MB6S bridges, SMAJ58A, TPS2378 PD interface, TX4138 buck straight to 3.3 V | **Non-isolated**, like the Olimex ESP32-POE it is derived from. See §3.1 |
| NFC | ST25DV04KC-IE6S3 on the I2C bus, PCB loop antenna | NFC Forum Type 5, 28.5 pF internal tuning capacitance, open-drain GPO that needs a pull-up, readable by RF with the board unpowered (all *verified*, ST datasheet DS13519 rev 2). Nick has the part on the bench from `uplink` |
| Status | One RGB LED behind a thinned or translucent wall | No light pipe part |
| Programming | Six bare test pads in the Tag-Connect TC2030 pattern | No connector cost. The classic ESP32 ROM loader speaks UART only, so every unit is flashed once at the factory and updated by OTA from then on, as the rack is today |

### 3.1 The isolation decision, and what it costs

802.3 requires a PD to isolate the Ethernet leads from "all accessible
external conductors, including frame ground" (clause 33.4.1; *snapshot*: read
from a 2005 draft copy and working-group slides, not the current published
standard). The Olimex ESP32-POE-ISO does it with an isolated flyback; the
plain ESP32-POE does not and relies on the user never connecting USB while
on PoE (`scripts/rack-flash.sh` carries that warning for the POE2).

SV-CORE-A takes the cheap side of that trade and removes the hazard by
construction instead of by transformer:

- The core has **no accessible conductor other than the RJ45**: no USB, no
  exposed metal, a closed plastic enclosure, a shielded jack whose shield is
  not bonded to circuit ground (through the 1 nF 2 kV capacitor only).
- An application card is at PoE potential. It may hold sensors that are
  entirely inside the enclosure, or sensors that are insulated by their own
  construction and float (the split-core clamp, a thermistor in a plastic
  probe). It must not connect to earth or to another earthed device: no
  grounded shield, no cable to a PC, no 4–20 mA loop shared with a PLC.
  Anything of that kind is an *isolated* application card (digital isolator
  plus isolated DC-DC on the card, where it is paid for only when needed).
- The factory fixture never has PoE and an earthed UART on the unit at the
  same moment (`work-instructions/WI-050`).

An isolated core would add an estimated $1.50–2.50 (flyback transformer,
controller, feedback) and land at or over $10. **This rule needs a
compliance lab's confirmation before a production order** (V1 in §10).

### 3.2 Pin map

Unchanged from the Olimex assignments the firmware is verified on
(`hardware/RFQ-prototype.md` §2), so `board::active` needs one new entry,
not a new board layer.

| Function | GPIO | Note |
|----------|------|------|
| RMII (TXD0, TX_EN, TXD1, RXD0, RXD1, CRS_DV) | 19, 21, 22, 25, 26, 27 | as POE-ISO |
| RMII 50 MHz clock out | 17 | as POE-ISO |
| MDC / MDIO | 23 / 18 | |
| PHY power enable | 12 | strapping pin; keep the Olimex arrangement |
| I2C SDA / SCL | 13 / 16 | ST25DV04KC at its default addresses, and the application header |
| NFC GPO (field detect, RF write) | 34 | input-only; was the Olimex user button; 10 kΩ pull-up doubles as the GPO pull-up |
| Application analog | 32, 33, 35, 36 | 32 is the clamp input today |
| Status LED R / G / B | 2, 4, 15 | proposed; 2 and 15 are strapping pins, checked at schematic |
| UART0 TX / RX, EN, GPIO0 | 1 / 3 | test pads only |

### 3.3 Application header

Fourteen positions, unpopulated on the core (no cost): the ten of Olimex
**UEXT** in its published order (3.3 V, GND, TXD, RXD, SCL, SDA, MISO, MOSI,
SCK, SSEL) followed by GPIO32, 33, 35, 36. A UEXT module on a ribbon works on
the first ten pins; an application card uses all fourteen and is held by
the enclosure, not by the header. Budget for the card: 3.3 V at 150 mA.
Exact footprint, card outline and the wall knock-out for a sensor lead are
fixed with the enclosure (§11 step 3).

### 3.4 Power

PD class 2 (3.84–6.49 W at the PD). The existing board budget is ESP32 plus
PHY at about 2.5 W peak plus 0.5 W for sensors (`hardware/RFQ-prototype.md`
§5), which rules out class 1 and rules out the cheaper 0.4 A XL7005A buck
unless a measured peak says otherwise. Both pair sets are rectified, so
Mode A and Mode B sources and passive 48 V injectors work.

## 4. Physical interface (R2)

| Element | What the user does with it |
|---------|---------------------------|
| RJ45 | Plugs in one cable. That is installation |
| Status light | Reads it at a glance (§5) |
| NFC mark on the lid | Taps a phone |
| QR label (same URL as the tag) | Scans it when the phone has no NFC or the unit is out of reach |

Nothing else. Reset is unplugging the cable. Factory reset and
re-assignment are actions on the device page, delivered over the network or
written to the tag for the firmware to read at boot; there is no hole, pin
or button.

## 5. User interface (R3)

**First use.** Plug the cable into a PoE port. The unit takes a DHCP lease
and uplinks over mTLS with the identity it was given at the factory. The
light goes steady. No WiFi credentials, no pairing, no app.

**Tap.** The tag holds one NDEF URI record:
`https://<endpoint>/d/<device-id>`. iPhone XS and later read it in the
background and show a banner; Android opens it directly. The page is the
device's page on the fleet dashboard (`/ui` today), where an unclaimed
device is named and bound to an owner.

**Why a dynamic tag and not a three-cent sticker.** The firmware rewrites
the record so the URL carries what the network cannot when the network is
the problem: link state, the lease, the last error, a short-lived claim
token that proves the phone was at the device. A dark unit is then
diagnosed by tapping it. The tag also answers with the board unpowered, so
a unit can be identified in its box. If those are not worth $0.35, a static
NTAG sticker in the lid is the cost-down (§7).

**Light.**

| Light | Meaning |
|-------|---------|
| Off | No power |
| Amber, slow pulse | Powered, no link or no lease |
| Blue, slow pulse | On the network, endpoint not reached or identity refused |
| Green, steady (dim after a minute) | Uplinking |
| Any colour, fast blink for 10 s | "Identify" from the device page, or a tap |

Firmware work this implies is listed in §9; none of it is built in this
change.

## 6. Mounting (R6)

One enclosure base, target envelope about 90 × 42 × 28 mm, with all of
these moulded in:

| Method | Feature in the base | Extra part |
|--------|---------------------|-----------|
| Screws | Two keyhole slots, M4 / #8, on the long axis | customer's screws |
| Strap, cable tie, hose clamp (pipe, conduit, strut) | Two through-slots across the base, with a shallow V along the back for round stock | customer's tie |
| Adhesive | Flat recessed land for a foam pad | pad, in the box |
| Magnet (machine frames, cabinets) | Two blind pockets for 10 × 3 mm disc magnets, pressed in at assembly | optional SKU |
| DIN rail (TS35) | The strap slots take a snap-on clip | accessory |

The NFC antenna and the light are on the lid, the face away from the mount,
because a steel mounting surface behind a 13.56 MHz loop detunes it. The
RJ45 exits one short end so the cable can run along a surface in either
direction. Ingress target IP40 (indoor industrial, as the RFQ's 0–50 °C
non-condensing); a gasketed variant is a different lid, not a different
board.

## 7. Cost at 10 000 (R5)

From `bom-core.csv`:

| | USD |
|---|---|
| Nine priced component lines (*mirror*) | 4.61 |
| Passives and small discretes (*estimate*) | 0.35 |
| Bare PCB, assembly, programme and test (*estimate*) | 1.25 |
| Enclosure, tooling share, label, pad, yield, packing (*estimate*) | 1.52 |
| **Core unit COGS** | **7.73** |

Headroom to $10 is $2.27. The $3.12 of estimates would have to be 73 %
low to use it up. Not in the number: the application card, freight, duty
and tariffs, compliance testing, and NRE for layout.

I said in the interview that PoE Ethernet would take most of the budget.
That was wrong for a non-isolated design with discrete magnetics: the whole
Ethernet and PoE chain (PHY, transformer, jack, bridges, TVS, PD interface,
buck) is $1.58 of priced parts.

Levers, not taken in the baseline:

| Change | Saves | Cost of taking it |
|--------|-------|-------------------|
| RTL8201F-VB-CG PHY instead of LAN8720A | 0.17 | A new PHY driver; 0–70 °C part |
| TMI7301 PD interface instead of TPS2378 | 0.25 | Unknown vendor to us, 263 in stock at the mirror, datasheet not read |
| Static NFC sticker instead of ST25DV04KC | 0.35 | Loses offline diagnosis, the claim token and tap-to-identify (§5) |
| 2-layer board | about 0.15 | Decided by the layout engineer, not by cost |
| Isolated PoE | −1.50 to −2.50 | Removes the §3.1 rule |

## 8. Open hardware (R4)

- **Derived from** the Olimex ESP32-POE: PoE front end, PHY wiring, pin
  map. Its GitHub README states "Hardware is released under Apache 2.0
  License" (*verified* 2026-12-03). The reference is its **Rev M2** KiCad
  project (title block dated 2026-06-24), read 2026-12-04 (*verified*):
  TPS2378DDAR PD interface, TX4138 buck from PoE to 5 V with a 33 µH
  inductor, a TPS62A02A from 5 V to 3.3 V, LAN8710A-EZC PHY, an
  LPJ4112CNL magjack, class 0 by default. SV-CORE-A departs from it in
  four places: the buck goes straight to 3.3 V (no 5 V rail, no USB or
  battery to feed; V8), the PHY is the smaller LAN8720A, the magjack
  becomes a discrete transformer and jack, and the class is 2. Scope C was specified against the
  POE-ISO, which is CERN OHL v1.2 and carries share-alike duties
  (`SOURCING.md` §4); deriving from the non-isolated board avoids them.
- **Published by us:** KiCad project, BOM with alternates, enclosure CAD in
  a text-based parametric format with STEP exports, the work instructions,
  fixture drawings and the fixture's test script.
- **Open interfaces:** UEXT for expansion; Tag-Connect pad pattern for
  programming; NDEF URI on an NFC Forum Type 5 tag; IEEE 802.3af.
- **Not open, and no open substitute at this price:** the ESP32 silicon and
  its radio blobs, the PHY, the NFC tag IC.
- **SV-CORE-A is released under CERN-OHL-P v2** (§10 Q1), with the Olimex
  Apache-2.0 notice kept for the derived parts.

## 9. What the firmware and endpoint must gain

Listed so the hardware is not specified against software that does not
exist. None of this is in this change.

1. **One image for every unit.** Today `scripts/flash.sh` bakes
   `DEVICE_NAME` and the device certificate into each build. At volume the
   identity (device id, certificate, key, endpoint host) lives in its own
   flash partition written at the provisioning station, and one signed
   image is flashed to all units.
2. **ST25DV04KC driver**: write the NDEF URI at boot and on state change,
   read a pending-command block at boot, react to GPO.
3. **Status LED** state machine (§5).
4. **Endpoint:** a `/d/<device-id>` route that lands on the device page and
   accepts the claim token; "identify" as a queued device command beside
   `desired_fw`.
5. **`board::active`** entry for SV-CORE-A (same pins as POE-ISO, plus NFC
   and LED).

## 10. Open questions and validation items

Decided by Nick, 2026-12-04:

- **Q1. Licence: CERN-OHL-P v2** (permissive, written for hardware,
  compatible with an Apache-2.0 source). The hat stays MIT.
- **Q2. The radio is populated**: the standard WROOM with its antenna, off
  by default in firmware, so one SKU serves a plain node and a mesh root.
- **Q3. Magnets are an option**, not part of the base SKU. The base still
  has the pockets (§6).

Still open: the isolation rule of §3.1, which a compliance lab settles
(V1), not a preference.

Validation items, each closed on the first prototypes:

| # | Risk | How it is closed |
|---|------|------------------|
| V1 | Non-isolated PD plus the §3.1 enclosure rule satisfies 802.3 isolation and the product-safety standard | Pre-compliance review with a test lab before the production order |
| V2 | H1102NL-class transformer is not rated for PoE current through its centre taps. The load is under 7 W, so tens of milliamps per winding, but DC imbalance can saturate a small core | Measure link margin and error rate at full load on Mode A, on a 100 m cable; fall back to a PoE-rated transformer (higher cost) |
| V3 | NFC read range through the lid with the RJ45 shield and ground planes nearby; loop sized for 28.5 pF | Tune on the first boards; ST's antenna design note and eDesignSuite |
| V4 | iPhone background reading of a Type 5 NDEF URL. One Apple developer-forum report says ST25DV tags are missed when the capability container advertises multi-block read (*snapshot*, unconfirmed) | Test on an iPhone with both capability-container settings |
| V5 | 2.5 W peak budget is a carried-over figure, not a measurement of this board | Measure; revisit PD class and buck choice |
| V6 | Status-light pins 2 and 15 are strapping pins | Check at schematic; move if the LED load disturbs boot |
| V8 | TX4138 regulating 3.3 V from 57 V is a duty cycle near 6 %; its minimum on-time has not been read from the datasheet, and Olimex only uses it down to 5 V | Read the datasheet at schematic; if it cannot, keep Olimex's two-stage arrangement (about $0.10 more, *estimate*) |
| V7 | The $3.12 of estimates in §7 | RFQ to a CM and a moulder (§11 step 4) |

## 11. Next steps

| # | Step | Output | Who |
|---|------|--------|-----|
| 1 | Schematic in KiCad from the Olimex ESP32-POE sources (`kicad-cli` is installed on the Studio as of 2026-12-03) | `hardware/core/kicad/`, ERC clean, netlist, BOM regenerated from the schematic | Claude |
| 2 | Layout, or a layout RFQ on the pattern of `RFQ-prototype.md` | Gerbers, placement, 3D STEP | Claude drafts; a layout engineer for RMII, the PoE creepage and the NFC loop |
| 3 | Enclosure CAD against the board STEP | Parametric source, STEP, printed fit check | Claude; Nick prints |
| 4 | RFQ: CM (fab, assembly, WI-050/060 at their site) and moulder | Quotes that replace the estimates in §7 | Nick sends |
| 5 | Ten prototypes, validation items V1–V6 | Report against §10 | Nick's bench, Claude's firmware |
| 6 | Firmware and endpoint items of §9 | PRs into `dev` | Claude |

## 12. Sources

- Olimex ESP32-POE repository README (licence): https://github.com/OLIMEX/ESP32-POE
- ST25DV04KC datasheet DS13519 rev 2 (copy hosted by SparkFun): https://cdn.sparkfun.com/assets/f/5/4/e/d/st25dv04kc-2450072.pdf
- Apple, "Adding support for background tag reading": https://developer.apple.com/documentation/corenfc/adding-support-for-background-tag-reading
- V4's forum report was read only as a search summary; the thread itself was not opened.
- 802.3 isolation text (draft-era copy): https://grouper.ieee.org/groups/802/3/ad_hoc/isolation/email/pdfV4VwbXDjl5.pdf
- Part prices: `https://jlcsearch.tscircuit.com/components/list.json?search=<mpn>`, read 2026-12-03; LCSC numbers are in `bom-core.csv`.
