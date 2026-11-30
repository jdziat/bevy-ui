// Presses the accessibility element named NAME in the app APP by walking the app's AX tree (what VoiceOver does) and calling AXPress.
// Usage: axpress.swift APP NAME
import AppKit
import ApplicationServices
let a = CommandLine.arguments
let app = a[1], name = a[2]
guard let running = NSWorkspace.shared.runningApplications.first(where: { $0.localizedName == app && $0.activationPolicy == .regular }) else {
    print("app \(app) not running"); exit(1)
}
print("accessibility trusted: \(AXIsProcessTrusted())")
let appEl = AXUIElementCreateApplication(running.processIdentifier)
func children(_ el: AXUIElement) -> [AXUIElement] {
    var v: CFTypeRef?
    AXUIElementCopyAttributeValue(el, kAXChildrenAttribute as CFString, &v)
    return (v as? [AXUIElement]) ?? []
}
func title(_ el: AXUIElement) -> String? {
    var v: CFTypeRef?
    AXUIElementCopyAttributeValue(el, kAXTitleAttribute as CFString, &v)
    return v as? String
}
var found: AXUIElement?
var queue = children(appEl)
var seen = 0
while let el = queue.first, seen < 4000 {
    seen += 1
    queue.removeFirst()
    if title(el) == name { found = el; break }
    queue.append(contentsOf: children(el))
}
guard let target = found else { print("no element named \(name) after \(seen) nodes"); exit(2) }
let r = AXUIElementPerformAction(target, kAXPressAction as CFString)
print("pressed \(name): \(r == .success ? "ok" : "error \(r.rawValue)")")
