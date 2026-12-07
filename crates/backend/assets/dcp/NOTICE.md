# Bundled DNG Camera Profiles (DCP)

The `.dcp` files in this directory are third-party DNG Camera Profiles bundled
with immich-edit for camera-model auto-matching.

## Source

Source: [RawTherapee](https://github.com/Beep6581/RawTherapee)
Path: `rtdata/dcpprofiles/`
Revision: `911b0b8ee2b7c2eda57ad9aec4982d291a1e643e`

## License

These profiles are distributed as part of the RawTherapee project under the
**GNU General Public License v3.0 or later** (GPL-3.0-or-later). immich-edit is
licensed under AGPL-3.0, which is compatible with GPLv3, so redistribution here
is permitted with attribution.

Some individual profiles carry a `ProfileCopyright` tag of **CC0-1.0** or
**public domain**; those are additionally free of attribution requirements. Each
profile keeps its own copyright in that tag.

- [GPL-3.0](https://www.gnu.org/licenses/gpl-3.0.html)
- [CC0-1.0](https://creativecommons.org/publicdomain/zero/1.0/)

## Notes

- RawTherapee stores these profiles as standard DNG DCP TIFF containers with a
  custom version magic (`RC` instead of `0x002A`); immich-edit reads both.
- Five upstream profiles are left out: Leaf Aptus 75, LG Mobile LG-H815,
  MINOLTA DYNAX 7D, samsung SM-G930V and YI TECHNOLOGY M1.
- `update-dcp.sh` in the backend crate refreshes this directory from a
  RawTherapee commit.
