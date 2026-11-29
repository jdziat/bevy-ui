import sys, time
from Xlib import X, display
from Xlib.ext import xtest
d = display.Display()
d.screen().root.warp_pointer(int(sys.argv[2]) if len(sys.argv)>2 else 700, 400); d.sync(); time.sleep(0.3)
n = int(sys.argv[1])
for _ in range(n):
    xtest.fake_input(d, X.ButtonPress, 5); xtest.fake_input(d, X.ButtonRelease, 5); d.sync(); time.sleep(0.05)
