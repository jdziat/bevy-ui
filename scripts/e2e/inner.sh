#!/bin/sh
# Runs inside a virtual X display (see ../e2e.sh). Each check prints "ok" or "FAIL" with a reason; the exit code is the failure count.
# Needs: a built target/debug/examples/{hello,gallery,notes,theme}, python3-xlib, imagemagick.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
EX="$ROOT/target/debug/examples"
OUT="${E2E_OUT:-/tmp/bevy-ui-e2e}"
mkdir -p "$OUT"
export WAYLAND_DISPLAY=
# Mesa's software Vulkan driver (lavapipe): its file is lvp_icd.json on some releases and lvp_icd.<arch>.json on others.
if [ -z "$VK_ICD_FILENAMES" ]; then
  VK_ICD_FILENAMES=$(ls /usr/share/vulkan/icd.d/lvp_icd*.json 2>/dev/null | head -1)
  export VK_ICD_FILENAMES
fi
FAILS=0
# The e2e needs these on the PATH; say which is missing instead of failing three checks with an empty value.
for tool in xwininfo import convert python3; do
  command -v "$tool" >/dev/null || echo "MISSING TOOL: $tool (Debian and Ubuntu: x11-utils, imagemagick, python3-xlib)"
done
ok()   { echo "ok    $1"; }
fail() { echo "FAIL  $1"; FAILS=$((FAILS+1)); }
# Panics in a log, except accesskit_unix's own: it panics on its thread when a session bus exists but the AT-SPI bus socket does not
# (a runner, a minimal container). Upstream defect; the app keeps running, which the other checks prove.
panics_in() { grep panicked "$1" | grep -vc accesskit_unix; }
check() { if [ "$2" = "0" ]; then ok "$1"; else fail "$1"; fi; }

# The mean colour of a region of a PNG, as "r g b" (0-255).
region_rgb() { convert "$1" -crop "$2" +repage -resize 1x1\! -format "%[fx:int(255*r)] %[fx:int(255*g)] %[fx:int(255*b)]" info: ; }
launch() { # name cfgdir desktop
  rm -rf "$2"; mkdir -p "$2"
  BEVY_UI_CONFIG_DIR="$2" BEVY_UI_DESKTOP="$3" "$EX/$1" > "$OUT/$1.log" 2>&1 &
  PID=$!
}
stop() { kill $PID 2>/dev/null; wait $PID 2>/dev/null; }
shot() { import -window root "$1"; }
# Wait up to 15 s for a file to match a pattern (a saved state lands after the save delay).
wait_grep() { i=0; while [ $i -lt 30 ]; do grep -q "$1" "$2" 2>/dev/null && return 0; sleep 0.5; i=$((i+1)); done; return 1; }

# 1. Every skin starts, draws, and puts its window controls where the skin says.
for skin in gnome windows kde macos; do
  launch hello "$OUT/cfg-$skin" $skin; sleep 11; shot "$OUT/hello-$skin.png"
  panics=$(panics_in "$OUT/hello.log"); stop
  check "hello starts on the $skin skin without a panic" "$panics"
  case $skin in
    macos) c=$(region_rgb "$OUT/hello-$skin.png" 10x10+14+14) ;;     # the first traffic light, left
    *)     c=$(region_rgb "$OUT/hello-$skin.png" 140x30+960+0) ;;   # window controls, right (the window is 1100 wide)
  esac
  bar=$(region_rgb "$OUT/hello-$skin.png" 200x8+400+2)
  [ "$bar" != "0 0 0" ]; check "the $skin window is on screen (its title bar is not the empty display)" $?
  [ "$c" != "$bar" ]; check "the $skin window controls are drawn (their strip differs from the bare bar)" $?
done

