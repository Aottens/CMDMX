import AppKit
import Combine

// ZON-17: a zone on the Plan: a thin frame with its name, a faint fill of its composite while it outputs, and in Edit
// handles to resize and turn it. Like PlanNode, live pictures reach the layers through a subject (UI-71), never SwiftUI.

/// A zone as the canvas draws it. `selected`: its fixture is in the programmer's selection.
struct PlanZone: Equatable {
    let id, fixture: Int
    let name: String
    let rect: ZoneRect
    let selected: Bool
}

/// The turned frame of a zone. The layer space is y-up and `rot` is degrees clockwise seen from above, as for symbols.
enum PlanZoneGeom {
    /// A vector in the zone's own frame, as it lies in the plan.
    static func turned(_ v: CGPoint, rot: Double) -> CGPoint {
        let a = CGFloat(rot) * .pi / 180
        return CGPoint(x: v.x * cos(a) + v.y * sin(a), y: -v.x * sin(a) + v.y * cos(a))
    }
    /// The inverse: a vector in the plan, in the zone's own frame.
    static func own(_ v: CGPoint, rot: Double) -> CGPoint { turned(v, rot: -rot) }

    /// How far `local` (the zone's own frame, centred) is from the outline of a `half`-sized rectangle.
    static func edgeDistance(_ local: CGPoint, half: CGSize) -> CGFloat {
        let ax = abs(local.x), ay = abs(local.y)
        if ax <= half.width && ay <= half.height { return min(half.width - ax, half.height - ay) }
        return hypot(max(ax - half.width, 0), max(ay - half.height, 0))
    }

    /// The corners, in `Handle.corner` order, as signs of the own frame.
    static let corners: [(sx: CGFloat, sy: CGFloat)] = [(-1, -1), (1, -1), (1, 1), (-1, 1)]

    /// ZON-17: the rect after dragging corner `corner` to `m` (metres); the opposite corner stays, in the zone's own frame.
    static func resized(_ r: ZoneRect, corner: Int, to m: CGPoint, minSide: Double = 0.1) -> ZoneRect {
        guard corners.indices.contains(corner) else { return r }
        let (sx, sy) = corners[corner]
        let q = own(CGPoint(x: m.x - r.x, y: m.y - r.y), rot: r.rot)
        let opp = CGPoint(x: -sx * r.w / 2, y: -sy * r.h / 2)
        let w = max(Double(sx * (q.x - opp.x)), minSide), h = max(Double(sy * (q.y - opp.y)), minSide)
        let mid = turned(CGPoint(x: opp.x + sx * w / 2, y: opp.y + sy * h / 2), rot: r.rot)
        return ZoneRect(x: r.x + Double(mid.x), y: r.y + Double(mid.y), z: r.z, w: w, h: h, rot: r.rot)
    }

    /// Rounded to what goes on the wire: 1 mm and 0.1 degree.
    static func rounded(_ r: ZoneRect) -> ZoneRect {
        func mm(_ v: Double) -> Double { (v * 1000).rounded() / 1000 }
        return ZoneRect(x: mm(r.x), y: mm(r.y), z: r.z, w: mm(r.w), h: mm(r.h), rot: (r.rot * 10).rounded() / 10)
    }
}

final class PlanZoneNode {
    enum Handle: Equatable { case corner(Int), turn }

    private(set) var zone: PlanZone
    let container = CALayer()
    private let body = CALayer()   // turned by rot; the label stays upright beside it
    private let fill = CALayer()
    private let frame = CAShapeLayer()
    private let stem = CAShapeLayer()
    private let knobs: [CAShapeLayer] = (0..<5).map { _ in CAShapeLayer() }   // four corners, then the turn knob
    private let label = CATextLayer()
    private var sub: AnyCancellable?
    private var colours: PlanColours?
    private var built: (size: CGSize, rot: Double, edit: Bool, name: String, selected: Bool)?
    private var edit = false
    private var rect: ZoneRect
    /// Where it lies in the view: the centre, the name's frame and the bounds of the turned frame.
    private(set) var centre = CGPoint.zero
    private(set) var labelRect = CGRect.zero
    private(set) var hit = CGRect.zero
    private var size = CGSize.zero

    init(_ zone: PlanZone, preview: CurrentValueSubject<ZonePreview?, Never>, scale: CGFloat) {
        self.zone = zone
        rect = zone.rect
        fill.contentsGravity = .resize
        fill.magnificationFilter = .linear
        fill.opacity = 0.35
        fill.isHidden = true
        frame.fillColor = nil
        stem.fillColor = nil
        label.fontSize = 10
        label.font = NSFont.systemFont(ofSize: 10, weight: .medium)
        label.contentsScale = scale
        label.truncationMode = .end
        body.addSublayer(fill); body.addSublayer(frame); body.addSublayer(stem)
        for k in knobs { body.addSublayer(k) }
        container.addSublayer(body)
        container.addSublayer(label)
        sub = preview.sink { [weak self] p in self?.show(p) }
    }

