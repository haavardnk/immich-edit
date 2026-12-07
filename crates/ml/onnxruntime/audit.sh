#!/usr/bin/env bash
set -euo pipefail

lib_dir=${1:?usage: audit.sh <lib dir>}

audit() {
  objdump -d --no-show-raw-insn "$1" | awk '
    / file format / {
      member = $1
      sub(/:$/, "", member)
      next
    }
    /^[0-9a-f]+ <.*>:$/ {
      symbol = $2
      next
    }
    /^ *[0-9a-f]+:\t/ {
      split($0, fields, "\t")
      split(fields[2], words, " ")
      mnemonic = words[1]
      operands = words[2]
      above_v2 = mnemonic ~ /^(mulx|shlx|shrx|sarx|rorx|bzhi|pdep|pext|andn|bextr|blsi|blsmsk|blsr|lzcnt|movbe)[wlq]?$/ ||
        mnemonic ~ /^(vzeroupper|vzeroall|k(mov|and|andn|or|xor|xnor|not|test|ortest|shiftl|shiftr|add|unpck)[bwdq]*)$/ ||
        (mnemonic ~ /^v/ && operands ~ /%[xyz]mm/)
      if (!above_v2) next
      if (tolower(member) ~ /(avx|fma|amx|vnni|^min_max_elements)/ || symbol ~ /non_temporal_store_memcpy_avx/) {
        dispatched[member]++
        dispatched_total++
      } else {
        unconditional[member " " symbol]++
        by_mnemonic[mnemonic]++
        unconditional_total++
      }
    }
    END {
      for (m in unconditional) printf "  %8d  %s\n", unconditional[m], m | "sort -rn | head -40"
      close("sort -rn | head -40")
      for (m in by_mnemonic) printf "  %8d  %s\n", by_mnemonic[m], m | "sort -rn | head -20"
      close("sort -rn | head -20")
      printf "%s: %d above x86-64-v2 unconditionally, %d in %d dispatched kernel objects\n",
        FILENAME_LABEL, unconditional_total, dispatched_total, length(dispatched)
      exit unconditional_total > 0
    }
  ' FILENAME_LABEL="$(basename "$1")"
}

status=0
for lib in "$lib_dir"/libonnxruntime.a "$lib_dir"/libwebgpu_dawn.so; do
  audit "$lib" || status=1
done
exit "$status"
