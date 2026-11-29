# A real mouse drag: drag.py x1,y1 x2,y2
import sys, time
from Xlib import X, display
from Xlib.ext import xtest
d = display.Display(); root = d.screen().root
(x1, y1), (x2, y2) = [tuple(map(int, a.split(","))) for a in sys.argv[1:3]]
root.warp_pointer(x1, y1); d.sync(); time.sleep(0.4)
xtest.fake_input(d, X.ButtonPress, 1); d.sync(); time.sleep(0.2)
steps = 12
for i in range(1, steps + 1):
    root.warp_pointer(x1 + (x2 - x1) * i // steps, y1 + (y2 - y1) * i // steps); d.sync(); time.sleep(0.05)
time.sleep(0.2)
xtest.fake_input(d, X.ButtonRelease, 1); d.sync(); time.sleep(0.8)
print("dragged", sys.argv[1:3])
