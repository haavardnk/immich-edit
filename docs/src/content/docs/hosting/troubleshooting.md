---
title: Troubleshooting
description: Quick fixes for startup, sign-in, GPU, browser preview, format, and memory issues.
---

Start with **Settings** > **Diagnostics** (**Copy support bundle** for bug reports) and server logs
(`RUST_LOG=info,http=debug` for full request logs).

## Startup and sign-in

| Symptom | Cause and fix |
| --- | --- |
| Container exits at once with code `132` (`Illegal instruction`) and no log output | The CPU has no SSE4.2, as on Intel Core 2 and older; see [Requirements](../start/install.md#requirements). |
| `data dir not writable` / SQLite open error | Container runs as UID/GID `10001`. Fix host bind-mount ownership or use a named Docker volume. With `user` set, see [Permissions](external-libraries.md#permissions). |
| Removed setting error on start | Replace legacy v0.3 env vars; see [Removed settings](configuration.md#removed-settings). |
| `invalid value for ALLOWED_ORIGINS` | Use scheme + host (+ optional port) only, no trailing slash or path. |
| `Immich redirected the request` / `status 302` | Immich is behind an auth proxy (e.g. Cloudflare Access) or HTTP→HTTPS redirect. Use the internal URL or configure [Cloudflare Access](configuration.md#cloudflare-access). |
| `rate_limited` on login | Too many failed sign-ins; wait 15 minutes, or up to an hour after repeated failures. If it hits all users at once, add your reverse proxy to `TRUSTED_PROXIES`; without it everyone counts as one address. |
| OAuth redirect URI mismatch | Register exact `<origin>/login` and `<origin>/setup` at your identity provider; see [OAuth](oauth.md). |
| OAuth button missing | Enable OAuth in Immich first; immich-edit polls within a minute. |
| `The sign-in link expired` | Start again and finish signing in within 10 minutes, in the same browser. |
| App does not install (PWA) | Requires trusted HTTPS (not plain HTTP or clicked-through self-signed certs); see [HTTPS for the installed app](deployment.md#https-for-the-installed-app). |

## GPU and browser previews

| Symptom | Cause and fix |
| --- | --- |
| **GPU type** shows `software rasterizer` | No hardware GPU passed into Docker. Add `/dev/dri` + numeric `group_add` (AMD/Intel) or `NVIDIA_DRIVER_CAPABILITIES=graphics,utility` (NVIDIA); see [GPU passthrough](gpu.md). |
| `WebGPU needs HTTPS or localhost` | Plain HTTP LAN origin blocks browser WebGPU. Use HTTPS, Tailscale Serve, SSH tunnel, or the Chrome/Edge insecure-origin flag; see [Rendering](rendering.md#browser-previews-on-a-local-network). |
| Browser previews disabled on phone/tablet | Mobile browser lacks WebGPU or exceeded GPU texture limits; server previews take over automatically. |
| GPU device lost | Driver reset; immich-edit falls back to CPU for active renders and rebuilds the GPU device automatically. |

## Files, exports, and memory

| Symptom | Cause and fix |
| --- | --- |
| `unsupported_format` | The camera's sensor type or the file type is unsupported; check [Supported formats](../reference/formats.md). |
| HEIC / AVIF missing | Native builds need `libheif` plugins; official Docker image includes all four codecs. |
| Export `408 Request Timeout` | Large RAW or slow link; raise `ORIGINAL_TIMEOUT_SECS` / `EXPORT_TIMEOUT_SECS` and proxy `proxy_read_timeout`. |
| `… is over the upload limit of a proxy in front of Immich` | The proxy between immich-edit and Immich refused the file. Set the Immich URL to its internal address, or raise the proxy's body size limit. |
| `This photo is too large for the server's memory` | Exceeds host RAM budget on CPU fallback; raise container memory limit or lower `RAW_FRAME_CACHE_MB`. |
| Import says **Waiting for Immich to catch up.** | The server is out of import space or Immich is not taking files. Check that Immich is running, free disk space, or raise `IMPORT_STAGING_GB`. |
| Import says **Waiting for Immich to find …** | The files are in the external library, but Immich has not scanned it yet. Start a scan in Immich under **Administration** > **External Libraries**, or wait for the scheduled one. |
| Chrome on Linux refuses a memory card under `/run/media` | Chrome blocks folders under `/run`. Drop the card's `DCIM` folder on **Import**, or mount the card elsewhere. |
| AI mask missing or model download fails | Install models under **Administration** > **Models**; check `ML_RUNTIME` is not `off`. |
| `This video can't play in this browser` | Immich served a codec the browser cannot decode. A fresh upload plays once Immich finishes transcoding it; otherwise set Immich **Video transcoding** to always transcode, then select **Retry**. See [Video playback](../reference/formats.md#video-playback). |
| `The video player didn't load` | The browser could not download the player code, usually after a dropped connection or a server update mid-session; select **Retry**, or reload the page. |
| `409 Conflict` on save | Another tab edited the same photo; reload to pick up the latest state. |
| Mask pixels disappeared | `DATA_DIR/rasters/` was cleared or excluded from restore. Restore `rasters/` with the database. |
