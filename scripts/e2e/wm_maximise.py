# Marks a window maximised the way a window manager does: the _NET_WM_STATE property winit reads for `is_maximized`.
import sys
from Xlib import X, Xatom, display
d = display.Display(); root = d.screen().root
def find(w, name):
    try: n = w.get_wm_name()
    except Exception: n = None
    if n == name: return w
    for c in w.query_tree().children:
        r = find(c, name)
        if r: return r
win = find(root, sys.argv[1])
state = d.intern_atom("_NET_WM_STATE")
atoms = [d.intern_atom("_NET_WM_STATE_MAXIMIZED_VERT"), d.intern_atom("_NET_WM_STATE_MAXIMIZED_HORZ")] if sys.argv[2] == "on" else []
win.change_property(state, Xatom.ATOM, 32, atoms)
d.sync(); print("maximised" if atoms else "restored")
