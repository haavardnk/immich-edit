---
title: Import
description: Bring photos and videos from a camera card or folder into Immich.
---

On desktop, open **Import** at the bottom of the sidebar to choose photos on a memory card, a disk
or your computer and send them to Immich, with an album, tags and a preset already applied. The
originals are never changed or deleted.

## Choose photos

Select **Choose folder** or **Choose files**, or drop files and folders on **Import** or on the
photo grid. For a memory card, choose the card itself or its `DCIM` folder.

- **New** shows what is not in Immich yet, and those photos start out selected. **In Immich** and
  **All** show the rest.
- Narrow the list with **Rated in camera** or **Folders**, and jump to a day under **Days**.
- Click the circle on a photo to select it or leave it out, `Shift`-click for a range, or use the
  circle beside a day. Hold `Shift` over a photo to see what the range would change. **Select all**
  and **Select none** at the top change every photo at once.
- **Preview**, or a double-click, opens one photo large. Click it or press `Z` to zoom, and drag
  to move around. `←` and `→` step through the photos and `Space` selects.
- A photo that is in the Immich trash is left out. **Select to restore** brings it back.
- **… will not be imported** lists files Immich does not accept, such as sound notes. Copy those
  yourself before you erase the originals.
- Drag the inner edge of either side panel to resize it.

<!-- SCREENSHOT: import.cjs + compose.cjs import-desktop -->
![Import page with new photos, filters on the left and import options on the right](../../../assets/shots/import-desktop.png)

## Set what happens to them

- **Albums** and **Tags** are added to every photo. Type a new name under **Albums** to create one.
- **Preset** applies a develop preset, with the amount you choose.
- **RAW + JPEG** pairs become one stack with the RAW file, stay separate, or import as **RAW only**
  or **JPEG only**. A photo that has just one of the two is always imported.
- **Filename** renames files as they arrive, for example `{date}_{seq}`. Leave it empty to keep the
  camera's names.
- **Creator** and **Copyright** are written into the files you export from these photos, unless the
  camera already set them. The photos themselves are not changed.

The menu at the top saves these choices as an **Import preset**. Each import starts without any, so
choose the preset again to reuse them.

## While it copies

1. **Copying files** needs the tab open and the drive connected. You can use the rest of immich-edit
   meanwhile, and line up the next folder with **Import more files**.
2. **Adding to Immich** runs on the server, so you can close the tab once copying is done.

Wait for **Your files are copied.** before you disconnect the drive. **Keep your files for now.**
means some files could not be read; **Try again** copies only those.

If the connection drops, your sign-in expires or the drive is disconnected, copying waits and goes on
from the same place. An import you stopped, or one cut short by a closed tab, is listed under
**Unfinished**: select **Continue** and choose the same folder, or **Discard**. After 14 days without
progress, partly copied files are removed and have to be copied again.

**Recent** on the **Import** page lists earlier imports. **Show photos** opens what one added, and
`✕` removes it from the list; the photos stay in Immich and still count as imported.
