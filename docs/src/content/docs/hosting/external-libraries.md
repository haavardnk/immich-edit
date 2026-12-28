---
title: External libraries
description: Let immich-edit write imported photos into the folders of your Immich external libraries.
---

An external library is a folder on your server that Immich reads but does not manage. Give
immich-edit the same folder, and [Import](../editing/import.md) can copy photos straight into it.

## Add the folder

1. Create the library in Immich first, under **Administration** > **External Libraries**.
2. Find the library's line under `volumes` in Immich's compose file and add it to immich-edit,
   without `:ro`. Both containers must see the folder at the same path. A line for a folder above
   your libraries covers them all:

   ```yaml
   services:
     immich-edit:
       volumes:
         - /srv/photos:/mnt/photos
   ```

3. Restart immich-edit and open **Settings** > **Administration** > **External libraries**.

If the paths can't be the same, set [`LIBRARY_PATH_MAP`](configuration.md#settings).

## Check that it is ready

**External libraries** lists the libraries of all Immich users. Every folder that isn't ready says
what to change; press **Check again** afterwards.

<!-- SCREENSHOT: import-shots.sh + compose.cjs libraries-desktop -->

![One library is ready, one has no permission and one is not mounted, with the steps to fix each](../../../assets/shots/libraries-desktop.png)

| Status | Meaning |
| --- | --- |
| **Ready** | The folder holds the library's photos and immich-edit can write to it |
| **Not mounted** | The folder is missing in the immich-edit container |
| **Read-only** | The folder is mounted with `:ro` |
| **No permission** | The folder belongs to another user or group. The Docker image runs as `10001:10001`; see [Permissions](#permissions) |
| **Another folder** | None of the photos that Immich knows are in the folder |
| **Empty** | Immich has no photos from the folder yet. Confirm once that it is the right one |
| **Waiting for owner** | Immich shows a library's photos only to its owner, who has to open **Import** once |
| **Not allowed** | The folder holds immich-edit's own `DATA_DIR`. Mount the library somewhere else |

The check writes a small hidden test file, renames it, and removes it.

## Permissions

immich-edit runs as `10001:10001` and does not read `PUID` or `PGID`. For a library folder that
belongs to `99:100`, give it access in one of two ways.

**Join the folder's group** (recommended). immich-edit's own data stays as it is.

1. Add the group to immich-edit in its compose file:

   ```yaml
   services:
     immich-edit:
       group_add: ["100"]
   ```

2. Let the group write to the folder, on the server: `sudo chmod -R g+rwX /your/folder`
3. Restart immich-edit and press **Check again**.

**Run as the folder's owner**, so new files belong to `99:100` too. `DATA_DIR` must change owner
first; otherwise the container stops with `data dir not writable`.

1. Stop the container and [back up `DATA_DIR`](backup-and-upgrade.md).
2. Hand over `/data`, whether it is a folder or a named volume:

   ```shell
   docker compose run --rm --no-deps --user 0 --entrypoint chown immich-edit -R 99:100 /data
   ```

3. Set `user: "99:100"` instead of `group_add`, then start the container.

If you later restore a backup made before this change, repeat step 2 and restart.

On Unraid, turn on **Advanced View** in the container's settings and put `--group-add=100` or
`--user=99:100` in **Extra Parameters**.

## What an import writes

Owners can choose a ready library as the **Destination** in
[Import](../editing/import.md#choose-where-they-go).

- Files wait in a hidden `.immich-edit` folder at the top of the library while they are copied, and
  the folder is removed when they are in place.
- They need room on that disk, where immich-edit always leaves 2 GB free, and do not count towards
  `IMPORT_STAGING_GB`.
- New files and folders get the group of the folder they are in, and that group can write to them.
- No file is ever replaced.
