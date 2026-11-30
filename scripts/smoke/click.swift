// Posts a real left click at screen point x,y with CoreGraphics events, at both tap points (hid and session), after bringing the named
// app to the front. A synthetic click on a window that is not frontmost is an activation click only, so the app is activated first and
// the frontmost app afterwards is printed as evidence.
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
    print("frontmost after activate: \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?")")
}
func post(_ t: CGEventType, _ tap: CGEventTapLocation) {
    let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
    e?.post(tap: tap)
}
post(.mouseMoved, .cghidEventTap); usleep(400_000)
post(.leftMouseDown, .cghidEventTap); usleep(150_000); post(.leftMouseUp, .cghidEventTap)
usleep(400_000)
post(.leftMouseDown, .cgSessionEventTap); usleep(150_000); post(.leftMouseUp, .cgSessionEventTap)
usleep(400_000)
print("cursor now \(CGEvent(source: nil)!.location); frontmost \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?")")
print("clicked \(p)")
