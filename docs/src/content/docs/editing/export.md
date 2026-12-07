---
title: Export
description: Export formats, color spaces, resizing, output sharpening, watermarks, and Immich upload.
---

Open **Export** from the tool rail (or **Share** on phone and tablet) to render full-resolution
files on the server, either for one photo or a grid selection.

## Formats and color

- **Formats**: JPEG (8-bit), PNG (8/16-bit), TIFF (8/16-bit), WebP (8-bit lossy or lossless), HEIC
  (8-bit), AVIF (8-bit), and JPEG XL (8/16-bit).
- **Color space**: **sRGB** or **Display P3** with embedded ICC profile and automatic gamut
  mapping.
- **Resize**: constrain by width × height, megapixels, or percentage, with optional upscaling.
- **Output sharpening**: post-resize sharpening tuned for **Screen**, **Matte**, or **Glossy**
  paper at low, standard, or high strength.
- **Metadata**: keep safe EXIF (all, all except GPS location, or none). Capture time, time zone,
  location, and description come from Immich, so corrections made there carry into the exported
  file.
- **Watermark**: overlay an admin-imported PNG watermark with configurable size, opacity, inset,
  and 9-point placement.
- **Filenames**: format output names with `{name}`, `{date}`, `{seq}`, and `{preset}` tokens.

<!-- SCREENSHOT: capture.cjs export-desktop + compose.cjs export-desktop -->
![Desktop Export panel with Immich upload toggle, file format options, and presets](../../../assets/shots/export-desktop.png)

## Destinations

### Upload to Immich

Uploads the rendered file back to Immich, copying the original's date, time zone, location,
description, and rating:

- Add to albums, apply tags, or copy the favorite state.
- **Stack with original**: group the export with the RAW (either can be the stack primary).
- **Replace original**: transfers albums, shared links, favorite state, and stack to the upload,
  then moves the original to the Immich trash. Requires Immich trash to be enabled and owner
  permissions. For an original from an external library, Immich needs write access to the library
  folder to delete the file; without it, the next library scan imports the original again.
  The upload takes the original's place in the grid, and the editor returns where **Back** would,
  on the upload. The export button then reads **Replace original in Immich** (or **Replace 124
  originals in Immich**). Replace original is never remembered on its own; save it into an
  export preset to reuse it.
- **Upload conflict policy**: when re-exporting a photo, choose **Keep both**, **Replace**, or
  **Skip**.

### Save, share, or copy

- **Download**: saves a single file or a ZIP archive for batch selections. Enable **Save exports
  automatically** in **Settings** > **Preferences** to download as soon as a render finishes.
- **Share**: sends a single exported photo to your device's native share sheet where supported.
- **Copy image**: copies the rendered photo to the clipboard as a PNG.

## Export presets and batch jobs

The menu at the top of the export panel names the current **export preset**. Pick a preset to
apply its settings and destination, or **No preset** to go back to the app's default settings.
After you change a setting the menu shows **Edited**: open it
and choose **Update preset** to save the change into that preset, **Revert** to go back to it, or
**Save as new preset…** to keep both. Preset names are unique, ignoring case. Rename or delete a
preset from its **⋯** menu, there or under **Settings** > **Account** > **Export presets**.

Choose **Set as default** in a preset's **⋯** menu in the export panel to make every new export
window (the editor's Export panel, the grid's export panel and the **Share** sheets) open on that
preset, including its destination and **Replace original**. Without a default, every new export
window opens on the app's default settings with **No preset**.

Choose **Export with several presets** to tick more than one and export with all of them at once —
each destination runs as a persistent background job with progress, retry for failed photos, and
optional browser completion notifications. A job exports each photo with the edits it had when the
job started; later edits wait for the next export. A toast follows each job, from a selection or
from the editor; **Details** opens it in **Jobs**, which never opens by itself. A preset that
replaces the original runs on its own, not beside another upload preset.
