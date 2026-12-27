#!/bin/bash
# Every test that needs no signing key. Needs: cargo, node, python3 with playwright, Chrome (CHROME=path to use another).
cd "$(dirname "$0")/.."; mkdir -p /tmp/mob; T=tools_dev/ui; bad=0
run() { echo "== $1"; shift; "$@" > /tmp/mob/out.txt 2>&1; c=$?; grep -E "FAIL|passed|panicked|Traceback|Error|^steps|^\[[0-9]" /tmp/mob/out.txt | head -12; if [ $c != 0 ] || grep -qE "FAIL|Traceback|[1-9][0-9]* failed" /tmp/mob/out.txt; then bad=1; echo "   PROBLEM (see above)"; fi; }
run "engine" cargo test
run "lint" cargo clippy --all-targets -- -D warnings
run "real item data" cargo test --release real_data -- --ignored
run "search data" cargo test --release lookup_dump -- --ignored
run "search fixture" python3 $T/search_data.py
run "PC window" python3 $T/pc_test.py
run "phone page" python3 $T/phone_test.py
run "search page" python3 $T/search_test.py
run "random clicks" python3 $T/monkey.py 2
run "website" node tools_dev/site_test.mjs
[ $bad = 0 ] && echo "ALL GOOD" || echo "SOMETHING FAILED"; exit $bad
