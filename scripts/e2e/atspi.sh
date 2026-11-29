#!/bin/sh
# Runs inside a virtual display AND a private session bus (see ../e2e.sh): starts the AT-SPI bus, the hello example, and reads its tree.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export WAYLAND_DISPLAY= GTK_A11Y=atspi
# Mesa's software Vulkan driver (lavapipe): its file is lvp_icd.json on some releases and lvp_icd.<arch>.json on others.
if [ -z "$VK_ICD_FILENAMES" ]; then
  VK_ICD_FILENAMES=$(ls /usr/share/vulkan/icd.d/lvp_icd*.json 2>/dev/null | head -1)
  export VK_ICD_FILENAMES
fi
export BEVY_UI_CONFIG_DIR="${E2E_OUT:-/tmp/bevy-ui-e2e}/cfg-atspi"
LAUNCHER=$(ls /usr/libexec/at-spi-bus-launcher /usr/lib/at-spi2-core/at-spi-bus-launcher 2>/dev/null | head -1)
[ -n "$LAUNCHER" ] || { echo "SKIP"; exit 0; }
LOG="${E2E_OUT:-/tmp/bevy-ui-e2e}/atspi"
mkdir -p "$LOG"
"$LAUNCHER" --launch-immediately >"$LOG/launcher.log" 2>&1 &
sleep 3
# A desktop sets this when a screen reader starts; toolkits (accesskit_unix included) stay dormant until it is true. A bare runner has no
# screen reader, so turn it on the way Orca would.
for prop in IsEnabled ScreenReaderEnabled; do
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status "$prop" "<true>" >>"$LOG/enable.log" 2>&1
done
GTK_A11Y=atspi "$ROOT/target/debug/examples/hello" >"$LOG/app.log" 2>&1 &
APP=$!
# A slow runner can need longer than a workstation for the app to register on the bus: ask again until the app appears.
for try in 1 2 3 4 5 6 7 8 9 10; do
  sleep 6
  python3 -I "$ROOT/scripts/e2e/atspi_tree.py" >"$LOG/tree.txt" 2>"$LOG/tree.err"
  # Done when everything the checks look for is there: the app registers first and fills in its tree over the next frames.
  have=1
  for want in "push button|Click me" "toggle button|Notifications" "push button|Close" "push button|Minimise" "push button|Maximise"; do
    grep -qxF "$want" "$LOG/tree.txt" || have=0
  done
  [ "$have" = 1 ] && break
done
cat "$LOG/tree.txt"
{ echo "--- atspi diagnostics (tries: $try)"; echo "env: DBUS_SESSION_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS"; echo "--- launcher.log"; tail -5 "$LOG/launcher.log"; echo "--- enable.log"; tail -4 "$LOG/enable.log"; echo "--- app.log"; grep -vE "WARN|INFO" "$LOG/app.log" | tail -4; echo "--- tree.err"; tail -5 "$LOG/tree.err"; echo "--- tree.txt ($(wc -l < "$LOG/tree.txt") lines)"; cat "$LOG/tree.txt"; } >&2
kill $APP 2>/dev/null
