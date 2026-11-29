import sys, time
from Xlib import X, display
from Xlib.ext import xtest
d = display.Display()
def click(x, y):
    d.screen().root.warp_pointer(x, y); d.sync(); time.sleep(0.4)
    xtest.fake_input(d, X.ButtonPress, 1); d.sync(); time.sleep(0.12)
    xtest.fake_input(d, X.ButtonRelease, 1); d.sync(); time.sleep(0.6)
for pair in sys.argv[1:]:
    x, y = pair.split(",")
    click(int(x), int(y))
print("clicked", sys.argv[1:])
