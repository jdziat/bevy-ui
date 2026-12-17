#!/bin/bash
# GUI smoke test on a real macOS machine (a CI runner has a window server): the OS reads work, the apps open a window and draw,
# and a real click on the shell toolbar collapses the sidebar. Exit code = number of failed checks.
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
EX="$ROOT/target/debug/examples"
OUT="${SMOKE_OUT:-/tmp/bevy-ui-smoke}"; rm -rf "$OUT"; mkdir -p "$OUT"
FAILS=0
ok()   { echo "ok    $1"; }
fail() { echo "FAIL  $1"; FAILS=$((FAILS+1)); }
check() { if [ "$2" = "0" ]; then ok "$1"; else fail "$1"; fi; }

# 1. The OS reads (defaults) return answers on this machine.
"$EX/theme" os > "$OUT/os.txt" 2>&1; cat "$OUT/os.txt"
grep -q 'prefers_dark=Some' "$OUT/os.txt"; check "the OS read says light or dark" $?
grep -q 'accent=Some\|accent=None' "$OUT/os.txt"; check "the OS accent read ran" $?

# 2. Each app opens a window and draws. A blank capture compresses to almost nothing.
for app in hello shell gallery; do
  rm -rf "$OUT/cfg-$app"; mkdir -p "$OUT/cfg-$app"
  BEVY_UI_CONFIG_DIR="$OUT/cfg-$app" "$EX/$app" > "$OUT/$app.log" 2>&1 & PID=$!
  sleep 20
  screencapture -x "$OUT/$app.png" 2>"$OUT/$app-cap.err"
  kill -0 $PID 2>/dev/null; check "$app is still running after 20 s" $?
  kill $PID 2>/dev/null; wait $PID 2>/dev/null
  size=$(stat -f %z "$OUT/$app.png" 2>/dev/null || echo 0)
  [ "$size" -gt 60000 ]; check "$app drew something (screen capture $size bytes)" $?
  n=$(grep -c panicked "$OUT/$app.log"); [ "$n" = 0 ]; check "$app ran without a panic" $?
done

# 3. Real input: click the shell toolbar's "Toggle sidebar" button (logical x = EDGE_PAD 12 + LIGHTS_W 78 + 17 = 107, y = 22)
# and confirm layout.json records the sidebar as collapsed.
C="$OUT/cfg-click"; rm -rf "$C"; mkdir -p "$C/shell"
echo '{"version":1,"width":1100.0,"height":720.0,"x":100,"y":100,"maximised":false}' > "$C/shell/window.json"
BEVY_UI_CONFIG_DIR="$C" "$EX/shell" > "$OUT/shell-click.log" 2>&1 & PID=$!
sleep 20
screencapture -x "$OUT/shell-click.png"
swift "$ROOT/scripts/smoke/click.swift" "$PID" 107 22 > "$OUT/click-swift.txt" 2>&1
cat "$OUT/click-swift.txt"
sleep 3
grep -q '"collapsed": true' "$C/shell/layout.json" 2>/dev/null; rc=$?
saved=$(tr -d ' \n' < "$C/shell/layout.json" 2>/dev/null)
check "a real click on the toolbar button collapses the sidebar (saved: ${saved:-none})" "$rc"
screencapture -x "$OUT/shell-after-click.png"
kill $PID 2>/dev/null; wait $PID 2>/dev/null
exit $FAILS
