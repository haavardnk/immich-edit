---
title: Backup and upgrade
description: Back up durable DATA_DIR files, restore safely, and follow version upgrade notes.
---

All durable state lives in `DATA_DIR` (`/data` in Docker). Originals stay in Immich and are backed
up separately with Immich.

## Durable files

| Path | Contents |
| --- | --- |
| `immich-edit.db` | Users, sessions, edits, history, copies, presets, jobs, settings |
| `instance.key` | Encryption key for stored Immich credentials |
| `dcp/`, `luts/`, `watermarks/` | Imported camera profiles, `.cube` LUTs, export watermarks |
| `rasters/` | Brush and generated mask pixels referenced by saved edits |
| `imports/` | Imported files that have not reached Immich yet; may be the only copy once the card is formatted. Those for an external library wait in `.immich-edit` inside it |
| `models/` | Downloaded AI models (reinstallable) |

Everything under `cache/` is regenerable.

### Photos deleted in Immich

Trashing a photo in Immich keeps its edits, so restoring the photo brings them back.

When a photo you own is permanently deleted in Immich, immich-edit removes its edits, history,
snapshots, copies and edited thumbnails 30 days after a daily check first finds it gone. The check
runs only while you have a signed-in session. Photos in the trash or the Locked Folder and photos
shared with you are never cleaned up.

:::caution
Never delete `rasters/` (destroys masks) and always keep `instance.key` paired with
`immich-edit.db`.
:::

## Back up and restore

Run these next to your `compose.yaml`. The backup lands in the same folder.

```shell
docker compose stop immich-edit
docker compose run --rm --no-deps --user 0 -v "$PWD":/backup --entrypoint tar immich-edit \
  czf /backup/immich-edit-data.tgz -C /data .
docker compose start immich-edit
```

To restore, replace everything in `/data` with the backup:

:::caution
This deletes the current contents of `/data` first.
:::

```shell
docker compose stop immich-edit
docker compose run --rm --no-deps --user 0 -v "$PWD":/backup --entrypoint sh immich-edit \
  -c 'tar tzf /backup/immich-edit-data.tgz >/dev/null && find /data -mindepth 1 -delete &&
  tar xzf /backup/immich-edit-data.tgz -C /data'
docker compose up -d immich-edit
```

## Upgrade

Back up `DATA_DIR`. If you pinned a version, change the image tag in `compose.yaml`. Then pull and
recreate:

```shell
docker compose pull && docker compose up -d
```

Database migrations run automatically on startup. Never delete `DATA_DIR` on a migration
error; read the log. To roll back, set the old image tag in `compose.yaml`, then
[restore your backup](#back-up-and-restore).

## Notable version notes

- **v0.10.0**: adds imports and external libraries (not downgradeable to v0.9.3 without backup
  restore). RAW files that carry their own baseline exposure, such as DNGs from many phones and
  drones and Canon photos taken with Highlight Tone Priority, open at that brightness, so their
  edits look different.
- **v0.9.2**: adds an HDR file index (not downgradeable to v0.9.1 without backup restore). Fujifilm
  X-Trans RAWs switch to Markesteijn demosaic, so their edits look slightly different.
- **v0.9.0**: not downgradeable to v0.8.x without backup restore.
  - `amd64` hosts need SSE4.2 (`x86-64-v2`).
  - Let paste jobs started before v0.8.0 finish before upgrading.
  - Existing presets stop applying **Camera Profile**, **White Balance**, **Lens Corrections**,
    **Geometry & crop**, and **Masks** unless you turn them on again.
  - Bayer RAWs switch to RCD demosaic, and 17 more cameras get a matching profile under **Auto
    match**, so some photos look different.
  - Edits of photos permanently deleted in Immich are [removed after 30
    days](#photos-deleted-in-immich).
- **v0.8.5**: adds a saved place radius (not downgradeable to v0.8.4 without backup restore).
- **v0.8.3**: adds a grid tile overlay preference (not downgradeable to v0.8.2 without backup
  restore).
- **v0.8.2**: adds saved and recent place tables (not downgradeable to v0.8.1 without backup
  restore).
- **v0.8.0**: schema adds account preferences, saved views, snapshots, and export outputs (not
  downgradeable to v0.7.2 without backup restore). **Geometry** renamed to **Crop** (`Shift+R`);
  browser preview setting moved to **Settings** > **Preferences** > **Preview renderer**.
- **v0.7.2**: adds per-user appearance table (not downgradeable to v0.7.1).
- **v0.7.0**: migrates RAW white balance to Kelvin; Immich API keys need more
  [permissions](administration.md#api-key-permissions).
- **v0.4.0**: removed `CACHE_DIR`, `SEGMENT_*`, and old Immich env vars; see
  [Removed settings](configuration.md#removed-settings).
