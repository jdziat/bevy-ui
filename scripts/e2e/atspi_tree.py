# Reads the running app's accessibility tree over AT-SPI (what Orca reads) and prints "role|name" for every named node.
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
Atspi.init()
def walk(n, depth=0):
    if depth > 8:
        return
    try:
        # The role's stable identifier (`push-button`), not its display word: that varies between AT-SPI versions ("push button" or "button").
        role, name = n.get_role().value_nick.replace("-", " "), n.get_name()
        # Newer AT-SPI says "button" where older says "push button": the same role, so one word for both.
        role = "button" if role in ("push button", "button") else role
    except Exception:
        return
    if name:
        print(f"{role}|{name}")
    for i in range(n.get_child_count()):
        try:
            walk(n.get_child_at_index(i), depth + 1)
        except Exception:
            pass
walk(Atspi.get_desktop(0))
