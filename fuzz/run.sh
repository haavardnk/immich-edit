#!/bin/bash
set -u

cd "$(dirname "$0")"
seconds=${1:-600}
[ $# -gt 0 ] && shift
targets=${*:-$(cargo fuzz list)}
parallel=${FUZZ_PARALLEL:-3}
host=$(rustc -vV | sed -n 's/^host: //p')
logs=${FUZZ_LOGS:-logs}

./seed.sh
mkdir -p "$logs"
: > "$logs/summary.txt"

run() {
    target=$1
    rss=4096
    timeout=10
    threads=
    case $target in
    edit_manifest) limits="-dict=dicts/edit_manifest.dict -max_len=16384" ;;
    decode)
        limits="-max_len=1048576"
        rss=6144
        timeout=60
        threads=1
        ;;
    exif)
        limits="-max_len=1048576"
        rss=6144
        ;;
    dng_opcodes) limits="-max_len=1048576" ;;
    *) limits="-max_len=262144" ;;
    esac
    if RAYON_NUM_THREADS=$threads cargo fuzz run -O --target "$host" "$target" "corpus/$target" -- \
        -max_total_time="$seconds" -rss_limit_mb="$rss" -malloc_limit_mb=2048 -timeout="$timeout" \
        -print_final_stats=1 $limits > "$logs/$target.log" 2>&1; then
        echo "$target ok" >> "$logs/summary.txt"
    else
        echo "$target FAILED" >> "$logs/summary.txt"
    fi
}

for target in $targets; do
    run "$target" &
    while [ "$(jobs -r | wc -l)" -ge "$parallel" ]; do
        sleep 1
    done
done
wait

cat "$logs/summary.txt"
! grep -q FAILED "$logs/summary.txt"
