# A real double click at x,y: two presses well inside the double-click time.
import sys, time
from Xlib import X, display
from Xlib.ext import xtest
d = display.Display()
x, y = map(int, sys.argv[1].split(","))
d.screen().root.warp_pointer(x, y); d.sync(); time.sleep(0.5)
for _ in range(2):
    xtest.fake_input(d, X.ButtonPress, 1); d.sync(); time.sleep(0.05)
    xtest.fake_input(d, X.ButtonRelease, 1); d.sync(); time.sleep(0.08)
time.sleep(1)
print("double clicked", sys.argv[1])
