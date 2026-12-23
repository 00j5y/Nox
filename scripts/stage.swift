// CI photo helper. Sets the wallpaper of a disposable desktop and moves the pointer.
import AppKit
let args = CommandLine.arguments
guard let screen = NSScreen.screens.first else { exit(1) }
func glide(_ x: Double, _ y: Double) {
    let p = CGPoint(x: x, y: y)
    CGWarpMouseCursorPosition(p)
    CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: p,
            mouseButton: .left)?.post(tap: .cghidEventTap)
    usleep(12_000)
}
let mid = screen.frame.width / 2
switch args.dropFirst().first {
case "wallpaper":
    try NSWorkspace.shared.setDesktopImageURL(URL(fileURLWithPath: args[2]), for: screen)
case "hover":
    for i in 0...30 { glide(mid + 90 - Double(i) * 3, 90 - Double(i) * 2.8) }
case "click":
    let p = CGPoint(x: mid + Double(args[2])!, y: Double(args[3])!)
    glide(p.x, p.y)
    for kind in [CGEventType.leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: p,
                mouseButton: .left)?.post(tap: .cghidEventTap)
        usleep(60_000)
    }
case "motion":
    print("reduce motion", NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
case "leave": glide(mid, 500)
default: exit(2)
}
