#!/bin/sh
set -eu

cd "$(dirname "$0")"
root=..
fixtures=$root/crates/raw-pipeline/tests/fixtures
head_bytes=262144

for dir in seeds/*/; do
    target=$(basename "$dir")
    mkdir -p "corpus/$target"
    cp "$dir"* "corpus/$target/"
done

mkdir -p corpus/dcp corpus/watermark_png corpus/exif corpus/decode corpus/dng_opcodes

find "$root/crates/backend/assets/dcp" -name '*.dcp' -size -160k |
    while IFS= read -r dcp; do
        printf '%s %s\n' "$(wc -c < "$dcp" | tr -d ' ')" "$dcp"
    done |
    sort -n | awk 'NR == 1 || NR % 40 == 0' | cut -d' ' -f2- |
    while IFS= read -r dcp; do
        cp "$dcp" "corpus/dcp/$(basename "$dcp" | tr ' ' '_')"
    done

cp "$root/web/static/apple-touch-icon.png" "$root/web/static/icon-192.png" corpus/watermark_png/

for fixture in "$fixtures"/*; do
    name=$(basename "$fixture")
    case $name in
    *.md) continue ;;
    esac
    head -c "$head_bytes" "$fixture" > "corpus/exif/$name"
    head -c "$head_bytes" "$fixture" > "corpus/decode/$name"
done

mkdir -p corpus/hdr_metadata
for jpeg in imageio_gainmap.jpg imageio_gainmap_rot.jpg seine_sdr_gainmap_srgb.jpg; do
    { printf '\004'; cat "$fixtures/$jpeg"; } > "corpus/hdr_metadata/$jpeg"
done

u16le() {
    printf "\\$(printf %03o $(($1 & 255)))\\$(printf %03o $((($1 >> 8) & 255)))"
}

if command -v exiftool > /dev/null; then
    list_file=$(mktemp)
    trap 'rm -f "$list_file"' EXIT
    for dng in "$fixtures"/*.dng; do
        seed="corpus/dng_opcodes/$(basename "$dng")"
        printf '\021' > "$seed"
        for list in 1 2 3; do
            exiftool -q -q -b "-OpcodeList$list" "$dng" | head -c 65535 > "$list_file"
            u16le "$(wc -c < "$list_file" | tr -d ' ')" >> "$seed"
            cat "$list_file" >> "$seed"
        done
    done
fi
