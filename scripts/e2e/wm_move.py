# Acts as a window manager would: moves the window and sends the synthetic ConfigureNotify (root-relative) winit waits for.
import sys, time
from Xlib import X, display, protocol
d = display.Display(); root = d.screen().root
def find(w, name):
    try: n = w.get_wm_name()
    except Exception: n = None
    if n == name: return w
    for c in w.query_tree().children:
        r = find(c, name)
        if r: return r
win = find(root, sys.argv[1])
x, y, w, h = map(int, sys.argv[2:6])
win.configure(x=x, y=y, width=w, height=h); d.sync()
ev = protocol.event.ConfigureNotify(window=win, event=win, x=x, y=y, width=w, height=h, border_width=0, above_sibling=X.NONE, override=False)
win.send_event(ev, event_mask=X.StructureNotifyMask); d.sync()
print("moved")
