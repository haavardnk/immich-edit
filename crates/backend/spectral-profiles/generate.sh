#!/bin/sh
set -eu

revision="${1:?usage: generate.sh <rawtoaces-data commit>}"
if ! printf '%s' "$revision" | grep -Eq '^[0-9a-f]{40}$'; then
  echo "generate.sh: expected a 40-character rawtoaces-data commit sha, got '$revision'" >&2
  exit 1
fi
dcamprof_revision=bffb659d6a0af82f7b6b2e6d0006d1824ac4d398
image='debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0'
snapshot=20261201T000000Z
copyright='Generated from rawtoaces-data spectral sensitivities (Apache-2.0)'
generator="$(cd "$(dirname "$0")" && pwd)"
assets="$(cd "$generator/../assets/dcp" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

checkout() {
  git -C "$work" init -q "$1"
  git -C "$work/$1" remote add origin "$2"
  git -C "$work/$1" fetch -q --depth 1 --filter=blob:none origin "$3"
  repository="$1"
  shift 3
  git -C "$work/$repository" checkout -q FETCH_HEAD -- "$@"
}
checkout rawtoaces https://github.com/AcademySoftwareFoundation/rawtoaces-data.git "$revision" data/camera LICENSE
checkout dcamprof https://github.com/Beep6581/dcamprof.git "$dcamprof_revision" src

listed="$(cut -f1 "$generator/cameras.tsv" "$generator/skipped.tsv")"
duplicates="$(printf '%s\n' "$listed" | sort | uniq -d)"
if [ -n "$duplicates" ]; then
  echo "generate.sh: listed more than once: $duplicates" >&2
  exit 1
fi
for ssf in "$work"/rawtoaces/data/camera/*; do
  stem="$(basename "$ssf" _380_780_5.json)"
  if ! printf '%s\n' "$listed" | grep -Fxq "$stem"; then
    echo "generate.sh: $(basename "$ssf") is in neither cameras.tsv nor skipped.tsv" >&2
    exit 1
  fi
done
for stem in $listed; do
  if [ ! -f "$work/rawtoaces/data/camera/${stem}_380_780_5.json" ]; then
    echo "generate.sh: $stem is no longer in rawtoaces-data" >&2
    exit 1
  fi
done

mkdir "$work/out"
docker run --rm --platform linux/amd64 \
  -e SNAPSHOT="$snapshot" \
  -e OMP_NUM_THREADS=1 \
  -e COPYRIGHT="$copyright" \
  -v "$work/dcamprof:/dcamprof:ro" \
  -v "$work/rawtoaces/data/camera:/ssf:ro" \
  -v "$generator:/generator:ro" \
  -v "$work/out:/out" \
  "$image" sh /generator/build.sh
sed -e "s|^rawtoaces-data revision: \`.*\`|rawtoaces-data revision: \`$revision\`|" \
  -e "s|^DCamProf revision: \`.*\`|DCamProf revision: \`$dcamprof_revision\`|" \
  -e "s|^Image: \`.*\`|Image: \`$image\`|" \
  -e "s|^Debian snapshot: \`.*\`|Debian snapshot: \`$snapshot\`|" \
  "$assets/NOTICE.md" > "$work/out/NOTICE.md"
for pin in "rawtoaces-data revision: \`$revision\`" "DCamProf revision: \`$dcamprof_revision\`" \
  "Image: \`$image\`" "Debian snapshot: \`$snapshot\`"; do
  if ! grep -Fqx "$pin" "$work/out/NOTICE.md"; then
    echo "generate.sh: NOTICE.md has no line '$pin'" >&2
    exit 1
  fi
done

for profile in "$work"/out/*.dcp; do
  target="$assets/$(basename "$profile")"
  if [ -e "$target" ] && ! grep -aqF "$copyright" "$target"; then
    echo "generate.sh: $(basename "$profile") would replace a RawTherapee profile" >&2
    exit 1
  fi
done
for profile in "$assets"/*.dcp; do
  if grep -aqF "$copyright" "$profile"; then
    rm "$profile"
  fi
done
cp "$work"/out/*.dcp "$assets/"
cp "$work/out/NOTICE.md" "$assets/NOTICE.md"
cp "$work/rawtoaces/LICENSE" "$assets/LICENSE-Apache-2.0.txt"

echo "spectral camera profiles generated from $revision"
