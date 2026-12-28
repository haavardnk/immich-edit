---
title: Map and geotagging
description: Explore geotagged photos, save places, and geotag shoots from GPX, KML, or TCX tracks.
---

Open **Map** from the sidebar (under **Library** > **Collections** on phones) to browse geotagged
photos and videos, manage saved places, and assign missing locations.

## Browse the map

- Clusters expand into individual photo markers as you zoom in.
- Filter by **Favorites** and date range in the header; use the map view bar to toggle **Saved
  places**, **Fit all photos**, or **Fullscreen** (`F`, `Esc` or **Exit fullscreen** to return).
  With a track loaded in fullscreen, a compact card keeps the match summary and **Place** at hand.
- **Search places** (`/`) in the map view bar finds a place, address, saved place, coordinates, or
  map link directly on the map. Picking a result flies there and opens its spot menu with **Save
  place here** (a saved place opens its card); select the pin anytime to reopen it.
- On desktop and landscape tablets, the side panel lists photos in view, unplaced photos, and saved
  places; on phones and portrait tablets, tap the floating pill at the bottom to open them.
- Open any photo in the loupe or editor and return directly to your map position.

<!-- SCREENSHOT: capture.cjs map-desktop + compose.cjs map-desktop -->
![Desktop map view with date filter, photo clusters, and photos-in-view panel](../../../assets/shots/map-desktop.png)

<!-- SCREENSHOT: capture.cjs map-phone + compose.cjs map-phone -->
![Phone map view with clusters and floating photos-in-view pill](../../../assets/shots/map-phone.png)

## Set, move, or remove locations

Locations can be set, updated, or removed on photos and videos you own:

- **Single photo**: open **Info** (`I`) to see the mini map, then choose **Set location** or
  **Edit location**. Search by place name or address (results include street addresses) or drag the
  pin, then select **Save**.
- **Coordinates and map links**: paste coordinates (`60.3913, 5.3221` or `60°23'29"N 5°19'20"E`)
  or a Google Maps, Apple Maps, OpenStreetMap, or `geo:` link into search and choose **Go to**
  (parsed locally in your browser, even with place search disabled).
- **Multiple photos**: select photos in the grid and open **Metadata** > **Location…** in the
  selection bar, then **Choose on map…**.
- **Drag onto the map**: drag tiles from **In view** or **No location** onto the map, or drag an
  existing marker to refine it (press and hold first on touch).
- **Copy and paste**: copy a photo's location from **Info**, the **Location** menu, or
  `Alt+Shift+C`, then paste it onto any selection with **Paste location** or `Alt+Shift+V` (also
  copies coordinates to the system clipboard).
- **Remove**: select **Remove location** (trash) in **Info** or in the location picker
  header (single or bulk; **Undo** in the toast restores it). The marker leaves the map
  immediately, and exports omit the original file's GPS; **No location** updates once Immich
  re-reads the sidecar (requires write access for external libraries).

A photo whose camera recorded no time zone keeps the capture time it shows and takes the time zone
of its new place.

## Saved and recent places

- **Save a place**: right-click the map (press and hold on touch) and choose **Save place here**, or
  select the star beside a place name in the location picker.
- **Use a place**: pick it in **Metadata** > **Location…**, open **Saved** beside the search field,
  or drop photos near its star on the map.
- **Radius**: a place covers a circle of 100 m, adjustable from 10 m to 10 km. Select its star and
  drag **Radius** (on touch, tap **Radius** first). Photos inside show the place name and distance,
  such as **Cabin · 40 m**, only in immich-edit. Where circles overlap, the smallest wins.
- **Manage**: rename, move, or remove places in the **Places** tab on **Map**. Places sync across
  your devices.

<!-- SCREENSHOT: capture.cjs location-desktop + compose.cjs location-desktop -->
![Set location dialog with Photon place search and draggable map pin](../../../assets/shots/location-desktop.png)

## Geotag photos from a track

Match photos and videos to a GPX, KML, or TCX track by capture time. The track is read in your
browser; only the resulting coordinates are sent to Immich.

1. Select photos and choose **Metadata** > **Location…** > **Geotag from track**, or select
   **Geotag from track** in the map header to match every photo taken during the track.
2. Drop or choose one or more track files.
3. Under **Camera time**, set each camera's **Time zone** if it was not left in **As shot**, and
   **Shift by** (`-1:02:14`) if its clock was off. Some action cameras label local time as UTC; set
   those to the zone you filmed in.
4. If the logger's clock was wrong, expand **Track** and set its **Time zone** or **Shift by**.
   **Match within** sets the longest gap to match across. This does not change capture times.
5. Check the result against the green pins, which are photos that already have a location. Hover a
   pin (tap on touch) to preview its photo.
6. Select **Place**. **Move … photos that already have a location** overwrites existing locations,
   and **Save corrected capture time in Immich** also saves each camera's time zone and shift.
   **Undo** restores both.

<!-- SCREENSHOT: capture.cjs track-desktop + compose.cjs track-desktop -->
![Geotag from track around Lake Magadi with hovered lion preview, reference pins, and matched photo list](../../../assets/shots/track-desktop.png)

## Tiles and privacy

Map tiles follow Immich's map style by default (or a custom MapLibre style set by an administrator),
loaded directly by your browser. Place searches use Photon proxied through immich-edit so the
geocoder never sees your browser IP, and reverse-geocoded place names come from Immich locally. See
[Administration](../hosting/administration.md#map).
