#!/bin/sh
# Runs inside a virtual display AND a private session bus (see ../e2e.sh): starts the AT-SPI bus, the hello example, and reads its tree.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export WAYLAND_DISPLAY= GTK_A11Y=atspi
export VK_ICD_FILENAMES="${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
export BEVY_UI_CONFIG_DIR="${E2E_OUT:-/tmp/bevy-ui-e2e}/cfg-atspi"
LAUNCHER=$(ls /usr/libexec/at-spi-bus-launcher /usr/lib/at-spi2-core/at-spi-bus-launcher 2>/dev/null | head -1)
[ -n "$LAUNCHER" ] || { echo "SKIP"; exit 0; }
"$LAUNCHER" --launch-immediately >/dev/null 2>&1 &
sleep 2
"$ROOT/target/debug/examples/hello" >/dev/null 2>&1 &
APP=$!
sleep 12
python3 -I "$ROOT/scripts/e2e/atspi_tree.py" 2>/dev/null
kill $APP 2>/dev/null
