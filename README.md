# Extrusion Kit for SolidCraft

![Extrusion Kit overview](images/workshop-card.png)

Parametric aluminum extrusion hardware for [SolidCraft](https://solidcraft.io/): `2020`, `2040`, `2060`, `3030`, `3060`, and `4040` T-slot & V-slot end caps (standard, foot, cable pass-through, mounting tab, screw-mount), 90° gusseted corner brackets, joining plates, mount plates, printable T-nuts, snap-in slot covers, twist-in cable clips, and enclosure panel clips.

**Requires SolidCraft 0.68.0 or newer.** If the install fails, update SolidCraft first.

## Install

1. **SolidCraft Workshop:** Open Extrusion Kit on [SolidCraft Workshop](https://workshop.solidcraft.io) and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-extrusion-kit
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

| Tool | Description |
|---|---|
| `extrusion-kit.end-cap` | End caps for `2020`, `2040`, `2060`, `4040`, `3030`, `3060` (T-Slot & V-Slot) in 5 variants: `standard`, `foot`, `cable`, `mount-tab`, `screw`. |
| `extrusion-kit.corner-bracket` | 90° corner bracket with triangular side gussets, anti-rotation slot tabs, and bolt holes for `2020`, `3030`, `4040`. |
| `extrusion-kit.joining-plate` | Flat `straight`, `l-plate`, or `t-plate` joining plate on 20/30/40 mm pitch with optional slot tab and countersinks. |
| `extrusion-kit.mount-plate` | Rectangular adapter plate that screws onto 1–6 slot rows of a 20/30/40 series, with optional counterbores or countersinks, rounded corners, slot keys, and a centred device hole pattern. |
| `extrusion-kit.t-nut` | Printable drop-in T-slot nut (`M3`–`M6`, captive hex nut pocket or heat-set insert bore) for 20/30/40 series. |
| `extrusion-kit.slot-cover` | Snap-in T-slot/V-slot strip cover (`flush` or `cable-arch`) for 20/30/40 series. |
| `extrusion-kit.cable-clip` | Twist-in slot cable clip (`open` C-clip or `closed` loop) for 20/30/40 series. |
| `extrusion-kit.panel-clip` | Twist-in enclosure panel retainer clip for 2–10 mm acrylic/polycarbonate sheets. |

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
