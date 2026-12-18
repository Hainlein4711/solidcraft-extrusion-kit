# Extrusion Kit for SolidCraft

![Extrusion Kit overview](images/workshop-card.png)

Parametric aluminum extrusion hardware for [SolidCraft](https://solidcraft.io/): `2020`, `2040`, `2060`, `3030`, `3060`, and `4040` T-slot & V-slot end caps (standard, foot, cable pass-through, mounting tab, screw-mount), 90° gusseted corner brackets, printable T-nuts, and twist-in cable clips.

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
| `extrusion-kit.t-nut` | Printable drop-in T-slot nut (`M3`–`M6`, captive hex nut pocket or heat-set insert bore) for 20/30/40 series. |
| `extrusion-kit.cable-clip` | Twist-in slot cable clip (`open` C-clip or `closed` loop) for 20/30/40 series. |

## Build & Test

```sh
./build.sh
```

## Licence

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).
