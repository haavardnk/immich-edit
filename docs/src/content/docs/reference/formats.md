---
title: Supported formats
description: Supported RAW cameras, image input/export formats, color spaces, and platform limits.
---

## RAW input

RAW decoding uses `rawler`. Rows marked **Tested** have committed end-to-end fixtures.

| Vendor | Formats | Status |
| --- | --- | --- |
| Sony | `.arw`, `.sr2`, `.srf` | `.arw` tested |
| Canon | `.cr2`, `.cr3`, `.crw` | `.cr2`, `.cr3` tested |
| Nikon | `.nef`, `.nrw` | `.nef` tested |
| Fujifilm | `.raf` | Bayer, X-Trans and Super CCD tested |
| Panasonic | `.rw2` | Tested |
| Olympus / OM System | `.orf` | Tested |
| Pentax | `.pef`, `.dng` | Tested |
| Leica | `.rwl`, `.dng` | Tested |
| Hasselblad | `.3fr`, `.fff` | Decoder support |
| Phase One | `.iiq` | Decoder support |
| Ricoh | `.dng` | Tested |
| Apple, Google, LG, other phones | `.dng` | iPhone 8 & Nexus 5X tested; ProRAW decodes |
| DJI | `.dng` | Mini 2 tested |
| Adobe DNG | Linear and Bayer `.dng` | Tested |
| Sigma | `.x3f` | Not supported |

**Notes:**
- Phone and drone DNG lens shading, vignette, and distortion opcodes are always applied; fisheye
  warps, map tables, and iPhone ProRAW profile gain table maps are skipped.
- Pixel-shift and multi-frame RAWs decode only their first sub-frame.
- 2×2 Bayer and 6×6 X-Trans sensors use the built-in demosaic. Super CCD and four-color sensors go
  through `rawler`'s own demosaic; other color filter patterns are not supported.

## Image input and export

| Format | Input | Export | Export bit depth |
| --- | :---: | :---: | --- |
| DNG | ✓ | ✗ | — |
| JPEG | ✓ | ✓ | 8-bit |
| PNG | ✓ | ✓ | 8-bit or 16-bit |
| TIFF | ✓ | ✓ | 8-bit or 16-bit |
| WebP | ✓ | ✓ | 8-bit (lossy or lossless) |
| HEIC / HEIF | ✓ | ✓ | 8-bit (10-bit HDR) |
| AVIF | ✓ | ✓ | 8-bit (10-bit HDR) |
| JPEG XL | ✓ | ✓ | 8-bit or 16-bit |
| GIF, BMP | ✓ | ✗ | — |
| PSD, PSB, OpenEXR, HDR, PFM | ✗ | ✗ | — |

- PNG and TIFF input accept integer 8/16-bit RGB, RGBA, and grayscale (no float, CMYK, or
  unsupported tiled TIFF).
- Animated or multipage containers decode a single still frame.
- Exports support **sRGB**, **Display P3**, **Adobe RGB** and **ProPhoto RGB** (16-bit PNG,
  TIFF and JPEG XL only), with embedded ICC profiles (JPEG XL encodes the space natively), and up
  to 65,535 px on the long edge.
- HDR input opens as HDR: JPEGs with a gain map (ISO 21496-1 or Adobe `hdrgm`, such as Ultra HDR),
  HEIC and AVIF with an ISO 21496-1 gain map or an iPhone HDR gain map, and HEIC, AVIF and JPEG XL
  with the PQ or HLG transfer in their CICP color tags.
- HDR exports of a photo with HDR on:
  - JPEG is a gain-map JPEG (ISO 21496-1, with Adobe `hdrgm` XMP and an MPF index): the SDR image
    plus a full-resolution gain map, in the chosen color space.
  - AVIF and HEIC are 10-bit and JPEG XL is 16-bit, all Rec.2020 with the PQ transfer and SDR
    white at 203 cd/m². The chosen color space only bounds the colors.
  - PNG, WebP and TIFF stay SDR.

## Video playback

Videos play in the loupe from the stream Immich serves, so what plays depends on Immich's
**Video transcoding** settings. Under Immich's default policy, a video in a codec browsers cannot
decode, such as an iPhone HEVC clip, plays as Immich's H.264 transcode once that job finishes.
Until then, or when the policy is set to keep originals, the browser receives the original and may
refuse it. Videos cannot be edited or exported.

## Platforms and browsers

| Host | Image rendering | AI models |
| --- | --- | --- |
| Linux `amd64` + Vulkan GPU | GPU, CPU fallback | WebGPU, CPU fallback |
| Linux `amd64` (CPU only) | Software rasterizer (`llvmpipe`), CPU fallback | CPU only |
| Linux `arm64` + Vulkan GPU | GPU, CPU fallback | CPU only |
| Linux `arm64` (CPU only) | Software rasterizer (`llvmpipe`), CPU fallback | CPU only |
| macOS native | Metal, CPU fallback | WebGPU, CPU fallback |
| macOS Docker | Software rasterizer (`llvmpipe`), CPU fallback | CPU only |

Desktop, tablet, and phone viewports are all supported. Browsers with WebGPU (current Chromium,
Edge, Safari) draw local previews over HTTPS or `localhost`; other browsers and plain HTTP fall back
to server previews seamlessly.
