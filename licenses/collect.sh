#!/usr/bin/env bash
set -euo pipefail

mkdir -p "${1:?usage: collect.sh <dir>}"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."

ort=$(sed -n 's/^version=//p' crates/ml/onnxruntime/fetch.sh)
mkdir -p "$out/onnxruntime" "$out/lensfun" "$out/camera-profiles"
for file in LICENSE ThirdPartyNotices.txt; do
  curl -fsSL --retry 3 -o "$out/onnxruntime/$file" \
    "https://raw.githubusercontent.com/microsoft/onnxruntime/v$ort/$file"
done
cp crates/lens-profiles/data/{NOTICE.md,LICENSE-CC-BY-SA-3.0.txt} "$out/lensfun/"
cp crates/backend/assets/dcp/{NOTICE.md,LICENSE-Apache-2.0.txt} "$out/camera-profiles/"

cargo fetch --locked
shipped=$({
  for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
    cargo tree --frozen -p immich-edit-backend --target "$target" -e normal,no-proc-macro --prefix none
  done
  cargo tree --frozen -p web-render --target wasm32-unknown-unknown -e normal,no-proc-macro --prefix none
  cargo tree --frozen -p jpegxl-src --depth 0 --prefix none
} | awk '$3 !~ /^\(\// { print $1, substr($2, 2) }' | sort -u)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if ! cargo about generate --workspace --frozen --fail -c licenses/about.toml --format json \
  -o "$work/about.json" 2> "$work/log" || grep -q WARN "$work/log"; then
  cat "$work/log" >&2
  exit 1
fi
jq -r --arg shipped "$shipped" '
  ($shipped | split("\n")) as $shipped
  | [.licenses[]
      | .users = ([.used_by[].crate | "\(.name) \(.version)"] | unique | map(select(IN($shipped[]))))
      | select(.users != [])] as $licences
  | ($shipped - [$licences[].users[]]) as $missing
  | if $missing != [] then error("no licence for \($missing | join(", "))") end
  | ["Third-party crates built into the immich-edit server and its in-browser renderer, with their licence notices."]
    + [$licences[] | "\(.name)\n\nUsed by:\n\(.users | map("- " + .) | join("\n"))\n\n\(.text | sub("\\s+$"; ""))"]
  | join("\n\n" + "-" * 80 + "\n\n")
' "$work/about.json" > "$out/third-party-rust.txt"
