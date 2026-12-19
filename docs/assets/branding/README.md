# EasyNet brand assets

Source artwork:

- `easynet-logo-light.png` — full logo for light surfaces (1254 × 1254).
- `easynet-logo-dark.png` — full logo for dark surfaces (1254 × 1254).

The mark uses the globe, network nodes, orbital trajectory and paper-plane motif.

## Derived assets

| File | Purpose |
|---|---|
| `easynet-logo-light-rounded.png` / `easynet-logo-dark-rounded.png` | Rounded full-logo previews for README/docs and UI surfaces (transparent corners). |
| `easynet-app-icon-dark-rounded-1024.png` / `easynet-app-icon-light-rounded-1024.png` | Rounded app-icon previews for documentation/store mockups. |
| `easynet-app-icon-dark-1024.png` | Opaque 1024 app-icon master (RGB, no alpha) used as the source for store/app icons. |

Rules:

- **iOS App Store icon** (`app/ios/.../AppIcon-1024.png`) must be opaque RGB, 1024 × 1024,
  with square corners; iOS applies the mask. It uses the dark logo.
- **Android launcher icons** (`app/android/res/mipmap-*/ic_launcher.png`) use the same opaque
  dark logo at mdpi/hdpi/xhdpi/xxhdpi/xxxhdpi sizes.
- **macOS icon** (`app/macos/AppIcon.icns`) uses the dark logo in a rounded square with a
  transparent outer margin and all required retina sizes.
- **Docs/README** use the rounded light/dark variants so the artwork sits cleanly on both
  GitHub themes; rounded app-icon previews are for store descriptions and mockups.
