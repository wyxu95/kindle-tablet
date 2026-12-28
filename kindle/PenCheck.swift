import AppKit

final class Canvas: NSView {
  override var acceptsFirstResponder: Bool { true }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
  var hovering: NSPoint? { didSet { needsDisplay = true } }
  var inRange = false
  var last: NSPoint?
  var previousWidth: CGFloat = 0
  var lines: [(NSPoint, NSPoint, CGFloat, CGFloat, Bool)] = []
  let scale = NSScreen.screens[0].frame.width / 2648
  var rubber = false
  var contacts = 0
  var peak: Float = 0
  override func draw(_ dirtyRect: NSRect) {
    NSColor.white.setFill()
    dirtyRect.fill()
    for (start, end, w0, w1, erase) in lines {
      (erase ? NSColor.white : NSColor.black).setFill()
      let dx = end.x - start.x
      let dy = end.y - start.y
      let length = hypot(dx, dy)
      if length > 0 {
        func edge(_ p: NSPoint, _ radius: CGFloat) -> NSPoint {
          NSPoint(x: p.x - radius * dy / length, y: p.y + radius * dx / length)
        }
        let path = NSBezierPath()
        path.move(to: edge(start, w0 / 2))
        path.line(to: edge(end, w1 / 2))
        path.line(to: edge(end, -w1 / 2))
        path.line(to: edge(start, -w0 / 2))
        path.close()
        path.fill()
      }
      NSBezierPath(ovalIn: NSRect(x: end.x - w1 / 2, y: end.y - w1 / 2, width: w1, height: w1))
        .fill()
    }
    if let p = hovering {
      let radius: CGFloat = rubber ? 22 : 9
      let ring = NSBezierPath(ovalIn: NSRect(x:p.x-radius,y:p.y-radius,width:2*radius,height:2*radius))
      ring.lineWidth = 2
      NSColor.systemTeal.setStroke()
      ring.stroke()
    }
    let title = "Kindle Tablet   ·   macOS 系统笔输入测试     在中央悬空移动笔尖，再落笔画线。    Esc 退出"
    title.draw(
      at: NSPoint(x: 34, y: bounds.height - 50),
      withAttributes: [
        .font: NSFont.systemFont(ofSize: 19, weight: .medium), .foregroundColor: NSColor.black,
      ])
    let summary = String(
      format: "笔画  %d     峰值压力  %.3f     %@", contacts, peak, rubber ? "橡皮擦" : "笔尖")
    summary.draw(
      at: NSPoint(x: 34, y: 30),
      withAttributes: [
        .font: NSFont.monospacedSystemFont(ofSize: 16, weight: .medium),
        .foregroundColor: NSColor.darkGray,
      ])
  }
  override func keyDown(with e: NSEvent) { if e.keyCode == 53 { NSApp.terminate(nil) } }
  func stroke(_ e: NSEvent) {
    let p = convert(e.locationInWindow, from: nil)
    let pressure = e.pressure
    let isPen = e.subtype == .tabletPoint
    let tilt = isPen ? e.tilt : NSPoint.zero
    if e.type == .leftMouseDown { contacts += 1 }
    peak = max(peak, pressure)
    let raw =
      isPen
      ? (e.cgEvent?.getDoubleValueField(.tabletEventPointPressure) ?? Double(pressure))
      : Double(pressure)
    let width = scale * (rubber ? 64 : 3 + floor((raw * 4095).rounded() / 380))
    print("input", e.type.rawValue, isPen, pressure, tilt.x, tilt.y, rubber, raw, width)
    fflush(stdout)
    lines.append((last ?? p, p, last == nil ? width : previousWidth, width, rubber))
    previousWidth = width
    last = p
    needsDisplay = true
  }
  override func mouseMoved(with e: NSEvent) {
    guard inRange || e.subtype == .tabletPoint else { return }
    let p = convert(e.locationInWindow, from: nil)
    hovering = p
    print("hover", p.x, p.y, e.pressure, e.subtype == .tabletPoint)
    fflush(stdout)
  }
  override func mouseDown(with e: NSEvent) {
    hovering = nil
    last = nil
    stroke(e)
  }
  override func mouseDragged(with e: NSEvent) { stroke(e) }
  override func mouseUp(with e: NSEvent) {
    last = nil
    print("up", e.pressure)
    fflush(stdout)
  }
}
let app = NSApplication.shared
app.setActivationPolicy(.regular)
NSEvent.isMouseCoalescingEnabled = false
let bounds = NSScreen.screens[0].visibleFrame.insetBy(dx: 22, dy: 22)
let window = NSWindow(
  contentRect: bounds, styleMask: [.titled, .closable], backing: .buffered, defer: false)
window.title = "Kindle Tablet – AppKit 验证"
let canvas = Canvas(frame: NSRect(origin: .zero, size: bounds.size))
window.contentView = canvas
window.acceptsMouseMovedEvents = true
window.isReleasedWhenClosed = false
NotificationCenter.default.addObserver(
  forName: NSWindow.willCloseNotification, object: window, queue: .main
) { _ in NSApp.terminate(nil) }
let monitor = NSEvent.addLocalMonitorForEvents(matching: .tabletProximity) { e in
  print("proximity", e.isEnteringProximity, e.pointingDeviceType.rawValue, e.deviceID)
  fflush(stdout)
  canvas.inRange = e.isEnteringProximity
  if !canvas.inRange { canvas.hovering = nil }
  canvas.rubber = e.isEnteringProximity && e.pointingDeviceType == .eraser
  return e
}
window.center()
window.setFrameOrigin(bounds.origin)
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(canvas)
app.activate(ignoringOtherApps: true)
Timer.scheduledTimer(withTimeInterval: 100, repeats: false) { _ in NSApp.terminate(nil) }
app.run()
