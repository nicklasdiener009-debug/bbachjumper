#!/bin/sh
# Builds the content and runs every check at the same time (about 25 seconds). Exit code 1 when one fails. Usage: sh content/check_all.sh <python with numpy and scipy>
cd "$(dirname "$0")"; S=../tools/content-format; T=$(mktemp -d)
python3 source/build.py || exit 1
python3 extras.py > "$T/extras" 2>&1; echo "exit $?" >> "$T/extras"   # writes into data/ too, so before the rest
run() { n=$1; shift; { "$@" > "$T/$n" 2>&1; echo "exit $?" >> "$T/$n"; } & }
run format python3 $S/check_content.py data
run design python3 verify.py
run finds python3 finds.py
run supply "$1" supply.py
run setups "$1" setups.py
run guilds "$1" guilds.py
run works python3 works.py
run start python3 playable_start.py
run guide python3 guide.py; run trips python3 trips.py
run hours env PYTHONPATH=../tools/content-checker "$1" -m content_checker data --team 4 --format-checker $S/check_content.py
mkdir -p "$T/off"; run trade_off sh -c "CONTENT_OUT=$T/off/data CONTENT_TRADE=off python3 source/build.py && python3 $S/check_content.py $T/off/data && python3 verify.py $T/off/data"
wait; for f in format design start finds supply setups guilds works extras trips guide trade_off hours; do echo "== $f"; cut -c1-220 "$T/$f" | head -${LINES_MAX:-14}; tail -1 "$T/$f"; done
red=$(cd "$T"; for f in *; do [ -f "$f" ] && [ "$(tail -1 "$f")" != "exit 0" ] && printf "%s " "$f"; done); rm -r "$T"
[ -z "$red" ] || { echo "RED: $red"; exit 1; }
