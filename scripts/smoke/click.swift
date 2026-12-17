// Activates the process PID, finds its on-screen window's logical origin via CGWindowList, and posts a single left click
// at (window.x + DX, window.y + DY) using CoreGraphics events. Works identically on 1x CI displays and 2x Retina displays.
// Usage: click.swift PID DX DY
import AppKit
import CoreGraphics

guard CommandLine.arguments.count == 4,
      let pid = Int32(CommandLine.arguments[1]),
      let dx = Double(CommandLine.arguments[2]),
      let dy = Double(CommandLine.arguments[3])
else {
    fputs("usage: click.swift PID DX DY\n", stderr)
    exit(2)
}

print("accessibility trusted: \(AXIsProcessTrusted())")
guard let running = NSRunningApplication(processIdentifier: pid) else {
    fputs("no running app with pid \(pid)\n", stderr)
    exit(1)
}
running.activate(options: [.activateAllWindows])
usleep(500_000)

guard let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]],
      let win = list.first(where: {
          ($0[kCGWindowOwnerPID as String] as? Int32) == pid
              && (($0[kCGWindowLayer as String] as? Int) ?? -1) == 0
      }),
      let bounds = win[kCGWindowBounds as String] as? [String: Double],
      let wx = bounds["X"],
      let wy = bounds["Y"]
else {
    fputs("no on-screen window for pid \(pid)\n", stderr)
    exit(1)
}

let p = CGPoint(x: wx + dx, y: wy + dy)
func post(_ t: CGEventType) {
    let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
    e?.post(tap: .cghidEventTap)
}
post(.mouseMoved); usleep(300_000)
post(.leftMouseDown); usleep(120_000); post(.leftMouseUp)
usleep(300_000)
print("window (\(wx), \(wy)); frontmost \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?"); clicked \(p)")
