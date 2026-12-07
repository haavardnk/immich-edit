#!/usr/bin/env bash
set -euo pipefail

dir=${1:?usage: fetch.sh <dir>}
version=1.31.0
asset=onnxruntime-$version-x86_64-linux-x86-64-v2.tar.xz
sha256=743465bd8bea4317ea61e5bdb5733ce61323e671211d4cdcfed916a9f6f96f0b
url=https://github.com/haavardnk/immich-edit/releases/download/onnxruntime-$version-x86-64-v2/$asset

mkdir -p "$dir"
curl -fsSL --retry 3 -o "$dir/$asset" "$url"
echo "$sha256  $dir/$asset" | sha256sum -c --quiet
tar -C "$dir" -xJf "$dir/$asset"
rm "$dir/$asset"
