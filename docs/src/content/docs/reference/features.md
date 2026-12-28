---
title: Features
description: Verified capability matrix for immich-edit.
---

Availability is strictly `✓ Yes` or `✗ No`. `✗ No` reflects absence in this version and is not a
roadmap promise.

## Library, map, and culling

| Capability | Available | Notes |
| --- | :---: | --- |
| Browse timeline, albums, people, tags, folders, favorites, edited, archive, hidden | ✓ Yes | Connected Immich library |
| Album create, rename, describe, cover, pin, remove, delete, leave | ✓ Yes | Photos stay in Immich; owner/editor roles enforced; pin needs Immich 4.0+ |
| Hierarchical tag tree (create, rename, recolor, sub-tags, delete) | ✓ Yes | Rename requires Immich 3.3+; managed `immich-edit/` tags hidden |
| Smart CLIP search, filename, description, path, and OCR search | ✓ Yes | Smart/OCR require Immich support |
| Multi-faceted filters (rating, label, reject, camera, lens, place, date, size, etc.) | ✓ Yes | Persisted in URL; ranges/multi-pick expand on Immich 3.2+, and in smart search on 4.0+ |
| Saved views and per-view sort order | ✓ Yes | Stored per account |
| Configurable grid thumbnail overlays (Hover only, Icons, Full) | ✓ Yes | Choose icons and up to 4 detail lines; stored per account |
| Ratings, favorites, tags, color labels, rejects, descriptions | ✓ Yes | Written to Immich after one-time consent; owned photos only |
| Selection bar (Organise, Edits, Metadata, compare, export, trash) and culling bar | ✓ Yes | Every layout; shared photos show their owner and can be deselected |
| Bulk capture time: shift, set by a photo, sync cameras, one time for all, from file names | ✓ Yes | [Metadata](../editing/metadata.md); owned photos and videos |
| Bulk descriptions and copy/paste of description, location, tags, and rating | ✓ Yes | [Metadata](../editing/metadata.md) |
| Title, creator, copyright, camera, lens, and exposure fields | ✗ No | Immich cannot store them; a creator and copyright given at import go into exports |
| Import from a folder, files or a drop, with preview, known-photo check, RAW or JPEG choice, albums, tags, preset, creator, copyright and renaming | ✓ Yes | [Import](../editing/import.md); desktop layout |
| Import into an external library, by date, in the same folders or in one folder | ✓ Yes | [Destination](../editing/import.md#choose-where-they-go); needs a [writable mount](../hosting/external-libraries.md) |
| Continue an interrupted import | ✓ Yes | Choose the same folder again |
| Map view of geotagged photos, map place search, fullscreen map, and photo info mini map | ✓ Yes | [Map and geotagging](../editing/map.md) |
| Set, move, remove, drag-drop, bulk, and copy/paste photo and video locations | ✓ Yes | Owned items; Undo for every change |
| Saved and recent places (with radius-based photo labels), street addresses, coordinates, and map links in place search | ✓ Yes | [Map and geotagging](../editing/map.md#saved-and-recent-places) |
| Geotagging from GPX, KML, and TCX tracks with per-camera and per-track time zones and shifts, reference pins, and capture-time correction | ✓ Yes | [Map and geotagging](../editing/map.md#geotag-photos-from-a-track) |
| Video playback in the loupe, with culling, tags, albums, and fullscreen | ✓ Yes | [Browse and cull](../editing/browse-and-cull.md#play-videos); no video editing or export |
| Two-photo compare, 9-photo survey, face-aware zoom, peek (`W`) | ✓ Yes | Survey needs 3 photos and is desktop/tablet; phones use compare |
| Virtual copies | ✓ Yes | Independent local edits sharing Immich metadata |
| Move owned photos to Immich trash (with Undo) | ✓ Yes | Refused when Immich trash is disabled |
| Permanent deletion, partner sharing, public links, memories | ✗ No | Use Immich |

## RAW and image input

| Capability | Available | Notes |
| --- | :---: | --- |
| RAW formats decoded by rawler (Bayer, X-Trans, Super CCD) | ✓ Yes | [Supported formats](formats.md) |
| Linear and Bayer DNG with embedded phone/drone corrections | ✓ Yes | ProRAW profile gain table map skipped |
| JPEG, PNG, TIFF, WebP, HEIC, AVIF, JPEG XL, GIF, BMP input | ✓ Yes | Single still frame for animated/multipage files |
| Sigma `.x3f`, PSD/PSB, OpenEXR, HDR/PFM, CMYK/float TIFF | ✗ No | — |
| Pixel-shift / multi-frame RAW merge | ✗ No | Decodes first sub-frame only |

## Develop, detail, and geometry

| Capability | Available | Notes |
| --- | :---: | --- |
| Auto adjust, Auto Tone, Auto WB, WB point/box eyedropper | ✓ Yes | Kelvin + tint for RAW; face-weighted Auto |
| Exposure, tone, presence (texture, clarity, dehaze), vibrance, saturation | ✓ Yes | — |
| Per-photo HDR with an HDR limit, previewed on HDR screens | ✓ Yes | Gain-map, PQ and HLG photos open as HDR; preview in Chrome, Edge and iPhone or iPad Safari, also in the loupe, Compare, Survey and viewer window, with HDR files and edited photos in the grid at a gentler level (Limited, Full or Off per browser) and an optional HDR tile mark; an HDR range overlay on any screen, and light above white in the histogram, waveform, RGB parade and vectorscope; JPEG exports carry a gain map; AVIF, HEIC and JPEG XL export Rec.2020 PQ; PNG, WebP and TIFF stay SDR |
| RAW clipped-highlight reconstruction and hot/dead pixel repair | ✓ Yes | Automatic before demosaic |
| RCD demosaic for Bayer sensors, Markesteijn-style demosaic for X-Trans | ✓ Yes | Automatic; same result in preview and export |
| RGB and Luma curves (with pop-out editor), HSL, Color Grading, B&W mixer | ✓ Yes | [Develop](../editing/develop.md) |
| Targeted on-photo adjustment (`T`) and histogram zone drag | ✓ Yes | — |
| DCP camera profiles and `.cube` 3D LUTs | ✓ Yes | Bundled DCPs + admin imports |
| Custom camera ICC input profiles or `.cube` LUT export | ✗ No | — |
| Automatic lens distortion/vignette profiles and opt-in CA fix | ✓ Yes | Admin-configurable default |
| Capture sharpening, creative sharpening, wavelet luma/color NR | ✓ Yes | CPU and GPU |
| AI Denoise (RAW) and depth-based Lens Blur | ✓ Yes | Requires admin-installed models |
| AI super-resolution, moiré removal, manual defringe | ✗ No | — |
| Crop, custom/saved ratios, straighten, keystone, corner handles, Guided upright | ✓ Yes | [Masks, retouch, and crop](../editing/masks-and-retouch.md) |
| Automatic upright | ✗ No | — |

## Masks and retouch

| Capability | Available | Notes |
| --- | :---: | --- |
| AI masks: Subject, Background, People, Sky, Depth, Scene, Click/Box select | ✓ Yes | Requires admin-installed models; People picks a named person and needs EoMT Small; optional SAM 3 (GPU only) adds face, body and clothing parts |
| Single-instance isolation other than people, text prompts | ✗ No | — |
| Brush, linear, radial, polygon, luminance range, color range masks | ✓ Yes | Add, subtract, intersect; up to 8 layers / 32 shapes |
| Local tone, WB, saturation, vibrance, texture, clarity, sharpening | ✓ Yes | NR, dehaze, HSL, and curves remain global |
| Heal and clone strokes with Visualize dust mode | ✓ Yes | Non-destructive, source-patch based |
| Generative fill, AI object removal, auto dust detection, red-eye | ✗ No | — |

## Workflow and workspace

| Capability | Available | Notes |
| --- | :---: | --- |
| Undo/redo, saved history, snapshots, versions, split/side-by-side compare | ✓ Yes | [Presets, history, and versions](../editing/presets-and-history.md) |
| Presets (0–200% amount, hover preview, JSON import/export) and selective copy/paste | ✓ Yes | — |
| Command palette (`Ctrl+K`), settings search, Quick pins, custom section order | ✓ Yes | [Workspace](../editing/workspace.md) |
| Custom per-account keyboard shortcuts | ✓ Yes | [Keyboard shortcuts](shortcuts.md) |
| Histogram, waveform, RGB parade, vectorscope, floating scope (`S`), Navigator | ✓ Yes | — |
| Secondary-display Viewer window, grey background, clipping (`J`), Soft proof | ✓ Yes | Viewer window is desktop only |
| Desktop, tablet, and phone layouts + installable PWA + Light/Dark/System themes | ✓ Yes | PWA requires trusted HTTPS |
| HDR/panorama/focus merge, tethering, plugins, external-editor handoff | ✗ No | — |

## Export and hosting

| Capability | Available | Notes |
| --- | :---: | --- |
| Full-resolution export up to 65,535 px (JPEG, PNG, TIFF, WebP, HEIC, AVIF, JXL) | ✓ Yes | 16-bit for PNG, TIFF, JXL |
| sRGB, Display P3, Adobe RGB and ProPhoto RGB output with automatic gamut mapping and safe EXIF | ✓ Yes | ProPhoto at 16 bits only; writes corrected Immich time, GPS, and description, and the creator and copyright from import; Rec.2020 only as HDR PQ; no linear output |
| Resize, output sharpening, watermarks, filename templates, export presets, batch jobs | ✓ Yes | [Export](../editing/export.md) |
| Immich upload, stacking, replace original, conflict policy | ✓ Yes | — |
| DNG/PSD export or XMP sidecar round-trip | ✗ No | — |
| Multi-user Immich auth + Immich OAuth carry-over | ✓ Yes | [OAuth sign-in](../hosting/oauth.md) |
| Linux Vulkan GPU, macOS native Metal, CPU fallback, browser WebGPU previews | ✓ Yes | [Rendering](../hosting/rendering.md) |
