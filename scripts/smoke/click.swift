// Posts a real left click at screen point x,y with CoreGraphics events and prints what the window server saw: the cursor position, the
// frontmost app, and the window under the point (its owner). A synthetic click to a window that is not frontmost is an activation
// click only: the button under the cursor never sees the press.
// Usage: click.swift X Y [AppName]
import AppKit
import CoreGraphics
let a = CommandLine.arguments
let x = Double(a[1])!, y = Double(a[2])!
let p = CGPoint(x: x, y: y)
print("accessibility trusted: \(AXIsProcessTrusted())")
if a.count > 3, let running = NSWorkspace.shared.runningApplications.first(where: { $0.localizedName == a[3] && $0.activationPolicy == .regular }) {
    running.activate(options: [.activateAllWindows])
    usleep(800_000)
    print("activated \(running.localizedName ?? a[3]) pid \(running.processIdentifier); frontmost now \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?")")
}
func post(_ t: CGEventType) {
    let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
    e?.post(tap: .cghidEventTap)
}
post(.mouseMoved); usleep(400_000)
for click in 1...2 {
    if let down = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: p, mouseButton: .left) {
        down.setIntegerValueField(.mouseEventClickState, value: Int64(click))
        down.post(tap: .cghidEventTap)
        usleep(150_000)
        CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
    }
    usleep(600_000)
}
print("cursor now \(CGEvent(source: nil)!.location); frontmost \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?")")
if let info = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] {
    let hits = info.filter { w in
        guard let b = w[kCGWindowBounds as String] as? [String: CGFloat] else { return false }
        return x >= b["X"]! && x <= b["X"]! + b["Width"]! && y >= b["Y"]! && y <= b["Y"]! + b["Height"]!
    }
    print("windows at the point:", hits.compactMap { $0[kCGWindowOwnerName as String] as? String })
}
print("clicked \(p)")