# 2. Dark and light: the same app takes the OS preference (forced through a theme file here; the OS read itself is unit tested).
rm -rf "$OUT/cfg-t"; mkdir -p "$OUT/cfg-t/hello"
echo '{"theme":"light","follow_os_accent":false}' > "$OUT/cfg-t/hello/appearance.json"
# hello does not persist; use the gallery, which does, so the saved choice is read at start
rm -rf "$OUT/cfg-l"; mkdir -p "$OUT/cfg-l/bevy-ui-gallery"
echo '{"theme":"light","follow_os_accent":false}' > "$OUT/cfg-l/bevy-ui-gallery/appearance.json"
BEVY_UI_CONFIG_DIR="$OUT/cfg-l" BEVY_UI_DESKTOP=gnome "$EX/gallery" > "$OUT/gallery.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/gallery-light.png"; stop
set -- $(region_rgb "$OUT/gallery-light.png" 300x200+500+300)
[ "$1" -gt 200 ]; check "a saved light choice draws a light page (mean red $1)" $?

# 3. A user theme loads, and an edit shows while the app runs (hot reload).
rm -rf "$OUT/cfg-h"; mkdir -p "$OUT/cfg-h/bevy-ui-gallery/themes"
echo '{"theme":"user:t","follow_os_accent":false}' > "$OUT/cfg-h/bevy-ui-gallery/appearance.json"
echo '{"format":1,"id":"t","extends":"dark","colors":{"accent":"#e8553d"}}' > "$OUT/cfg-h/bevy-ui-gallery/themes/t.json"
BEVY_UI_CONFIG_DIR="$OUT/cfg-h" BEVY_UI_DESKTOP=gnome "$EX/gallery" > "$OUT/gallery.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/hot-1.png"
echo '{"format":1,"id":"t","extends":"dark","colors":{"accent":"#2fbf71"}}' > "$OUT/cfg-h/bevy-ui-gallery/themes/t.json"
sleep 5; shot "$OUT/hot-2.png"; stop
a=$(region_rgb "$OUT/hot-1.png" 60x20+58+276); b=$(region_rgb "$OUT/hot-2.png" 60x20+58+276)
set -- $a; [ "$1" -gt "$2" ] && [ "$1" -gt "$3" ]; check "the user theme's coral accent is on the Primary button ($a)" $?
set -- $b; [ "$2" -gt "$1" ] && [ "$2" -gt "$3" ]; check "after an edit the same button is green without a restart ($b)" $?

# 4. The window is remembered: a move and resize are saved, and a relaunch opens there.
rm -rf "$OUT/cfg-w"; mkdir -p "$OUT/cfg-w/bevy-ui-gallery"
BEVY_UI_CONFIG_DIR="$OUT/cfg-w" "$EX/gallery" > "$OUT/gallery.log" 2>&1 & PID=$!
sleep 10; python3 -I "$ROOT/scripts/e2e/wm_move.py" Gallery 210 130 900 610 >/dev/null; sleep 4; stop
W="$OUT/cfg-w/bevy-ui-gallery/window.json"
grep -q '"x": 210' "$W" && grep -q '"y": 130' "$W" && grep -q '"width": 900' "$W"; check "a move and resize are written to window.json" $?
BEVY_UI_CONFIG_DIR="$OUT/cfg-w" "$EX/gallery" > "$OUT/gallery.log" 2>&1 & PID=$!
sleep 10; geo=$(xwininfo -root -tree 2>/dev/null | grep '"Gallery"' | grep -o '[0-9]*x[0-9]*+[0-9]*+[0-9]*' | head -1); stop
[ "$geo" = "900x610+210+130" ]; check "a relaunch opens the window where it was left ($geo)" $?

# 4b. A window the OS maximises (not our button) is remembered as maximised, and restoring it is remembered too.
BEVY_UI_CONFIG_DIR="$OUT/cfg-w" "$EX/gallery" > "$OUT/gallery.log" 2>&1 & PID=$!
sleep 10; python3 -I "$ROOT/scripts/e2e/wm_maximise.py" Gallery on >/dev/null; sleep 4
grep -q '"maximised": true' "$W"; check "a window maximised by the OS is saved as maximised" $?
python3 -I "$ROOT/scripts/e2e/wm_maximise.py" Gallery off >/dev/null; sleep 4; stop
grep -q '"maximised": false' "$W"; check "restoring it is saved too" $?

