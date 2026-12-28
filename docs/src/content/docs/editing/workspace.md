---
title: Workspace
description: Desktop, tablet, and phone layouts, command palette, viewer window, and customization.
---

immich-edit adapts to desktop, tablet, and phone screens while sharing the same tools and account
settings across every device.

## Desktop, tablet, and phone

- **Desktop**: left library sidebar, central photo stage, optional bottom filmstrip, and right tool
  rail (**Develop**, **Masks**, **Retouch**, **Crop**, **Export**). Drag the inspector edge to
  resize or collapse it; width and state persist.
- **Tablet**: touch layout with a collapsible sidebar in landscape and a side inspector in the
  editor.
- **Phone**: bottom navigation bar for browsing, bottom tool bar with a resizable tray in portrait,
  and a side panel in landscape. Drag a sheet's handle down to dismiss it.

Override the automatic layout per browser under **Settings** > **Preferences** > **Layout**
(**Auto**, **Desktop**, or **Touch**).

<!-- SCREENSHOT: capture.cjs workspace-desktop + compose.cjs workspace-desktop -->
![Desktop editor workspace with top toolbar, preview canvas, and Develop inspector](../../../assets/shots/workspace-desktop.png)

<!-- SCREENSHOT: capture.cjs editor-tablet + compose.cjs editor-tablet -->
![Tablet landscape editor with right tool rail and touch-sized sliders](../../../assets/shots/editor-tablet.png)

## Find tools fast

- **Command palette** (`Ctrl+K` in the desktop editor): jump to any slider, preview presets
  or LUTs on hover, run any editor action, or open [Import](import.md).
- **Search settings**: inline filter at the top of **Develop** (and in the touch view row). Combine
  with **Modified only** to show just the sliders you have changed.
- **Quick section**: right-click any slider (or long-press its label on touch) and choose **Pin to
  Quick** to keep favorite controls at the top of **Develop** across devices.
- **Customize sections**: reorder or hide **Develop** panels from the `⋯` menu in the panel header
  (**Customize Develop** on touch). Hidden panels still appear whenever they hold active edits.

<!-- SCREENSHOT: capture.cjs palette-desktop + compose.cjs palette-desktop -->
![Desktop command palette and floating Scope overlay over the editor canvas](../../../assets/shots/palette-desktop.png)

## Viewing and proofing tools

- **Viewer window**: choose **Open viewer window** from **More editor actions** or the command
  palette (desktop) to open a live preview window without toolbars on a second monitor. Press `F`
  inside it for fullscreen.
- **Scope overlay** (`S`): floats a compact histogram, waveform, RGB parade, or vectorscope over
  the photo. Drag it to any corner; click it to toggle modes.
- **Navigator**: appears automatically when zoomed in (`Z` or double-tap) to pan around the frame.
- **Grey background**, the clipping overlay (`J`) and, for a photo with HDR on, the
  [HDR range overlay](develop.md#camera-profile-and-tone) (`Shift+J`) live in **More editor actions**.
- **Soft proof**, also in **More editor actions**, previews the photo in the export **Color space**
  ([Export](export.md)), and changes with it. **Show gamut warning** marks colors that space cannot
  hold in magenta, and turns **Soft proof** on. A space your screen cannot fully show can still be
  proofed: the screen shows what it can, and a note under the checkboxes says so.
- **Fullscreen** (`F`) hides the toolbars and panels in the loupe, compare, survey, and editor views.

## Appearance, shortcuts, and installed app

- **Appearance**: choose **Dark** (default), **Light**, or **System**, plus 12 built-in theme
  families and custom accents under **Settings** > **Preferences** > **Appearance**. Canvas,
  scopes, and guides stay color-neutral in every theme.
- **Keyboard shortcuts**: press `?` anywhere to search or rebind keys. Custom bindings sync to your
  account; see [keyboard shortcuts](../reference/shortcuts.md).
- **Installable app**: over HTTPS, install immich-edit from **Settings** > **Preferences** >
  **Install app** (or Safari's **Add to Home Screen** / **Add to Dock**) for a standalone window.
