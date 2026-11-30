#!/bin/bash
# GUI smoke test on a real macOS machine (a CI runner has a window server): the OS reads work, the apps open a window and draw, and
# the window state is written. Exit code = number of failed checks.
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
# 3. Real input: the shell (a frameless Unified window) opens wherever macOS puts it; a click on its toolbar's first button collapses
# the sidebar, which the app saves to layout.json. click.swift posts real CoreGraphics events (the runner grants accessibility).
C="$OUT/cfg-click"; rm -rf "$C"; mkdir -p "$C/shell"
echo '{"version":1,"width":1100.0,"height":720.0,"x":100,"y":100,"maximised":false}' > "$C/shell/window.json"
BEVY_UI_CONFIG_DIR="$C" "$EX/shell" > "$OUT/shell-click.log" 2>&1 & PID=$!
sleep 20
python3 -m pip install --quiet --user --break-system-packages pillow 2>>"$OUT/pip.err"
screencapture -x "$OUT/shell-click.png"
xy=$(python3 "$ROOT/scripts/smoke/find_red.py" "$OUT/shell-click.png")
echo "red light at: $xy"
if [ "$xy" != "none" ]; then
  lx=${xy% *}; ly=${xy#* }
  # The toolbar's first button's centre sits about 98 px right of and 3 px below the red light (measured on the runner).
  bx=$((lx + 98)); by=$((ly + 3))
  echo "clicking the toolbar button at $bx,$by"
  # The first click only makes the window key (a real user's click would activate it); the second is the one the button sees.
  swift "$ROOT/scripts/smoke/click.swift" "$bx" "$by" Shell >> "$OUT/click-swift.txt" 2>&1
  sleep 5
  grep -q '"collapsed": true' "$C/shell/layout.json" 2>/dev/null
  check "a real click on the toolbar button collapses the sidebar (saved: $(tr -d ' \n' < "$C/shell/layout.json" 2>/dev/null))" $?
  # Probe: the same click path on an in-window widget (the sidebar's view switcher, third segment at about lights.x+207, y+51): the sidebar's rows change.
  python3 "$ROOT/scripts/smoke/find_red.py" "$OUT/shell-click.png" >/dev/null 2>&1
  sx=$((lx + 207)); sy=$((ly + 51))
  swift "$ROOT/scripts/smoke/click.swift" "$sx" "$sy" Shell >> "$OUT/click-swift.txt" 2>&1
  sleep 3
  python3 - "$OUT/shell-before-probe.png" "$OUT/shell-after-probe.png" <<'PY'
import sys
from PIL import Image
a = Image.open(sys.argv[1]).convert('RGB'); b = Image.open(sys.argv[2]).convert('RGB')
d = sum(1 for y in range(150, 700, 3) for x in range(80, 360, 3) if a.getpixel((x, y)) != b.getpixel((x, y)))
print("probe-diff", d)
PY
else
  fail "the shell window was not found in the screenshot"
fi
cp "$OUT/shell-click.png" "$OUT/shell-before-probe.png"
screencapture -x "$OUT/shell-after-probe.png" 2>/dev/null
screencapture -x "$OUT/shell-after-click.png"
kill $PID 2>/dev/null; wait $PID 2>/dev/null
exit $FAILS
