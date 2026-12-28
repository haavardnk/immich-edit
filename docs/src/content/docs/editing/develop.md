---
title: Develop
description: RAW profiles, white balance, tone, color, curves, detail, lens corrections, and effects.
---

Work through **Develop** from top to bottom. Double-click any slider label to reset it, click its
value to type a number (arithmetic like `+0.5` works), or hold a modified section header to preview
without that section. Click a panel's modified dot to reset the whole panel.

## Camera profile and tone

1. **Camera Profile**: **Auto match** picks the matching DCP profile for most RAW files; **Default
   Color** and **Flat** give neutral starting points. Administrators can import custom `.dcp`
   profiles here. When an upgrade replaces or drops a bundled profile, Auto moves to the newer
   one. A photo that picked the old profile by name keeps it, labeled **Retired**, with **Use
   newer** one click away. A RAW file that carries its own baseline exposure, as many phone and
   drone DNGs do, opens at that brightness with white highlights kept white.
2. **White Balance**: RAW files adjust in absolute Kelvin and Tint; non-RAW files use relative
   offsets. Use **Auto WB** or the eyedropper — click a neutral spot or drag a box to average an
   area with a live temperature/tint readout.
3. **Basic**: **Auto** (`Ctrl+U`) sets white balance, tone, presence, and saturation (weighting
   detected faces); **Auto Tone** adjusts tone only. On desktop, hover the histogram to drag
   **Blacks**, **Shadows**, **Exposure**, **Highlights**, and **Whites** directly.
4. **HDR**: **Enable HDR** lets highlights glow brighter than white on an HDR screen, up to the
   **HDR Limit** (+1 to +4 stops). The normal version of the photo does not change, and HDR photos
   open with HDR on.
   - **Show HDR range** (`Shift+J`) works on any screen: it colors everything brighter than white by
     stop, with cyan at the limit. The histogram and scopes then show the HDR range too.
   - HDR previews need an HDR screen and Chrome, Edge, or Safari on iPhone and iPad.
   - [Export](export.md#formats-and-color) keeps the HDR in JPEG, AVIF, HEIC and JPEG XL files.

<!-- SCREENSHOT: capture.cjs develop-desktop + compose.cjs develop-desktop -->
![Desktop Develop panel with Search settings, histogram, Camera Profile, and tone sliders](../../../assets/shots/develop-desktop.png)

<!-- SCREENSHOT: capture.cjs editor-phone + editor-phone-landscape + compose.cjs develop-touch -->
![Phone Develop editor in portrait and landscape orientations](../../../assets/shots/develop-touch.png)

## Color, curves, and black & white

- **Curves**: edit composite RGB, individual R/G/B channels, or Luma. Hold `Alt` while dragging for
  fine control, or click the pop-out button for a larger curve editor.
- **HSL** & **Color Grading**: shift hue, saturation, and luminance per color band, and tint
  shadows, midtones, highlights, and global tone with wheels.
- **Adjust on photo** (`T`): arm targeted adjustment in **HSL**, **Curves**, **Black & White**, or
  **Color Grading**, then drag vertically on the photo to adjust the color or tone under the
  pointer (`Alt` for Hue, `Shift` for Luminance in HSL).
- **Black & White**: enable **Convert to Black & White** for a six-channel monochrome mixer with
  **Shadows** and **Highlights** split-toning wheels.
- **LUT**: apply an admin-imported `.cube` 3D LUT with an **Amount** blend slider (hover to preview
  in the command palette).

## Detail, lens, and effects

Judge detail tools at 100% zoom (`Z`):

- **Detail**: **Capture sharpening** is enabled by default for RAW files. Add creative sharpening
  (with **Masking** to protect smooth areas) and luma/color **Noise Reduction**. For noisy RAWs,
  **AI Denoise** runs once on the server and blends with **Strength** and **Detail** (requires an
  admin-installed model).
- **Lens Corrections**: applies distortion and vignetting automatically to RAW files with a matched
  lens; chromatic aberration is opt-in. When the camera reports no lens, or the match is wrong,
  choose a profile from the **Lens Profile** list; **Auto match** goes back to automatic matching.
  Untick **Enable Profile Corrections** to use no profile; JPEGs start that way, and the line under
  the list reads **Corrections off** until you tick it. Phone and drone DNGs always apply their
  embedded corrections.
- **Lens Blur**: click **Generate depth** (requires the depth model) to blur outside a chosen
  **Focal Range** with circle, hexagon, or octagon **Bokeh** and highlight **Boost**.
- **Effects**: add post-crop **Vignette** and film **Grain**.
