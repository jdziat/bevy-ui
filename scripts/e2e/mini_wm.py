# A minimal window manager for the e2e: it answers the two requests a client makes to its WM that the toolbar relies on,
# _NET_WM_MOVERESIZE (start a move: winit's start_drag_move) and _NET_WM_STATE (maximise / restore: set_maximized).
# Start it after the window is mapped. Usage: mini_wm.py   (runs until killed)
import os, time
LOG = os.environ.get('MINI_WM_LOG')
from Xlib import X, Xatom, display, protocol
d = display.Display(); root = d.screen().root
sw, sh = d.screen().width_in_pixels, d.screen().height_in_pixels
A = lambda n: d.intern_atom(n)
STATE, MOVERESIZE = A("_NET_WM_STATE"), A("_NET_WM_MOVERESIZE")
MAXV, MAXH = A("_NET_WM_STATE_MAXIMIZED_VERT"), A("_NET_WM_STATE_MAXIMIZED_HORZ")
root.change_attributes(event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
d.sync()
saved = {}      # window id -> geometry before maximising
drag = None     # (window, dx, dy)

def notify(win, x, y, w, h):
    ev = protocol.event.ConfigureNotify(window=win, event=win, x=x, y=y, width=w, height=h,
                                        border_width=0, above_sibling=X.NONE, override=False)
    win.send_event(ev, event_mask=X.StructureNotifyMask)

def place(win, x, y, w, h):
    win.configure(x=x, y=y, width=w, height=h); notify(win, x, y, w, h); d.sync()

def geom(win):
    g = win.get_geometry()
    pos = win.translate_coords(root, 0, 0)
    return -pos.x, -pos.y, g.width, g.height

while True:
    while d.pending_events():
        e = d.next_event()
        if LOG: print(e.type, getattr(e, 'client_type', None), getattr(e, 'data', None), flush=True)
        if e.type == X.ConfigureRequest:
            e.window.configure(x=e.x, y=e.y, width=e.width, height=e.height); d.sync()
        elif e.type == X.ClientMessage and e.client_type == STATE:
            action, a1, a2 = e.data[1][0], e.data[1][1], e.data[1][2]
            if MAXV in (a1, a2) or MAXH in (a1, a2):
                on = e.window.id not in saved
                if action == 1: on = True
                if action == 0: on = False
                if on and e.window.id not in saved:
                    saved[e.window.id] = geom(e.window)
                    e.window.change_property(STATE, Xatom.ATOM, 32, [MAXV, MAXH])
                    place(e.window, 0, 0, sw, sh)
                elif not on and e.window.id in saved:
                    e.window.change_property(STATE, Xatom.ATOM, 32, [])
                    place(e.window, *saved.pop(e.window.id))
                d.sync()
        elif e.type == X.ClientMessage and e.client_type == MOVERESIZE:
            x, y, direction = e.data[1][0], e.data[1][1], e.data[1][2]
            if direction == 8:
                wx, wy, _, _ = geom(e.window)
                drag = (e.window, x - wx, y - wy)
    if drag:
        p = root.query_pointer()
        if p.mask & X.Button1Mask:
            win, dx, dy = drag
            _, _, w, h = geom(win)
            place(win, p.root_x - dx, p.root_y - dy, w, h)
        else:
            drag = None
    time.sleep(0.02)
