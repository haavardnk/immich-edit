# Bundled DNG Camera Profiles (DCP)

The `.dcp` files in this directory are DNG Camera Profiles bundled with immich-edit for
camera-model auto-matching. They come from two sources, and no camera has a profile from both.

## RawTherapee profiles

Source: [RawTherapee](https://github.com/Beep6581/RawTherapee)
Path: `rtdata/dcpprofiles/`
RawTherapee revision: `911b0b8ee2b7c2eda57ad9aec4982d291a1e643e`

These profiles are distributed as part of the RawTherapee project under the
**GNU General Public License v3.0 or later** (GPL-3.0-or-later). immich-edit is licensed under
AGPL-3.0, which is compatible with GPLv3, so redistribution here is permitted with attribution.

Some individual profiles carry a `ProfileCopyright` tag of **CC0-1.0** or **public domain**; those
are additionally free of attribution requirements. Each profile keeps its own copyright in that
tag.

- [GPL-3.0](https://www.gnu.org/licenses/gpl-3.0.html)
- [CC0-1.0](https://creativecommons.org/publicdomain/zero/1.0/)

RawTherapee stores these profiles as standard DNG DCP TIFF containers with a custom version magic
(`RC` instead of `0x002A`); immich-edit reads both. Five upstream profiles are left out: Leaf
Aptus 75, LG Mobile LG-H815, MINOLTA DYNAX 7D, samsung SM-G930V and YI TECHNOLOGY M1.
`crates/backend/update-dcp.sh <RawTherapee commit>` refreshes them.

## Spectral profiles

Profiles whose `ProfileCopyright` reads "Generated from rawtoaces-data spectral sensitivities
(Apache-2.0)" cover bodies the RawTherapee set does not. Each one is built from the camera's
measured spectral sensitivities with DCamProf, for Standard Light A and D65, from the
ColorChecker 24 and Kuopio natural spectral sets.

Source: [rawtoaces-data](https://github.com/AcademySoftwareFoundation/rawtoaces-data)
Path: `data/camera/`
rawtoaces-data revision: `145e7713e8c892f76ef069fb6f92275f9d61de4a`

Generator: [DCamProf](https://github.com/Beep6581/dcamprof) 1.0.6
DCamProf revision: `bffb659d6a0af82f7b6b2e6d0006d1824ac4d398`
Image: `debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0`
Platform: `linux/amd64`
Debian snapshot: `20261201T000000Z`

The spectral data is distributed under the **Apache License 2.0**; its text is in
`LICENSE-Apache-2.0.txt`. The profiles are derived from that data and are distributed under the
same licence. DCamProf (GPL-3.0) only generates them; none of its code is bundled.

`crates/backend/spectral-profiles/generate.sh <rawtoaces-data commit>` regenerates them.
`cameras.tsv` lists the bodies it builds and `skipped.tsv` every other body with the reason. The
output is byte-reproducible only on `linux/amd64` in the pinned image. A profile whose
ColorChecker LUT fit averages over 2.5 dE or exceeds 6.0 dE, or whose Kuopio fit averages over
3.0 dE, fails generation.
