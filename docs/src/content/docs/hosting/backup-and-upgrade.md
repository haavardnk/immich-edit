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
| `models/` | Downloaded AI models (reinstallable) |

Everything under `cache/` is regenerable.

### Photos deleted in Immich

Trashing a photo in Immich keeps its edits, history and copies, so restoring it brings them back.
Once a day immich-edit checks each user's edited photos with that user's own sign-in, and only
while the user has a session that has not expired. A photo the user owns that is permanently
deleted in Immich loses its local edits, history, snapshots, copies and edited thumbnails 30 days
after the check first finds it gone. Photos in the trash or the Locked Folder are kept, photos
shared with the user by others are never removed, and neither are photos deleted before the check
had seen them.

:::caution
Never delete `rasters/` (destroys masks) and always keep `instance.key` paired with
`immich-edit.db`.
:::

## Back up and restore

Stop the container, archive `DATA_DIR`, and restart:

```shell
docker volume ls --filter name=immich-edit-data
docker compose stop immich-edit
docker run --rm -v immich_immich-edit-data:/data -v "$PWD":/backup alpine \
  tar czf /backup/immich-edit-data.tgz -C /data .
docker compose start immich-edit
```

For a live SQLite snapshot instead:

```shell
sqlite3 /data/immich-edit.db ".backup '/data/immich-edit-backup.db'"
```

To restore: stop the container, extract the archive into `/data` (ensure ownership/write access for
UID/GID `10001`), start, and check **Settings** > **Diagnostics**.

## Upgrade

Back up `DATA_DIR`, then pull and recreate:

```shell
docker compose pull && docker compose up -d
```

Database migrations run automatically on startup. Never delete `DATA_DIR` on a migration error —
read the log and restore your backup if rolling back.

## Notable version notes

- **v0.10.0**: adds imports and external libraries (not downgradeable to v0.9.3 without backup
  restore). RAW files that carry their own baseline exposure, such as DNGs from many phones and
  drones and Canon photos taken with Highlight Tone Priority, open at that brightness, so their
  edits look different.
- **v0.9.2**: adds an HDR file index (not downgradeable to v0.9.1 without backup restore). Fujifilm
  X-Trans RAWs switch to Markesteijn demosaic, so their edits look slightly different.
- **v0.9.0**: schema migrations 0037–0045 (not downgradeable to v0.8.x without backup restore).
  Let any pre-v0.8.0 paste jobs finish before upgrading. Existing presets stop applying **Camera
  Profile**, **White Balance**, **Lens Corrections**, **Geometry & crop**, and **Masks** unless
  re-enabled (preset JSON is now v2; v1 still imports). Bayer RAWs switch to RCD demosaic and Auto
  photos from the 17 spectral-profile bodies move off **Default Color**, regenerating edited
  thumbnails; superseded bundled DCPs become **Retired**. Permanently deleted Immich photos are
  swept 30 days after the daily check first sees them gone. `amd64` hosts now need SSE4.2
  (`x86-64-v2`).
- **v0.8.5**: adds a saved place radius (not downgradeable to v0.8.4 without backup restore).
- **v0.8.3**: adds a grid tile overlay preference (not downgradeable to v0.8.2 without backup
  restore).
- **v0.8.2**: adds saved and recent place tables (not downgradeable to v0.8.1 without backup
  restore).
- **v0.8.0**: schema adds account preferences, saved views, snapshots, and export outputs (not
  downgradeable to v0.7.2 without backup restore). **Geometry** renamed to **Crop** (`Shift+R`);
  browser preview setting moved to **Settings** > **Preferences** > **Preview renderer**.
- **v0.7.2**: adds per-user appearance table (not downgradeable to v0.7.1).
- **v0.7.0**: migrates RAW white balance to Kelvin; Immich API keys need `asset.delete` for trash
  and `asset.copy` for **Replace original**.
- **v0.4.0**: removed `CACHE_DIR`, `SEGMENT_*`, and old Immich env vars; see
  [Removed settings](configuration.md#removed-settings).
