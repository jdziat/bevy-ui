// Posts a real left click at screen point x,y with CoreGraphics events (what cliclick does), and says whether this process is trusted for
// accessibility, the permission macOS needs before it delivers synthetic input to other apps.
import Cocoa
let a = CommandLine.arguments
let p = CGPoint(x: Double(a[1])!, y: Double(a[2])!)
print("accessibility trusted: \(AXIsProcessTrusted())")
func post(_ t: CGEventType) {
    let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
    e?.post(tap: .cghidEventTap)
}
post(.mouseMoved); usleep(400_000)
post(.leftMouseDown); usleep(120_000); post(.leftMouseUp)
print("clicked \(p)")
