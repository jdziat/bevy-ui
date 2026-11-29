# Presses a key chord with a real X key event: keys.py ctrl+equal, keys.py ctrl+0
import sys, time
from Xlib import X, XK, display
from Xlib.ext import xtest
d = display.Display()
root = d.screen().root
# No window manager here: keys go to the focused window, so find the app's window (the biggest mapped child) and focus it, with the
# pointer over it.
def biggest(w):
    best = None
    for c in w.query_tree().children:
        try:
            g = c.get_geometry(); a = c.get_attributes()
        except Exception:
            continue
        if a.map_state == X.IsViewable and g.width > 300 and (best is None or g.width * g.height > best[1]):
            best = (c, g.width * g.height, g)
    return best
b = biggest(root)
if b:
    b[0].set_input_focus(X.RevertToParent, X.CurrentTime)
    root.warp_pointer(b[2].x + b[2].width // 2, b[2].y + b[2].height // 2)
    d.sync(); time.sleep(0.3)
for chord in sys.argv[1:]:
    mods, _, key = chord.rpartition("+")
    codes = [d.keysym_to_keycode(XK.string_to_keysym({"ctrl": "Control_L", "shift": "Shift_L", "cmd": "Super_L"}[m])) for m in mods.split("+") if m]
    target = d.keysym_to_keycode(XK.string_to_keysym(key))
    for c in codes: xtest.fake_input(d, X.KeyPress, c)
    d.sync(); time.sleep(0.1)
    xtest.fake_input(d, X.KeyPress, target); xtest.fake_input(d, X.KeyRelease, target)
    d.sync(); time.sleep(0.1)
    for c in reversed(codes): xtest.fake_input(d, X.KeyRelease, c)
    d.sync(); time.sleep(0.6)
print("pressed", sys.argv[1:])
