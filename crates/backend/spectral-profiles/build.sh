#!/bin/sh
set -eu

printf 'deb http://snapshot.debian.org/archive/debian/%s trixie main\n' "$SNAPSHOT" > /etc/apt/sources.list
rm -f /etc/apt/sources.list.d/debian.sources
quiet() {
  log="$1"
  shift
  if ! "$@" > "$log" 2>&1; then
    cat "$log" >&2
    exit 1
  fi
}

apt-get -qq -o Acquire::Check-Valid-Until=false -o Acquire::Retries=5 update
apt-get -qq -o Acquire::Retries=5 install -y --no-install-recommends \
  gcc make libc6-dev liblcms2-dev libtiff-dev jq > /dev/null

cp -r /dcamprof /tmp/dcamprof
quiet /tmp/make.log make -s -C /tmp/dcamprof/src
dcamprof=/tmp/dcamprof/src/dcamprof
tab="$(printf '\t')"

cd /tmp
while IFS="$tab" read -r stem model; do
  jq -e '
    if .header.license != "Apache-2.0" then error("license \(.header.license)") else . end
    | .spectral_data as $s
    | ($s.data.main | keys | map(tonumber) | sort) as $bands
    | if $bands != [range(380; 781; 5)] then error("bands must be 380 to 780 by 5") else . end
    | {camera_name: "\(.header.manufacturer) \(.header.model)", ssf_bands: [380, 780, 5]}
      + ([["R", "red_ssf"], ["G", "green_ssf"], ["B", "blue_ssf"]]
         | map(.[0] as $channel | .[1] as $key
               | ($s.index.main | index($channel)) as $i
               | {($key): [$bands[] | $s.data.main[tostring][$i]]})
         | add)
  ' "/ssf/${stem}_380_780_5.json" > ssf.json
  for illuminant in StdA D65; do
    quiet target.log "$dcamprof" make-target -c ssf.json -i "$illuminant" -p cc24 -p kuopio-natural target.ti3
    quiet fit.log "$dcamprof" make-profile -c ssf.json -i "$illuminant" target.ti3 "$illuminant.json"
    awk -v name="$model $illuminant" '
      /^Patch matching for class "/ { class = $5; gsub(/"/, "", class); average = -1 }
      /Native LUT patch match average DE/ { average = $7 + 0 }
      /^ +max DE/ && class != "" {
        max = $3 + 0
        if (average < 0) failed = 1
        checked[class] = 1
        printf "%s %s: average %.2f, max %.2f\n", name, class, average, max
        if (class == "cc24" && (average > 2.5 || max > 6.0)) failed = 1
        if (class == "kuopio-natural" && average > 3.0) failed = 1
        class = ""
      }
      END {
        if (failed || !checked["cc24"] || !checked["kuopio-natural"]) {
          print name ": fit outside the bound" > "/dev/stderr"
          exit 1
        }
      }
    ' fit.log
  done
  quiet dcp.log "$dcamprof" make-dcp -n "$model" -d "$model" -c "$COPYRIGHT" -i StdA -I D65 StdA.json D65.json "/out/$model.dcp"
done < /generator/cameras.tsv
