// Posts a real left click at screen point x,y with CoreGraphics events, bringing every app of the executable's name to the front first
// (a synthetic click to a window that is not key is delivered as an activation click only: the press the button should see is swallowed).
// Usage: click.swift X Y [AppName]
import Cocoa
let a = CommandLine.arguments
let p = CGPoint(x: Double(a[1])!, y: Double(a[2])!)
let app = a.count > 3 ? a[3] : nil
print("accessibility trusted: \(AXIsProcessTrusted())")
if let app {
    let script = NSAppleScript(source: "tell application \"\(app)\" to activate")
    var err: NSDictionary?
    script?.executeAndReturnError(&err)
    usleep(600_000) // let the activation settle
}
func post(_ t: CGEventType) {
    let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
    e?.post(tap: .cghidEventTap)
}
post(.mouseMoved); usleep(400_000)
post(.leftMouseDown); usleep(150_000); post(.leftMouseUp)
print("clicked \(p)")
