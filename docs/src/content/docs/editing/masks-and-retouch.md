---
title: Masks, retouch, and crop
description: Local AI and manual masks, heal and clone retouching, crop, straighten, and perspective.
---

Local adjustments, spot removal, and framing live in the **Masks**, **Retouch**, and **Crop** tabs.

## Masks

Each photo supports up to 8 mask layers (up to 8 shapes per layer, 32 shapes total). Every mask
layer has its own exposure, tone, white balance, saturation, vibrance, texture, clarity, and
sharpening sliders.

<!-- SCREENSHOT: capture.cjs masks-desktop + compose.cjs masks-desktop -->
![Desktop Masks panel with overlay toggle and AI and manual mask tools](../../../assets/shots/masks-desktop.png)

### Build a mask

Start a layer with an AI selection or a manual shape, then refine it with **Add**, **Subtract**,
or **Intersect**:

- **AI masks** (require admin-installed models): **Subject**, **Background**, **People**, **Sky**,
  **Depth**, **Scene**, **Click to select**, and **Box select**. In **Click to select**, click to
  include or `Shift`-click / right-click to exclude.
- **People** lists **Everyone** and each person Immich found in the photo, by name or as
  **Person N** when unnamed; pick one to mask that whole person. It needs EoMT Small as the Scene
  model.
- With the optional **SAM 3** model (**Face and body**), **Everyone** and each person open
  **Whole person** and their parts: **Face** (Face, Face skin, Eyes, Iris, Eyebrows, Lips, Teeth,
  Mouth), **Body** (Skin, Hair, Hands), and **Clothing** (All clothing, Upper body, Lower body,
  Shoes). A part of one person reads like `Lips · Hanne Kristiansen`. Until SAM 3 is installed, a
  server that can run it ends the **People** list with a locked **Face and body** row: it takes
  administrators to **Administration** > **Models** and tells others to ask an administrator. SAM 3
  runs on the GPU only; see [AI models](../hosting/administration.md#ai-models).
- **Scene** opens four groups: **Landscape**, **Plants**, **Buildings & streets**, and
  **Animals & vehicles**. Each group lists the classes the server's Scene model can find;
  **Snow** needs EoMT Small.
- **Manual shapes**: **Brush**, **Linear gradient**, **Radial gradient** (rotatable), **Polygon**,
  **Luminance range**, and **Color range**.
- **Range sampling**: toggle **Sample** on a luminance or color range mask and click or drag a box
  on the photo (`Shift` adds to the sample).

### Fast mask controls

- Hold `Alt` while painting with **Brush** to erase temporarily.
- Hold `Alt` + scroll to resize a brush, linear, radial, or polygon mask; `Alt+Shift` + scroll
  adjusts feather.
- Press `Shift+O` to cycle mask overlay modes (tint, color on B&W, white on black); hover any layer
  or shape row on desktop (or hold on touch) to preview its coverage.
- Drag layer or shape rows to reorder them.

## Retouch

Use **Retouch** for non-destructive **Heal** (blends texture and tone) and **Clone** (copies pixels
directly) strokes:

1. Paint over a spot or distraction; immich-edit picks a nearby source patch automatically (on
   touch, the first tap sets the source, then one finger paints).
2. Drag the source ring to refine the sample area, or adjust **Size**, **Feather**, and **Opacity**
   for the selected stroke.
3. Toggle **Visualize** to highlight sensor dust and faint spots in high contrast.

## Crop and transform

Open **Crop** (`Shift+R`) to frame, level, and correct perspective:

- **Crop**: pick an aspect ratio chip, type a custom ratio, or select **Save ratio** to keep it.
  Rotate 90° or flip from the action row above.
- **Straighten** (`A`): drag a line along a horizon or vertical edge to level the photo
  (`Shift`+drag inside the crop does the same). On touch, drag the live straighten dial.
- **Perspective & Guided upright**: adjust vertical/horizontal keystone and aspect, drag four
  **Corner handles**, or toggle **Guided upright** and draw 2–4 vertical (blue) and horizontal
  (amber) lines to solve perspective automatically.

<!-- SCREENSHOT: capture.cjs crop-desktop + compose.cjs crop-desktop -->
![Desktop Crop and Transform panel with crop overlay, aspect ratios, and Guided upright](../../../assets/shots/crop-desktop.png)