    /// UI-71: the composite straight onto the fill layer.
    private func show(_ p: ZonePreview?) {
        CATransaction.begin(); CATransaction.setDisableActions(true)
        if let p, p.intensity > 0, let img = p.composite {
            fill.contents = img; fill.isHidden = false
        } else {
            fill.isHidden = true; fill.contents = nil
        }
        CATransaction.commit()
    }

    func setContentsScale(_ s: CGFloat) { label.contentsScale = s }

    func update(_ z: PlanZone) { zone = z }

    /// Position for the zone's `rect` at `scale` points per metre with its centre at `centre`; the paths are rebuilt only
    /// when the size, rot, name, selection, Edit or colours change, so a pan only moves the container.
    func place(_ r: ZoneRect, centre c: CGPoint, scale: CGFloat, edit: Bool, colours: PlanColours) {
        rect = r; centre = c; self.edit = edit
        container.position = c
        let s = CGSize(width: CGFloat(r.w) * scale, height: CGFloat(r.h) * scale)
        let key = (size: s, rot: r.rot, edit: edit, name: zone.name, selected: zone.selected)
        if built == nil || built! != key || self.colours != colours {
            built = key; self.colours = colours; size = s
            body.transform = CATransform3DMakeRotation(-CGFloat(r.rot) * .pi / 180, 0, 0, 1)
            fill.frame = CGRect(x: -s.width / 2, y: -s.height / 2, width: s.width, height: s.height)
            frame.path = CGPath(rect: fill.frame, transform: nil)
            frame.strokeColor = zone.selected ? colours.blue : colours.fg3
            frame.lineWidth = zone.selected ? 2 : 1
            // Handles (Edit): four squares and a round knob 18 pt above the middle of the top edge.
            let corners = PlanZoneGeom.corners.map { CGPoint(x: $0.sx * s.width / 2, y: $0.sy * s.height / 2) }
            for (i, k) in knobs.enumerated() {
                k.isHidden = !edit
                k.fillColor = colours.bg; k.strokeColor = colours.blue; k.lineWidth = 1.5
                if i < 4 {
                    k.path = CGPath(rect: CGRect(x: -4, y: -4, width: 8, height: 8), transform: nil)
                    k.position = corners[i]
                } else {
                    k.path = CGPath(ellipseIn: CGRect(x: -5, y: -5, width: 10, height: 10), transform: nil)
                    k.position = CGPoint(x: 0, y: s.height / 2 + 18)
                }
            }
            let line = CGMutablePath()
            line.move(to: CGPoint(x: 0, y: s.height / 2)); line.addLine(to: CGPoint(x: 0, y: s.height / 2 + 13))
            stem.path = line; stem.strokeColor = colours.blue; stem.lineWidth = 1; stem.isHidden = !edit
            // The name sits inside the top-left corner, upright.
            label.string = zone.name
            label.foregroundColor = zone.selected ? colours.blue : colours.fg2
            let w = ceil((zone.name as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: 10, weight: .medium)]).width) + 4
            let lw = min(w, max(s.width - 6, 12)), lh: CGFloat = 13
            let o = PlanZoneGeom.turned(CGPoint(x: -s.width / 2, y: s.height / 2), rot: r.rot)
            label.frame = CGRect(x: o.x + 3, y: o.y - 3 - lh, width: lw, height: lh)
        }
        let a = CGFloat(r.rot) * .pi / 180
        let hw = (abs(size.width * cos(a)) + abs(size.height * sin(a))) / 2, hh = (abs(size.width * sin(a)) + abs(size.height * cos(a))) / 2
        hit = CGRect(x: c.x - hw, y: c.y - hh, width: 2 * hw, height: 2 * hh)
        labelRect = label.frame.offsetBy(dx: c.x, dy: c.y)
    }

    /// A handle under `p` (view points); only in Edit.
    func handle(at p: CGPoint) -> Handle? {
        guard edit else { return nil }
        let reach: CGFloat = 8
        let d = PlanZoneGeom.own(CGPoint(x: p.x - centre.x, y: p.y - centre.y), rot: rect.rot)
        if hypot(d.x, d.y - (size.height / 2 + 18)) <= reach { return .turn }
        for (i, c) in PlanZoneGeom.corners.enumerated() where hypot(d.x - c.sx * size.width / 2, d.y - c.sy * size.height / 2) <= reach {
            return .corner(i)
        }
        return nil
    }

    /// Within `reach` pt of the outline (Edit moves the zone by it).
    func nearOutline(_ p: CGPoint, reach: CGFloat = 6) -> Bool {
        let d = PlanZoneGeom.own(CGPoint(x: p.x - centre.x, y: p.y - centre.y), rot: rect.rot)
        return PlanZoneGeom.edgeDistance(d, half: CGSize(width: size.width / 2, height: size.height / 2)) <= reach
    }
}