# 4c. Zoom: Ctrl+= grows everything and is saved; Ctrl+0 resets it. The Primary button of the gallery's first row is measured on screen.
rm -rf "$OUT/cfg-z"; mkdir -p "$OUT/cfg-z/bevy-ui-gallery"
BEVY_UI_CONFIG_DIR="$OUT/cfg-z" BEVY_UI_DESKTOP=gnome "$EX/gallery" > "$OUT/gallery.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/zoom-0.png"
python3 -I "$ROOT/scripts/e2e/keys.py" ctrl+equal ctrl+equal ctrl+equal >/dev/null; sleep 1.5; shot "$OUT/zoom-1.png"
Z="$OUT/cfg-z/bevy-ui-gallery/appearance.json"
grep -q '"zoom": 1.5' "$Z"; rc=$?; check "three Ctrl+= presses save a zoom of 1.5 ($(grep -o '"zoom": [0-9.]*' "$Z" 2>/dev/null))" $rc
# the page heading "Controls" is at the top left; its text width grows with the zoom: count the lit columns of the strip it sits in
w0=$(convert "$OUT/zoom-0.png" -crop 400x36+0+95 +repage -threshold 55% -trim -format "%w" info: 2>/dev/null)
w1=$(convert "$OUT/zoom-1.png" -crop 400x60+0+95 +repage -threshold 55% -trim -format "%w" info: 2>/dev/null)
[ "${w1:-0}" -gt "${w0:-999}" ]; check "the content is drawn bigger at zoom 1.5 (heading $w0 px -> $w1 px wide)" $?
python3 -I "$ROOT/scripts/e2e/keys.py" ctrl+0 >/dev/null; sleep 1.5; shot "$OUT/zoom-2.png"
grep -q '"zoom": 1.0' "$Z"; rc=$?; check "Ctrl+0 resets the saved zoom ($(grep -o '"zoom": [0-9.]*' "$Z" 2>/dev/null))" $rc
w2=$(convert "$OUT/zoom-2.png" -crop 400x36+0+95 +repage -threshold 55% -trim -format "%w" info: 2>/dev/null)
[ "$w2" = "$w0" ]; check "after the reset the content is back to its first size (heading $w0 px, now $w2 px)" $?
stop

