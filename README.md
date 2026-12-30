# Extrusion Kit for SolidCraft

![Extrusion Kit overview](images/workshop-card.png)

Draw your frame as sketch lines and get the aluminium extrusion members and a cut list in one step, then print the parts that hold it together. Parametric aluminum extrusion hardware for [SolidCraft](https://solidcraft.io/): extrusion frames with a cut list, `2020`, `2040`, `2060`, `3030`, `3060`, and `4040` T-slot & V-slot end caps (standard, foot, cable pass-through, mounting tab, screw-mount), 90° gusseted corner brackets, joining plates, mount plates, printable T-nuts, snap-in slot covers, twist-in cable clips, and enclosure panel clips.

**Requires SolidCraft 0.70.0 or newer.** If the install fails, update SolidCraft first.

## Install

1. **SolidCraft Workshop:** Open Extrusion Kit on [SolidCraft Workshop](https://workshop.solidcraft.io) and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-extrusion-kit
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

| Tool | In the Extrusion Kit drop-down | Description |
|---|---|---|
| `extrusion-kit.frame-builder` | **Extrusion Frame** | Lays `2020`, `2040`, `3030`, `4040`, `1010` or `1515` T-slot or V-slot members along picked sketch lines, with butt or mitre corners, and replies with a cut list and the number of corner brackets. |
| `extrusion-kit.end-cap` | **Aluminum Extrusion End Cap** | End caps for `2020`, `2040`, `2060`, `4040`, `3030`, `3060`, `1010`, `1515` (T-Slot & V-Slot) in 5 variants: `standard`, `foot`, `cable`, `mount-tab`, `screw`. |
| `extrusion-kit.corner-bracket` | **90° Extrusion Corner Bracket** | 90° corner bracket with triangular side gussets, anti-rotation slot tabs, and bolt holes for `2020`, `3030`, `4040`. |
| `extrusion-kit.joining-plate` | **Extrusion Joining Plate** | Flat `straight`, `l-plate`, or `t-plate` joining plate on 20/30/40 mm pitch with optional slot tab and countersinks. |
| `extrusion-kit.mount-plate` | **Extrusion Mount Plate** | Rectangular adapter plate that screws onto 1–6 slot rows of a 20/30/40 series, with optional counterbores or countersinks, rounded corners, slot keys, and a centred device hole pattern. |
| `extrusion-kit.t-nut` | **Printable T-Slot Nut** | Printable drop-in T-slot nut (`M3`–`M6`, `#10-32`, `1/4-20`, captive hex nut pocket or heat-set insert bore) for 20/30/40 and 10/15 series. |
| `extrusion-kit.slot-cover` | **Snap-In Extrusion Slot Cover** | Snap-in T-slot/V-slot strip cover (`flush` or `cable-arch`) for 20/30/40 series. |
| `extrusion-kit.cable-clip` | **Twist-In Extrusion Cable Clip** | Twist-in slot cable clip (`open` C-clip or `closed` loop) for 20/30/40 series. |
| `extrusion-kit.panel-clip` | **Twist-In Enclosure Panel Clip** | Twist-in enclosure panel retainer clip for 2–10 mm acrylic/polycarbonate sheets. |
| `extrusion-kit.edit-last` | **Edit Last Part** | Reopens the dialog of the last created extrusion part or frame pre-filled with its previous parameters. |
| `extrusion-kit.frame-panel` | **Live Extrusion BOM Panel** | Opens the docked **Extrusion BOM** panel listing extrusion bar lengths (mm/in) and printed hardware counts as you model. |

### Extrusion frame

1. Draw the frame as straight lines in a sketch: a 2D sketch for a flat frame, a 3D sketch for a box or a cube. Put each line where the centre of the extrusion goes.
2. Open **Extrusion Frame**, pick the lines (all from one sketch), and choose the profile, the slot type and the corner joints: **Butt joint (square cuts)**, where the longer member runs through and the other stops at its face, or **Mitre (45° cuts)**.
3. **Create Frame** draws the extrusion section in a sketch of its own (`2020 T-slot section #…`, beside the frame) and lays the members with SolidCraft's own Frame Member. The members follow the sketch when you change it; run the tool again only to change the profile.

The reply lists one row per cut length — profile, length rounded to 0.5 mm, how many — the total length, and `corner_brackets`: one **90° Extrusion Corner Bracket** per pair of members meeting at an angle (`corner_joints` counts the points where members meet; members ending in line are counted as `inline_joints`, for a joining plate). **Cut allowance per member** adds a saw cut to every listed length; the model keeps the exact length. **Add cut list as a printable sheet** creates an A4 (mm) or US Letter (inches) Drawing (`Frame Cut List`) with bar lengths, quantities, subtotals, total length, and bracket/T-nut counts, ready to print or export as PDF. Mitred lengths are long-point (outside) lengths. Members along X, Y or Z are measured exactly; a slanted member is listed at its mean length, so check its angled ends.

The section is simplified for design and cut lists — outline, a slot in every face of every 20/30/40 mm cell, cavity and centre bore — with the slot sizes the T-nuts and end caps use (slot 6 for `2020`/`2040`, slot 8 for `3030`/`4040`, one slot per face on `4040`). It is not a vendor-exact section. Where three or more members end at one point (a cube corner) or a member ends on another's side, SolidCraft fits that end to the other members' outline, so in the model it reaches into their slots; the cut list gives the square saw cut at their face.

### Mount plate parameters

- **Series, rows:** the screw holes sit on the slot grid: one hole line per slot centre line, the lines one series pitch (20, 30 or 40 mm) apart and centred across the plate.
- **Length × width × thickness:** the plate; length runs along the slots, width across the rows.
- **Holes per row, hole pitch:** screw holes along each slot line, centred on the plate.
- **Hole diameter:** `0` picks the series' clearance hole (5.3 mm for 20/30, 6.4 mm for 40); **screw head recess** adds a counterbore (needs at least 4 mm thickness) or a countersink.
- **Corner radius:** `0` keeps sharp corners.
- **Slot alignment keys:** keys on the extrusion face that register in the slot, between neighbouring holes (or one on each side of a single hole); **slot key width** `0` picks the series' tab width and must stay below the slot opening (6 mm for 20, 8 mm for 30/40).
- **Device hole pattern:** four holes for the device, spacing X × Y and diameter, centred on the plate.

Every hole and its head recess keeps at least 2 mm of material to the plate edge, the rounded corners, the other holes and the slot keys; a layout that does not fit is refused with the field to change.

The plate prints flat on Z = 0 with the slot keys up: that face sits against the extrusion, and the screw heads go on the Z = 0 face.

## In SolidCraft

![Extrusion Kit in SolidCraft](images/in-app.png)

### Preview (`v0.4.0`)

| Extrusion frame (4040 cube) |
|---|
| ![Extrusion frame](images/frame-builder.png) |

### Preview (`v0.3.0`)

| Mount plate |
|---|
| ![Mount plate](images/mount-plate.png) |

### Preview (`v0.2.0`)

| Slot cover | Joining plate | Panel clip |
|---|---|---|
| ![Slot cover](images/slot-cover.png) | ![Joining plate](images/joining-plate.png) | ![Panel clip](images/panel-clip.png) |

## Works well with

- **[Brackets](https://workshop.solidcraft.io/plugin/hainlein/brackets)** — Combine extrusion hardware with gusseted L-brackets, corner braces, and desk clamps.
- **[Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures)** — Attach DIN-rail or flanged electronics boxes directly to your aluminum frame.
- **[FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts)** — Add zip-tie anchors, magnet pockets, and panel cutouts to frame accessories.
- **[FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit)** — Prepare parts for printing with heat-set inserts, nut slots, and print orientation checks.
- **[Sim Rig](https://workshop.solidcraft.io/plugin/hainlein/sim-rig)** — Wheelbase, VESA and HOTAS mounts for 4040 and 4080 rigs.
- **[Cable Chain](https://workshop.solidcraft.io/plugin/hainlein/cable-chain)** — Drag chains with end mounts for 2020 and 4040 profiles.

## More plugins by hainlein

All free and open source:

- **Electronics:** [Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures), [Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts), [KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import), [OLED Mockup](https://workshop.solidcraft.io/plugin/hainlein/oled-mockup), [Rack Maker](https://workshop.solidcraft.io/plugin/hainlein/rack-maker), [Smart Home Mounts](https://workshop.solidcraft.io/plugin/hainlein/smarthome-mounts), [Fan & Airflow](https://github.com/Hainlein4711/solidcraft-fan-airflow)
- **Workshop:** [Brackets](https://workshop.solidcraft.io/plugin/hainlein/brackets), [Wall Mounts](https://workshop.solidcraft.io/plugin/hainlein/wall-mounts), [Tool Inserts](https://workshop.solidcraft.io/plugin/hainlein/tool-inserts), [Workshop Jigs](https://workshop.solidcraft.io/plugin/hainlein/workshop-jigs), [Joinery](https://workshop.solidcraft.io/plugin/hainlein/joinery), [Vac Adapter](https://workshop.solidcraft.io/plugin/hainlein/vac-adapter), [Cable Chain](https://workshop.solidcraft.io/plugin/hainlein/cable-chain)
- **3D printing:** [FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit), [FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts), [Project Bundle Exporter](https://workshop.solidcraft.io/plugin/hainlein/project-bundle-export), [OpenSCAD Subset Importer](https://workshop.solidcraft.io/plugin/hainlein/openscad-import), [ArcWeave](https://workshop.solidcraft.io/plugin/hainlein/arcweave), [ArcWeave Exporter](https://workshop.solidcraft.io/plugin/hainlein/arcweave-export)
- **Hobby:** [Board Game Inserts](https://workshop.solidcraft.io/plugin/hainlein/boardgame-inserts), [Keyboard Plates](https://workshop.solidcraft.io/plugin/hainlein/keyboard-plates), [KLE Keyboard Plate Importer](https://workshop.solidcraft.io/plugin/hainlein/kle-import), [Camera Rig](https://workshop.solidcraft.io/plugin/hainlein/camera-rig), [Astro Mounts](https://workshop.solidcraft.io/plugin/hainlein/astro-mounts), [FPV Parts](https://workshop.solidcraft.io/plugin/hainlein/fpv-parts), [Model Rocketry](https://workshop.solidcraft.io/plugin/hainlein/rocketry), [Sim Rig](https://workshop.solidcraft.io/plugin/hainlein/sim-rig), [Bike & Vanlife](https://workshop.solidcraft.io/plugin/hainlein/bike-vanlife), [Hydro & Aqua](https://workshop.solidcraft.io/plugin/hainlein/hydro-aqua)

## Feedback

Found a bug or missing an extrusion profile? Leave a comment on the [SolidCraft Workshop page](https://workshop.solidcraft.io/plugin/hainlein/extrusion-kit) or open an issue on [GitHub Issues](https://github.com/Hainlein4711/solidcraft-extrusion-kit/issues). Every comment is read and answered.

## Build & Test

```sh
./build.sh
```

## Support

[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B.svg?logo=ko-fi&logoColor=white)](https://ko-fi.com/hainlein) [![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-FFDD00.svg?logo=buy-me-a-coffee&logoColor=black)](https://www.buymeacoffee.com/spookyger0)

Extrusion Kit is free and open-source (`MIT OR Apache-2.0`). If it saves you time or helps with your projects, you can optionally support its development on [Ko-fi](https://ko-fi.com/hainlein) or [Buy Me a Coffee](https://www.buymeacoffee.com/spookyger0).

## Licence

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).

### Live Docked Panel

![Live Extrusion BOM Panel in SolidCraft](images/live-panel.png)
