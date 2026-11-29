#!/bin/sh
# End to end: builds the examples, runs them in a virtual display with injected input, and asserts on what they draw and write.
#   scripts/e2e.sh
# Needs xvfb, imagemagick, python3-xlib and Mesa's software Vulkan (lavapipe) on Linux.
set -e
cd "$(dirname "$0")/.."
cargo build -p bevy-ui-app --examples
exec xvfb-run -a -s "-screen 0 1280x720x24" scripts/e2e/inner.sh