# 5. A window saved on a monitor that is gone opens on screen.
rm -rf "$OUT/cfg-m"; mkdir -p "$OUT/cfg-m/bevy-ui-gallery"
echo '{"version":1,"width":800.0,"height":500.0,"x":9000,"y":6000,"maximised":false}' > "$OUT/cfg-m/bevy-ui-gallery/window.json"
BEVY_UI_CONFIG_DIR="$OUT/cfg-m" "$EX/gallery" > "$OUT/gallery.log" 2>&1 & PID=$!
sleep 10; geo=$(xwininfo -root -tree 2>/dev/null | grep '"Gallery"' | grep -o '[0-9]*x[0-9]*+[0-9]*+[0-9]*' | head -1); stop
x=${geo#*x*+}; x=${x%%+*}
[ -n "$x" ] && [ "$x" -lt 1200 ]; check "a position on an unplugged monitor is brought on screen ($geo)" $?

# 6. A real app flow: add a note, delete it, undo it.
rm -rf "$OUT/cfg-n"; mkdir -p "$OUT/cfg-n"
BEVY_UI_CONFIG_DIR="$OUT/cfg-n" BEVY_UI_DESKTOP=gnome "$EX/notes" > "$OUT/notes.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/notes-0.png"
python3 -I "$ROOT/scripts/e2e/click.py" 27,26 >/dev/null; sleep 1; shot "$OUT/notes-1.png"
# A click that lands before a freshly started window is ready is lost (seen on a loaded machine): once more if nothing changed.
if [ "$(region_rgb "$OUT/notes-0.png" 240x36+15+208)" = "$(region_rgb "$OUT/notes-1.png" 240x36+15+208)" ]; then
  python3 -I "$ROOT/scripts/e2e/click.py" 27,26 >/dev/null; sleep 1; shot "$OUT/notes-1.png"
fi
# the third row of the list (y about 201..250) is only highlighted once the note exists
before=$(region_rgb "$OUT/notes-0.png" 240x36+15+208); after=$(region_rgb "$OUT/notes-1.png" 240x36+15+208)
[ "$before" != "$after" ]; check "New note adds a third row to the list" $?
python3 -I "$ROOT/scripts/e2e/click.py" 919,26 714,395 >/dev/null; sleep 1; shot "$OUT/notes-2.png"
toast=$(region_rgb "$OUT/notes-2.png" 200x40+900+660); plain=$(region_rgb "$OUT/notes-0.png" 200x40+900+660)
[ "$toast" != "$plain" ]; check "Delete, confirm: the Undo toast appears" $?
python3 -I "$ROOT/scripts/e2e/click.py" 1015,680 >/dev/null; sleep 1; shot "$OUT/notes-3.png"
gone=$(region_rgb "$OUT/notes-3.png" 200x40+900+660)
[ "$gone" = "$plain" ]; check "Undo clears the toast" $?
panics=$(panics_in "$OUT/notes.log"); stop
check "the notes flow ran without a panic" "$panics"

# 7. Dialogs fail loudly, never hang: no session bus is an error toast.
rm -rf "$OUT/cfg-d"; mkdir -p "$OUT/cfg-d"
env -u DBUS_SESSION_BUS_ADDRESS -u XDG_RUNTIME_DIR BEVY_UI_CONFIG_DIR="$OUT/cfg-d" BEVY_UI_DESKTOP=gnome "$EX/notes" > "$OUT/notes.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/dlg-0.png"; python3 -I "$ROOT/scripts/e2e/click.py" 956,26 >/dev/null; sleep 1.5; shot "$OUT/dlg-1.png"; stop
before=$(region_rgb "$OUT/dlg-0.png" 460x70+620+640); after=$(region_rgb "$OUT/dlg-1.png" 460x70+620+640)
[ "$before" != "$after" ]; check "Open without a D-Bus session shows an error toast" $?

# 7b. The Prowl-style shell on the macOS look: toolbar, floating sidebar and cards draw, and a card click marks that card.
rm -rf "$OUT/cfg-s"; mkdir -p "$OUT/cfg-s"
BEVY_UI_CONFIG_DIR="$OUT/cfg-s" BEVY_UI_DESKTOP=macos "$EX/shell" > "$OUT/shell.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/shell-0.png"
panics=$(panics_in "$OUT/shell.log")
# Floating means the window ground is darker than the plain app background (30 in the dark macOS look), so the panels stand clear of
# it. The example's own margin leaves bare ground at the edge either way; what only `surface::floats` changes is that ground's colour.
edge=$(region_rgb "$OUT/shell-0.png" 4x40+1+500)       # beside the sidebar, at the window edge
inside=$(region_rgb "$OUT/shell-0.png" 40x40+120+640)  # inside the sidebar panel (below its rows)
set -- $edge; ground_r=$1; set -- $inside; panel_r=$1
[ "$ground_r" -lt "$panel_r" ]; check "macOS shell: the ground is darker than the panels ($edge vs $inside)" $?
tb=$(region_rgb "$OUT/shell-0.png" 12x24+742+10)       # the left edge of the action capsule
bare=$(region_rgb "$OUT/shell-0.png" 90x24+400+10)     # bare toolbar between the pills
[ "$tb" != "$bare" ]; check "macOS shell: the toolbar draws its capsule actions" $?
before=$(region_rgb "$OUT/shell-0.png" 6x20+300+110)   # the first card's header (below the tab strip)
python3 -I "$ROOT/scripts/e2e/click.py" 900,111 >/dev/null; sleep 1; shot "$OUT/shell-1.png"
after=$(region_rgb "$OUT/shell-1.png" 6x20+300+110)
[ "$before" != "$after" ]; check "macOS shell: clicking a card header moves the selection (first card unmarks)" $?
# Sidebar: clicking another worktree row moves the selection. The row it leaves loses the accent tint (it keeps the faint row fill); the one it enters gains the accent blue.
# Rows (screen y): main 213, fix/cache-expiry 253 (selected at start), feature/retry-downloader 292.
leave=$(region_rgb "$OUT/shell-1.png" 4x10+26+210)
python3 -I "$ROOT/scripts/e2e/click.py" 140,254 >/dev/null; sleep 1; shot "$OUT/shell-2.png"
leave_after=$(region_rgb "$OUT/shell-2.png" 4x10+26+210)
enter_after=$(region_rgb "$OUT/shell-2.png" 4x10+26+250)
plain=$(region_rgb "$OUT/shell-2.png" 4x10+26+400)    # bare panel, between the repo and agent lists
set -- $leave_after; la_r=$1; set -- $enter_after; en_b=$3; [ "$leave" != "$leave_after" ] && [ "$la_r" -lt 80 ] && [ "$en_b" -gt 150 ]; check "macOS shell: clicking a worktree row moves the selection (left row $leave -> $leave_after, entered $enter_after)" $?
# The view switcher: the selected segment is the accent; clicking another moves it.
seg_before=$(region_rgb "$OUT/shell-2.png" 6x6+57+68)
python3 -I "$ROOT/scripts/e2e/click.py" 59,68 >/dev/null; sleep 1; shot "$OUT/shell-3.png"
seg_after=$(region_rgb "$OUT/shell-3.png" 6x6+57+68)
[ "$seg_before" != "$seg_after" ]; check "macOS shell: clicking a switcher segment selects it" $?
# Session tabs: clicking the second tab selects it (its raised macOS tab pill and selected title ink appear).
tab_before=$(region_rgb "$OUT/shell-3.png" 120x20+620+60)
python3 -I "$ROOT/scripts/e2e/click.py" 675,70 >/dev/null; sleep 1; shot "$OUT/shell-4.png"
tab_after=$(region_rgb "$OUT/shell-4.png" 120x20+620+60)
[ "$tab_before" != "$tab_after" ]; check "macOS shell: clicking a session tab selects it" $?
stop
check "macOS shell ran without a panic" "$panics"

# 7b2. The toolbar is the title bar (ChromeMode::Unified): the lights are drawn inside it, a double click on its bare part and a drag
# from it do not break it, and the close light closes the window.
rm -rf "$OUT/cfg-u"; mkdir -p "$OUT/cfg-u"
BEVY_UI_CONFIG_DIR="$OUT/cfg-u" BEVY_UI_DESKTOP=macos "$EX/shell" > "$OUT/shell-u.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/shell-u0.png"
light=$(region_rgb "$OUT/shell-u0.png" 6x6+16+19); ground=$(region_rgb "$OUT/shell-u0.png" 6x6+16+2)
[ "$light" != "$ground" ]; check "unified toolbar: the close light is drawn inside it (light $light, ground $ground)" $?
python3 -I "$ROOT/scripts/e2e/click.py" 322,22 322,22 >/dev/null; sleep 1
python3 -I "$ROOT/scripts/e2e/drag.py" 322,22 372,60 >/dev/null; sleep 1; shot "$OUT/shell-u1.png"
bar=$(region_rgb "$OUT/shell-u1.png" 90x20+400+12)
kill -0 $PID 2>/dev/null; check "unified toolbar: a double click and a drag on its bare part leave it running" $?
python3 -I "$ROOT/scripts/e2e/click.py" 22,22 >/dev/null; sleep 3
if kill -0 $PID 2>/dev/null; then fail "unified toolbar: the close light closes the window"; else ok "unified toolbar: the close light closes the window"; fi
stop

# 7b3. With a window manager (a small one that answers the same requests a real one does): a drag from the toolbar's bare part moves
# the window, and a double click there maximises it, then restores it.
rm -rf "$OUT/cfg-d"; mkdir -p "$OUT/cfg-d"
BEVY_UI_CONFIG_DIR="$OUT/cfg-d" BEVY_UI_DESKTOP=macos "$EX/shell" > "$OUT/shell-d.log" 2>&1 & PID=$!
sleep 11; python3 -I "$ROOT/scripts/e2e/mini_wm.py" > "$OUT/mini_wm.log" 2>&1 & WM=$!; sleep 2
D="$OUT/cfg-d/shell/window.json"
python3 -I "$ROOT/scripts/e2e/drag.py" 322,22 422,82 >/dev/null; wait_grep '"x": [1-9]' "$D"
x=$(grep -o '"x": -\?[0-9]*' "$D" 2>/dev/null | grep -o '[-0-9]*$'); y=$(grep -o '"y": -\?[0-9]*' "$D" 2>/dev/null | grep -o '[-0-9]*$')
[ -n "$x" ] && [ "$x" -ge 60 ] && [ "$x" -le 140 ] && [ -n "$y" ] && [ "$y" -ge 40 ] && [ "$y" -le 80 ]; check "unified toolbar: dragging its bare part moves the window by the drag (saved x=$x y=$y, wanted about 100,60)" $?
python3 -I "$ROOT/scripts/e2e/dclick.py" 422,82 >/dev/null; sleep 5
wait_grep '"maximised": true' "$D"; check "unified toolbar: a double click maximises the window" $?
python3 -I "$ROOT/scripts/e2e/dclick.py" 322,22 >/dev/null; sleep 4
wait_grep '"maximised": false' "$D"; check "unified toolbar: a second double click restores it" $?
kill $WM 2>/dev/null; stop

# 7c. The command palette: opens with an initial query, shows a highlighted (accent) row, and its rows are filtered.
rm -rf "$OUT/cfg-p"; mkdir -p "$OUT/cfg-p"
SHELL_PALETTE=launch BEVY_UI_CONFIG_DIR="$OUT/cfg-p" BEVY_UI_DESKTOP=macos "$EX/shell" > "$OUT/shell-p.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/palette-0.png"; stop
hi=$(region_rgb "$OUT/palette-0.png" 30x10+330+165)    # the highlighted row's left edge
set -- $hi; [ "$3" -gt "$1" ] && [ "$3" -gt 150 ]; check "palette: the highlighted row is the accent blue ($hi)" $?
row=$(region_rgb "$OUT/palette-0.png" 30x10+330+215)   # the next row, not highlighted
[ "$row" != "$hi" ]; check "palette: only one row is highlighted" $?
n=$(region_rgb "$OUT/palette-0.png" 30x10+330+390)     # below the four matches: the palette ends, so this is the page, not a row
[ "$n" != "$row" ]; check "palette: the list is filtered to the matches" $?

# 7d. A resizable sidebar: a real drag of its edge changes the width, the width is saved, and a relaunch opens at it.
rm -rf "$OUT/cfg-r"; mkdir -p "$OUT/cfg-r/shell"
BEVY_UI_CONFIG_DIR="$OUT/cfg-r" BEVY_UI_DESKTOP=macos "$EX/shell" > "$OUT/shell-r.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/resize-0.png"
python3 -I "$ROOT/scripts/e2e/drag.py" 272,400 350,400 >/dev/null; sleep 1.5; shot "$OUT/resize-1.png"
L="$OUT/cfg-r/shell/layout.json"
w=$(grep -o '"width": [0-9.]*' "$L" 2>/dev/null | grep -o '[0-9.]*$' | head -1)
[ -n "$w" ] && [ "${w%.*}" -ge 330 ] && [ "${w%.*}" -le 360 ]; check "dragging the sidebar edge to x=350 saves a width near 350 (saved: ${w:-none})" $?
a=$(region_rgb "$OUT/resize-0.png" 6x40+320+400); b=$(region_rgb "$OUT/resize-1.png" 6x40+320+400)
[ "$a" != "$b" ]; check "the sidebar visibly widened (a pixel strip at x=320 changed: $a -> $b)" $?
python3 -I "$ROOT/scripts/e2e/drag.py" 350,400 60,400 >/dev/null; sleep 1.5
grep -q '"collapsed": true' "$L"; rc=$?; check "dragging the edge far left collapses the sidebar (saved: $(grep -o '"collapsed": [a-z]*' "$L" 2>/dev/null))" $rc
stop
BEVY_UI_CONFIG_DIR="$OUT/cfg-r" BEVY_UI_DESKTOP=macos "$EX/shell" > "$OUT/shell-r.log" 2>&1 & PID=$!
sleep 11; shot "$OUT/resize-2.png"; stop
side=$(region_rgb "$OUT/resize-2.png" 40x40+120+500)    # where the sidebar was: now the canvas ground or a card, not the sidebar panel
[ "$side" != "$(region_rgb "$OUT/resize-0.png" 40x40+120+500)" ]; check "a relaunch opens with the sidebar still collapsed" $?

# 7e. A very large list: 100,000 worktrees. The window opens and answers input within the same time as a small one, and scrolling moves it.
rm -rf "$OUT/cfg-big"; mkdir -p "$OUT/cfg-big"
SHELL_ROWS=100000 BEVY_UI_CONFIG_DIR="$OUT/cfg-big" BEVY_UI_DESKTOP=macos "$EX/shell" > "$OUT/shell-big.log" 2>&1 & PID=$!
sleep 12; shot "$OUT/big-0.png"
python3 -I "$ROOT/scripts/e2e/wheel.py" 60 120 >/dev/null; sleep 1.2; shot "$OUT/big-1.png"
a=$(region_rgb "$OUT/big-0.png" 200x300+40+200); b=$(region_rgb "$OUT/big-1.png" 200x300+40+200)
[ "$a" != "$b" ]; check "100,000 rows: the list scrolls ($a -> $b)" $?
python3 -I "$ROOT/scripts/e2e/click.py" 100,330 >/dev/null; sleep 1; shot "$OUT/big-2.png"
c=$(region_rgb "$OUT/big-2.png" 8x30+30+318)
[ "$c" != "$(region_rgb "$OUT/big-1.png" 8x30+30+318)" ]; check "100,000 rows: a click still selects a row" $?
panics=$(panics_in "$OUT/shell-big.log"); stop
check "100,000 rows: no panic" "$panics"

# 8. The screen reader bridge: a real AT-SPI client (what Orca uses) reads the app's tree and finds named, role-correct controls.
tree=$(dbus-run-session -- "$ROOT/scripts/e2e/atspi.sh" 2>"$OUT/atspi-diag.txt")
if [ "$tree" = "SKIP" ] || ! command -v dbus-run-session >/dev/null; then
  echo "skip  screen reader tree (no at-spi-bus-launcher or dbus-run-session)"
else
  for want in "button|Click me" "toggle button|Notifications" "button|Close" "button|Minimise" "button|Maximise"; do
    echo "$tree" | grep -qxF "$want"; check "AT-SPI exposes \"$want\"" $?
  done
fi

if [ "$FAILS" -gt 0 ]; then
  echo
  [ -f "$OUT/atspi-diag.txt" ] && { echo "--- atspi-diag.txt"; sed 's/\x1b\[[0-9;]*m//g' "$OUT/atspi-diag.txt" | tail -20; }
  echo "--- diagnostics (a failed run needs the app's own words) ---"
  echo "VK_ICD_FILENAMES=$VK_ICD_FILENAMES"; ls /usr/share/vulkan/icd.d/ 2>&1 | head
  for l in hello gallery notes; do
    [ -f "$OUT/$l.log" ] && { echo "--- $l.log (last 25 lines)"; tail -25 "$OUT/$l.log" | sed 's/\x1b\[[0-9;]*m//g'; }
  done
fi
echo
echo "e2e: $FAILS failed"
exit $FAILS
