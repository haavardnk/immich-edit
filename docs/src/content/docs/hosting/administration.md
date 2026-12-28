---
title: Administration
description: Manage users, AI models, map tiles, shared LUTs/DCPs, instance rebind, and diagnostics.
---

Open **Settings** from the avatar menu. Press `/` inside Settings to search any control by name.

- **Preferences**: per-account **Appearance** plus per-browser **Layout**, **Preview renderer**,
  **HDR in the grid**, **Save exports automatically**, and **Install app**.
- **Account**: active profile, **Signed-in devices** (revoke individual or all other sessions), and
  **Export presets**.
- **Administration** (Immich admins only): **Server**, **Map**, **External libraries**, **Users**, and
  **Models**.
- **Diagnostics**: live server, GPU, browser renderer, codec, latency, cache, and redacted config
  status, with **Copy support bundle** for bug reports.

<!-- SCREENSHOT: capture.cjs admin-desktop + compose.cjs admin-desktop -->

![Settings Administration page showing Immich instance, Map settings, External libraries, Users, and AI models](../../../assets/shots/admin-desktop.png)

## Users and security

Users sign in with Immich (OAuth, password, or API key). Local edits, history, presets, jobs, and
exports are isolated per user; ratings, favorites, tags, and rejects sync through Immich.

- Under **Administration** > **Users**, disable access (revokes sessions, keeps data) or purge a
  user's local data (requires confirming their email).
- Session cookies are `HttpOnly` and `SameSite=Strict`; stored Immich credentials are encrypted
  with `DATA_DIR/instance.key`.

### API key permissions

An Immich API key with all permissions always works. A restricted key needs these:

| For | Permissions |
| --- | --- |
| Browsing and editing | `user.read`, `asset.read`, `asset.view`, `asset.download`, `asset.statistics`, `album.read`, `person.read`, `face.read`, `tag.read`, `stack.read`, `folder.read`, `map.read`, `map.search` |
| Ratings, favorites, descriptions, capture times, locations | `asset.update` |
| Tags, color labels, rejects | `tag.create`, `tag.update`, `tag.delete`, `tag.asset` |
| Albums | `album.create`, `album.update`, `album.delete`, `albumAsset.create`, `albumAsset.delete`, `albumUser.delete` |
| Upload to Immich | `asset.upload`, `asset.update`, `asset.copy`, `stack.create`, `stack.update`; `albumAsset.create` and `tag.asset` to add albums and tags |
| Trash, restore, **Replace original**, replacing an earlier export | `asset.delete` |
| Removing edits of [deleted photos](backup-and-upgrade.md#photos-deleted-in-immich) | `asset.upload` |

## Editing defaults and shared assets

- **Automatic lens corrections** (**Administration** > **Server**): instance-wide default (on by
  default) for RAW files without an explicit per-photo choice.
- **Shared imports** (admin-only, managed where used): `.cube` LUTs in **Develop** > **LUT**,
  `.dcp` profiles in **Develop** > **Camera Profile**, and PNG watermarks in **Export** >
  **Watermark**.

## Map

Under **Administration** > **Map** (no API keys required):

- **Map style**: follow Immich's map style by default, or supply custom MapLibre light/dark style
  URLs. Browsers load tiles directly from the configured tile server.
- **Place search**: Photon server URL (default `https://photon.komoot.io`), proxied by immich-edit
  so clients' IPs stay private. Clear the field to disable search.

## External libraries

**Administration** > **External libraries** shows which external libraries immich-edit can import
into, and what to change for the rest. See [External libraries](external-libraries.md).

## AI models

Install optional models for AI masks, **AI Denoise**, and **Lens Blur** (depth) under
**Administration** > **Models**. Downloads verify a pinned SHA-256 digest and store under
`DATA_DIR/models`. **AI Denoise** needs ~1 GB RAM per 24 MP photo while running. Control runtime
with `ML_RUNTIME` (`auto`, `gpu`, `cpu`, `off`).

**SAM 3** (under **Face and body**, badged **optional**, 1.0 GB in three files) adds face and body
parts under **People** in the mask tools. It is under Meta's SAM License, not an open-source
license: **Download** shows the terms first, with **Read the licence**, and starts only after
**Accept and download**. **Download N recommended** skips it. It runs on the GPU only, so a server
with `ML_RUNTIME=cpu` shows **Needs a GPU** in place of **Download**.

## Rebind Immich instance

**Administration** > **Server** > **Immich instance** > **Change server…** rebinds immich-edit to a
new Immich URL (works even while the old Immich server is unreachable).

:::caution
Rebinding deletes all local users, edits, and jobs. Back up `DATA_DIR`
first. Rebinding requires an email/password or API key (not OAuth).
:::
