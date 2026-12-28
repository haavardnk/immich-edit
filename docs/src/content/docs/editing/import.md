---
title: Import
description: Bring photos and videos from a camera card or folder into Immich or an external library.
---

On desktop, open **Import** at the bottom of the sidebar to bring in photos and videos from a memory
card, a disk or your computer. They go to Immich, or straight into a folder on your server, with
albums, tags and a develop preset already applied. The originals are never changed or deleted.

1. Choose a card, a folder or files. What Immich already has is left out.
2. Look through the photos and select the ones to keep.
3. Choose where they go and what to add to them, then select **Import**.
4. Wait for **Your files are copied.** The server does the rest.

<!-- SCREENSHOT: import-shots.sh + compose.cjs import-desktop -->

![Import page with new photos, filters on the left, destination and options on the right](../../../assets/shots/import-desktop.png)

## Choose photos

Select **Choose folder** or **Choose files**, or drop files and folders on **Import** or on the
photo grid. For a memory card, choose the card itself or its `DCIM` folder.

- **New** shows what is not in Immich yet, and those photos start out selected. **In Immich** and
  **All** show the rest.
- Narrow the list with **Rated in camera** or **Folders**, and jump to a day under **Days**.
- Click the circle on a photo to select it or leave it out, `Shift`-click for a range, or use the
  circle beside a day. Hold `Shift` over a photo to see what the range would change. **Select all**
  and **Select none** at the top change every photo at once.
- A photo that is in the Immich trash is left out. **Select to restore** brings it back.
- **… will not be imported** lists files Immich does not accept, such as sound notes. Copy those
  yourself before you erase the originals.
- Drag the inner edge of either side panel to resize it.

### Look closer

**Preview**, or a double-click, opens one photo large, so you can check focus before you copy
anything. Click the photo or press `Z` to zoom, and drag to move around. `←` and `→` step through the
photos and `Space` selects. See [all shortcuts](../reference/shortcuts.md#import).

<!-- SCREENSHOT: import-shots.sh + compose.cjs import-preview-desktop -->

![Preview of one photo with a filmstrip of the other photos below it](../../../assets/shots/import-preview-desktop.png)

## Choose where they go

**Destination** is your **Immich** library, or an **External library**: a folder on your server that
Immich reads. The files are then written straight into that folder.

- **Library** lists your external libraries that are ready. If none is, the page says what is
  missing; an admin sets them up under
  [External libraries](../hosting/external-libraries.md).
- **Folder** is where the import starts. **New folder** adds one below the selected folder.
- **Organize** puts photos **By date** in the folders you choose under **Date folders**, keeps the
  **Same folders** as the source, or uses **One folder** for all.

<!-- SCREENSHOT: import-shots.sh + compose.cjs import-library-desktop -->

![External library as the destination, with the folders the photos will land in](../../../assets/shots/import-library-desktop.png)

The list under these choices shows where the selected photos will land and which folders are
**New**. Nothing is created until you import, and no file is ever replaced:

- If another photo has the name, the new one gets a number, such as `IMG_0001-1.CR3`.
- A photo that is already there is not written again, and its `.xmp` sidecar is kept.

## Set what happens to them

- **Albums** and **Tags** are added to every photo. Type a new name under **Albums** to create one.
- **Preset** applies a develop preset, with the amount you choose.
- **RAW + JPEG** pairs become one stack with the RAW file, stay separate, or import as **RAW only**
  or **JPEG only**. A photo that has just one of the two is always imported.
- **Filename** renames files as they arrive, for example `{date}_{seq}`. Leave it empty to keep the
  camera's names.
- **Creator** and **Copyright** are written into the files you export from these photos, unless the
  camera already set them. The photos themselves are not changed. In an external library they also go
  into an `.xmp` file next to each photo, unless it comes with its own.

The menu at the top saves these choices as an **Import preset**. Each import starts without any, so
choose the preset again to reuse them.

## While it copies

<!-- SCREENSHOT: import-shots.sh + compose.cjs import-copying-desktop -->

![Import in progress, with copied photos marked and both steps on the right](../../../assets/shots/import-copying-desktop.png)

1. **Copying files** needs the tab open and the drive connected. You can use the rest of immich-edit
   meanwhile, and line up the next folder with **Import more files**.
2. **Adding to Immich**, or **Writing to** your library, runs on the server, so you can close the tab
   once copying is done.

### Photos in an external library

They appear once Immich has scanned it. An admin's import starts that scan;
for everyone else, Immich finds them at its next scheduled scan. Albums, tags, preset and RAW + JPEG
stacks are added then, for up to 30 days. If it takes longer than 20 minutes, open immich-edit again
to finish them.

### Before you disconnect the drive

Wait for **Your files are copied.** before you disconnect the drive. **Keep your files for now.**
means some files could not be read; **Try again** copies only those.

If the connection drops, your sign-in expires or the drive is disconnected, copying waits and goes on
from the same place. An import you stopped, or one cut short by a closed tab, is listed under
**Unfinished**: select **Continue** and choose the same folder, or **Discard**. After 14 days without
progress, partly copied files are removed and have to be copied again.

### Earlier imports

**Recent** on the **Import** page lists earlier imports. **Show photos** opens what one added, and
`✕` removes it from the list; the photos stay in Immich and still count as imported.
