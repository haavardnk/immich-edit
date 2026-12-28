---
title: Import
description: Bring photos and videos from a camera card or folder into Immich.
---

Open **Import** to choose photos on a memory card, a disk or your device and send them to Immich,
with an album, tags and a preset already applied. The originals are never changed or deleted.

**Import** is in the top bar on desktop, on the **Library** tab on a phone or an upright tablet, and
at the foot of the sidebar on a tablet held sideways.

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

On a phone or tablet:

- Tap a photo to see it large. Swipe to move on, pinch or double-tap to zoom, and tap **Selected** to
  leave it out. On a tablet held sideways, tap the check below the photo instead.
- Hold a photo and drag to select or leave out a range. Pinch the grid to change the photo size.
- **⋯** holds the camera rating, days, folders, **Select all** and **Select none**. On a tablet held
  sideways, tap the name of the folder.
- **Choose files** opens the device's own picker. **Choose folder** needs iOS 18.4 or later on iPhone
  and iPad.
- An iPhone or iPad copies everything you choose to itself before the browser sees it, so it needs
  room for all of it. From a full memory card, choose some files at a time: choosing the whole card
  or its `DCIM` folder can fill the device or close the browser. The device does not report how far
  the copying has come, so **Import** shows only the time. Close the tab or the app after an import to
  remove the copies.

<!-- SCREENSHOT: import.cjs + compose.cjs import-desktop -->

![Import page with new photos, filters on the left and import options on the right](../../../assets/shots/import-desktop.png)

## Set what happens to them

These are in the panel on the right, or under **Options** on a phone or an upright tablet.

- **Albums** and **Tags** are added to every photo. Type a new name under **Albums** to create one.
- **Preset** applies a develop preset, with the amount you choose.
- **RAW + JPEG** pairs become one stack with the RAW file, stay separate, or import as **RAW only**
  or **JPEG only**. A photo that has just one of the two is always imported.
- **Filename** renames files as they arrive, for example `{date}_{seq}`. Leave it empty to keep the
  camera's names.
- **Creator** and **Copyright** are written into the files you export from these photos, unless the
  camera already set them. The photos themselves are not changed.

The menu at the top saves these choices as an **Import preset**. Your last choices are kept either
way, except the albums.

## While it copies

1. **Copying files** needs the tab open and the drive connected. You can use the rest of immich-edit
   meanwhile, and line up the next folder with **Import more files**.
2. **Adding to Immich** runs on the server, so you can close the tab once copying is done.

The screen stays on while files are copied. On a phone or tablet, copying stops while the screen is
locked or another app is in front, and goes on when you come back.

Wait for **Your files are copied.** before you disconnect the drive. **Keep your files for now.**
means some files could not be read; **Try again** copies only those.

If the connection drops, your sign-in expires or the drive is disconnected, copying waits and goes on
from the same place. An import you stopped, or one cut short by a closed tab, is listed under
**Unfinished**: select **Continue** and choose the same folder or files again, or **Discard**.

**Recent** on the **Import** page lists earlier imports. **Show photos** opens what one added, and
`✕` removes it from the list; the photos stay in Immich and still count as imported.
