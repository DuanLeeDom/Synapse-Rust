# Synapse app icon

**Creature:** a praying mantis in an engraving-style frontal portrait. It follows the same visual
lineage as the ArtCraft/Craft app icons (a creature drawn in ink on a full-bleed coloured tile),
with Synapse's green field instead of an app-specific violet.

## Palette

Sampled from the canonical 2048 px artwork:

| Colour | Hex | Used for |
|---|---|---|
| Ink | `#262523` | line work and the mantis contour |
| Paper | `#EDE6D9` | the figure (the mantis) |
| Synapse green | `#0EB56D` | full-bleed field behind the figure |
| Transparent | — | outside the rounded square |

## Geometry and style

- Full-bleed rounded-square tile, transparent outside, no extra border.
- Engraving-style portrait with long antennae extending across the upper field and the raptorial
  forelegs forming the focal point; wings and body run off the bottom edge.
- macOS renders (`synapse-macos-512.png`) put the tile in Apple's grid (824 of 1024 px, transparent
  margin). Windows, Linux and the runtime window icon use the full-bleed tile.

## Provenance

The owner supplied the canonical artwork (`synapse-original.png`, 2048×2048 PNG, 5,144,180 bytes).
SHA-256: `E4DE42E5F71AE5324518FF0C02C08D65D71078BAB87B927D00A9404D633226E8`.
It is preserved unmodified. Licence: [LICENSE.txt](LICENSE.txt) (MIT).

## Files

| File | What |
|---|---|
| `synapse-original.png` | canonical artwork, untouched (2048 px) |
| `synapse-1024.png` | 1024 px render |
| `synapse.png` | 256 px runtime window/Dock icon, embedded in `synapse.exe` via `include_bytes!` |
| `synapse-macos-512.png` | macOS Dock icon in Apple's grid (512 px) |
| `synapse.ico` | Windows icon, 16–256 px (9 sizes), embedded in `synapse.exe` by `crates/synapse-app/build.rs` |
| `hicolor/<size>/apps/com.duanlee.synapse.png` | Linux icon theme, 16–512 px |
| `hicolor/scalable/apps/com.duanlee.synapse.svg` | scalable theme entry (SVG wrapper embedding the 512 px PNG; the master is raster, not a vector trace) |
| `*.attribution` | provenance sidecar for each derived file (Craft convention) |

## How the icon reaches each OS

- **Windows:** `crates/synapse-app/build.rs` embeds `synapse.ico` as the executable's resource icon
  (Explorer, Start menu, pinned taskbar, Alt-Tab) plus PE version metadata. The runtime window icon
  is set at startup with `ViewportBuilder::with_icon`.
- **Linux:** the runtime window icon plus `with_app_id("com.duanlee.synapse")`, which Wayland matches
  to the `.desktop` file. Install `hicolor/` under `/usr/share/icons/hicolor/`.
- **macOS:** `synapse.ico` is Windows-only; when bundled, `CFBundleIconFile` should point at a
  generated `synapse.icns` (created with `iconutil` on macOS). Run unbundled, the runtime icon set by
  `ViewportBuilder::with_icon` is the Dock and app-switcher icon.

## Regenerate

```powershell
powershell -File packaging/icons.ps1
```

Needs ImageMagick (`magick`). Re-running regenerates every derived PNG, the multi-size `.ico`, the
`hicolor/` tree and the `.attribution` sidecars from `synapse-original.png`.
