// Posts a real left click at screen point x,y with CoreGraphics events, at the session tap (delivered to whatever is under the cursor
// once the window server routes it), and says whether this process is trusted for accessibility.
import Cocoa
let a = CommandLine.arguments
let p = CGPoint(x: Double(a[1])!, y: Double(a[2])!)
print("accessibility trusted: \(AXIsProcessTrusted())")
func post(_ t: CGEventType, _ tap: CGEventTapLocation) {
    let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
    e?.post(tap: tap)
}
post(.mouseMoved, .cghidEventTap); usleep(400_000)
post(.leftMouseDown, .cgSessionEventTap); usleep(250_000)
post(.leftMouseUp, .cgSessionEventTap)
usleep(200_000)
post(.leftMouseDown, .cgSessionEventTap); usleep(250_000)
post(.leftMouseUp, .cgSessionEventTap)
print("clicked \(p) (two presses at the session tap)")
