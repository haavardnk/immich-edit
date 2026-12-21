---
title: Browse and cull
description: Navigate your Immich library, organize albums and tags, filter, rate, and compare.
---

immich-edit browses your Immich library directly and writes ratings, favorites, tags, color labels,
and reject marks back to Immich after a one-time confirmation in each browser.

## Navigate and filter

Browse **Photos**, **Albums**, **People**, **Tags**, **Folders**, **Map**, **Favorites**,
**Edited**, **Archive**, and **Hidden**.

- **Search**: smart CLIP search (when enabled in Immich) plus filename, description, folder/path,
  and OCR text search.
- **Filters**: combine media (photos, videos, or both), rating, favorite, color label, reject
  state, albums, people, tags, date taken/added, camera/lens, place, file name (contains or
  excludes), excluded path or folder, file size, and visibility.
  Active filters stay in the URL for bookmarks and browser navigation.
- **Saved views**: select **Save view** to store a filter, sort order, and thumbnail size under a
  name in your account.
- **Thumbnail info**: open **Thumbnail info** in the toolbar (`I` cycles **Hover only**, **Icons**,
  and **Full**), or **View** on touch, to choose which **Icons** and up to four **Details** lines
  (file name, date, place, tags, exposure, and more) appear on tiles. Settings sync with your
  account; smaller thumbnails show fewer lines.
- **Timeline tools**: day headers select an entire day; the date scrubber jumps to any month. Hold
  `W` over any grid tile to peek at a larger preview.

<!-- SCREENSHOT: capture.cjs browse-desktop + compose.cjs browse-desktop -->
![Desktop library grid with sidebar, search bar, and toolbar controls](../../../assets/shots/browse-desktop.png)

## Albums and tags

- **Albums**: create, rename, describe, delete, or leave Immich albums from **Album actions** (`⋯`),
  right-click, or touch long-press. Set an album's cover from the loupe `⋯` menu (**Set as album
  cover**). Deleting or leaving an album never deletes photos. On Immich 4.0 and later, owners and
  editors can **Pin to top** or **Unpin** an album from the same menu; pinned albums lead the
  Albums page and the sidebar list, for everyone who sees the album.
- **Tags**: browse Immich's tag hierarchy as a colored tree in the sidebar and on **Tags**. Create
  tags or sub-tags, rename (Immich 3.3+), recolor, or delete tags from **Tag actions** (`⋯`).
  Internal `immich-edit/` tags used for color labels and rejects stay hidden.

## Rate, reject, and label

Click or tap a photo to open the loupe, then cull with keyboard or touch controls:

- `1`–`5` sets star rating (`0` clears); `P` toggles favorite; `X` marks rejected.
- `6`–`9` sets Red, Yellow, Green, or Blue color labels (Purple is in the label menu).
- Turn on **Auto-advance** in the loupe to move to the next photo after each rating.
- Press `Alt+1`–`8` in the loupe to apply recent tags quickly.
- Press `I` for **Photo info** (EXIF, description editing, mini map, and tags).

### Play videos

A video plays in the loupe as soon as it opens, looping, and falls back to muted when the browser
blocks sound. Press `Space` or `K` to play or pause, `M` to mute, `Shift+←` or `Shift+→` to seek
5 seconds, and `F` for fullscreen. Click the video to play or pause it; on touch, tap it to show
or hide the controls, and swipe beside them to step to the next item. Turning a phone to landscape
plays the video edge to edge, with the toolbar and culling bar over it until playback hides them.
Compare and Survey show a video as its poster; select the play button to open it in Single view.

<!-- SCREENSHOT: capture.cjs browse-phone + loupe-phone + compose.cjs browse-touch -->
![Phone grid and loupe views for touch browsing, rating, and culling](../../../assets/shots/browse-touch.png)

## Act on a selection

Select photos (box-drag between tiles on desktop, or press and hold on touch) to replace the top
bar with the **selection bar** and show the **culling bar**:

- **Selection bar**: **Organise** (**Albums…**, **Tags…**, **Remove from** the open album),
  **Edits** (**Apply preset…**, copy/paste edits, **Create virtual copies**), **Metadata**,
  **Compare** for two photos or **Survey** for three or more, **Export**, and **Trash**. With one
  photo selected, **View** opens it in the loupe and **Edit** in the editor; phones show only
  **View**. On portrait phones or narrow windows, the three menus wrap to a second row.
- **Culling bar**: favorite, stars, reject, and color labels for every selected photo using the
  same keys as the loupe. Floats over the grid on desktop and replaces the tab bar on touch.
- **Shared photos**: a photo owned by another Immich user shows their avatar on its tile and cannot
  be rated, labeled, or tagged. Select **Deselect shared** to keep only your own photos.
- **Videos**: a video tile shows a play badge with its length. Videos take ratings, favorites,
  rejects, color labels, tags, and albums, but **Edit**, **Edits**, and **Export** are unavailable
  for them. Select **Deselect videos** to keep only the photos.

<!-- SCREENSHOT: capture.cjs selection-desktop + compose.cjs selection-desktop -->
![Desktop grid selection showing the top selection bar and floating culling bar](../../../assets/shots/selection-desktop.png)

## Compare, survey, and virtual copies

- **Compare**: inspect two photos side by side with synchronized or independent zoom and pan.
- **Survey**: view 3 to 9 photos together (4 on portrait tablets) to pick the strongest frame.
  With only two photos, `N` opens Compare instead.
- **Face-aware zoom**: steps through Immich-detected faces, or the sharpest region when none exist.
- **Virtual copies**: create independent edit versions of the same RAW without duplicating the
  original in Immich. Copies share Immich metadata (rating, favorite, tags).
- **Trash**: move owned photos to the Immich trash (with **Undo**). Permanent deletion stays in
  Immich. For a photo from an external library, Immich needs write access to the library folder
  to delete the file; without it, the next library scan imports the photo again.

### HDR photos

On an HDR screen in Chrome, Edge, or Safari on iPhone and iPad, the loupe, **Compare**, **Survey**,
and the editor's viewer window show HDR photos, and photos with **Enable HDR** on, in HDR. Each
pane shows an **HDR** badge while its photo is HDR; the loupe shows Immich's preview in SDR until its
own render arrives. The **File** section of **Info** names the photo's HDR, such as
**Gain map · +2.6 stops**, or **On · +2.0 stops** for a photo whose HDR you turned on.

Thumbnails show HDR too: HDR files as soon as the server has read their headers in the background,
and edited photos with HDR on. **Settings** › **Preferences** › **HDR in the grid** picks **Limited**
(a gentler level, the default), **Full** or **Off** for this browser. Browsers that cannot limit HDR
show thumbnails in SDR under **Limited**. Choose **HDR** under **Thumbnail info** › **Icons** to mark
every photo that shows HDR.

<!-- SCREENSHOT: capture.cjs cull-desktop + compose.cjs cull-desktop -->
![Loupe Compare mode showing Select and Candidate panes, rating controls, linked zoom, and filmstrip](../../../assets/shots/cull-desktop.png)
