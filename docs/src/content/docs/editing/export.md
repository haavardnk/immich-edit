---
title: Export
description: Export formats, color spaces, resizing, output sharpening, watermarks, and Immich upload.
---

Open **Export** from the tool rail (or **Share** on phone and tablet) to render full-resolution
files on the server, either for one photo or a grid selection.

## Formats and color

- **Formats**: JPEG (8-bit), PNG (8/16-bit), TIFF (8/16-bit), WebP (8-bit lossy or lossless), HEIC
  (8-bit, 10-bit HDR), AVIF (8-bit, 10-bit HDR), and JPEG XL (8/16-bit).
- **Color space**: **sRGB**, **Display P3**, **Adobe RGB** or **ProPhoto RGB**, with an
  embedded ICC profile and automatic gamut mapping. ProPhoto RGB needs a 16-bit PNG, TIFF or JPEG
  XL export, since 8 bits band visibly in so wide a space; choosing it sets **16-bit**, and an
  8-bit-only format moves the export to Adobe RGB. **Soft proof** in the editor previews this
  space ([viewing and proofing tools](workspace.md#viewing-and-proofing-tools)).
- **Include HDR**: on by default for photos with [**Enable HDR**](develop.md#camera-profile-and-tone)
  on. An HDR JPEG looks normal on SDR screens. AVIF, HEIC and JPEG XL have no SDR version, so check
  them on an SDR screen before sharing. PNG, WebP and TIFF export SDR. See
  [Supported formats](../reference/formats.md#image-input-and-export).
- **Resize**: constrain by width × height, megapixels, or percentage, with optional upscaling.
- **Output sharpening**: post-resize sharpening tuned for **Screen**, **Matte**, or **Glossy**
  paper at low, standard, or high strength.
- **Metadata**: keep safe EXIF (all, all except GPS location, or none). Capture time, time zone,
  location, and description come from Immich, so corrections made there carry into the exported
  file. A creator and copyright given at [import](import.md) are added when the
  camera set none.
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
- **Replace original**: moves albums, shared links, favorite state, and stack to the upload, then
  moves the original to the Immich trash. You must own the photo, and the Immich trash must be on.
  It is off for every new export unless an export preset turns it on. For external libraries,
  Immich needs write access to the folder; otherwise the next scan imports the original again.
- **Upload conflict policy**: when re-exporting a photo, choose **Keep both**, **Replace**, or
  **Skip**.

### Save, share, or copy

- **Download**: saves a single file or a ZIP archive for batch selections. Enable **Save exports
  automatically** in **Settings** > **Preferences** to download as soon as a render finishes.
- **Share**: sends a single exported photo to your device's native share sheet where supported.
- **Copy image**: copies the rendered photo to the clipboard as a PNG.

## Export presets and batch jobs

- **Pick and update**: the menu at the top of **Export** names the current preset (or **No preset**
  for app defaults). After changing a setting, the menu shows **Edited** — open it to **Update
  preset**, **Revert**, or **Save as new preset…** (names are unique, ignoring case). Rename or
  delete presets from the **⋯** menu or under **Settings** > **Account** > **Export presets**.
- **Default preset**: choose **Set as default** in a preset's **⋯** menu to open every new export
  panel and **Share** sheet on that preset, including its destination and **Replace original**.
- **Batch jobs**: choose **Export with several presets** to run multiple destinations at once
  (a **Replace original** preset always runs on its own). Each destination runs as a persistent
  background job using the edits active when it started, with progress, retry, and completion
  toasts (**Details** opens **Jobs**).
