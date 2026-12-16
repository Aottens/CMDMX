import AppKit
import Combine

// ZON-17: a zone on the Plan: a thin frame with its name, a faint fill of its composite while it outputs, and in Edit
// handles to resize and turn it. Like PlanNode, live pictures reach the layers through a subject (UI-71), never SwiftUI.

/// ZON-26: the three views of the Plan. The canvas works in view coordinates only: (a, b) is where a point lies on the
/// screen, b up. Top draws (x, y), Front (x, z), Side (y, z), the front of the stage on the left.
enum PlanSide: String, CaseIterable {
    case top = "Top", front = "Front", side = "Side"

    func view(x: Double, y: Double, z: Double) -> (a: Double, b: Double) {
        switch self {
        case .top: return (x, y)
        case .front: return (x, z)
        case .side: return (y, z)
        }
    }

    /// The point whose view coordinates are (a, b); the coordinate this view does not show stays as it was.
    func back(a: Double, b: Double, x: Double, y: Double, z: Double) -> (x: Double, y: Double, z: Double) {
        switch self {
        case .top: return (a, b, z)
        case .front: return (a, y, b)
        case .side: return (x, a, b)
        }
    }

    /// The plane a zone drawn in this view stands on.
    var plane: ZonePlane {
        switch self {
        case .top: return .top
        case .front: return .front
        case .side: return .side
        }
    }

    /// A symbol's turn in this view. Top as placed; Front and Side show a fixture from the side, so only which way it
    /// faces counts: a bar's cells run the way they hang (first cell on the left of the one who looks at it).
    func symbolRot(_ rot: Double) -> Double {
        let a = rot * .pi / 180
        switch self {
        case .top: return rot
        case .front: return cos(a) < 0 ? 180 : 0
        case .side: return sin(a) > 0 ? 180 : 0
        }
    }
}

extension ZonePlane {
    /// The view a flat zone of this plane stands in; nil for a volume or a Tilted one.
    var flatSide: PlanSide? {
        switch self {
        case .top: return .top
        case .front: return .front
        case .side: return .side
        default: return nil
        }
    }
}

/// ZON-26: which handles a zone shows in Edit.
enum PlanHandles: Equatable { case all, corners, none }

/// A zone as the canvas draws it, its `rect` in view coordinates (`z` unused). `selected`: its fixture is in the
/// programmer's selection. `outline`: a polygon (metres, relative to the centre) in place of the frame; `picture`: the
/// live fill shows (only where the picture lies in this view).
struct PlanZone: Equatable {
    let id, fixture: Int
    let name: String
    let rect: ZoneRect
    let selected: Bool
    var handles = PlanHandles.all
    var outline: [CGPoint]?
    var picture = true
}

/// ZON-26: what a view shows of a zone, and what an edit in the view means for the zone.
enum PlanZoneMap {
    /// A volume's extent along x (Front) or y (Side) for its turn; Top shows the box itself.
    private static func extent(_ b: ZoneBox, _ side: PlanSide) -> Double {
        let a = b.rot * .pi / 180
        return side == .front ? abs(b.w * cos(a)) + abs(b.d * sin(a)) : abs(b.w * sin(a)) + abs(b.d * cos(a))
    }

    /// The zone as `side` draws it; nil when this view does not show it.
    static func zone(_ z: ZoneInfo, side: PlanSide, selected: Bool) -> PlanZone? {
        let r = z.rect
        func make(_ rect: ZoneRect, _ h: PlanHandles, _ outline: [CGPoint]? = nil, picture: Bool) -> PlanZone {
            PlanZone(id: z.id, fixture: z.fixture, name: z.name, rect: rect, selected: selected, handles: h, outline: outline, picture: picture)
        }
        if let own = z.plane.flatSide {
            guard own == side else { return nil }
            let c = side.view(x: r.x, y: r.y, z: r.z)
            return make(ZoneRect(x: c.a, y: c.b, z: r.z, w: r.w, h: r.h, rot: r.rot), .all, picture: true)
        }
        if z.plane == .volume, let b = z.box {
            if side == .top {
                return make(ZoneRect(x: b.x, y: b.y, z: b.z, w: b.w, h: b.d, rot: b.rot), .all, picture: z.slice == "Top")
            }
            let c = side.view(x: b.x, y: b.y, z: b.z)
            let upright = abs(b.rot.truncatingRemainder(dividingBy: 360)) < 0.05
            return make(ZoneRect(x: c.a, y: c.b, z: 0, w: extent(b, side), h: b.h, rot: 0), .corners,
                        picture: z.slice == side.rawValue && upright)
        }
        if case .tilted = z.plane, let corners = z.corners, corners.count >= 3, corners.allSatisfy({ $0.count >= 3 }) {
            let c = side.view(x: r.x, y: r.y, z: r.z)
            let pts: [CGPoint] = corners.map {
                let v = side.view(x: $0[0], y: $0[1], z: $0[2])
                return CGPoint(x: v.a - c.a, y: v.b - c.b)
            }
            let xs = pts.map(\.x), ys = pts.map(\.y)
            let w = (xs.max() ?? 0) - (xs.min() ?? 0), h = (ys.max() ?? 0) - (ys.min() ?? 0)   // 0 when seen edge-on
            return make(ZoneRect(x: c.a, y: c.b, z: 0, w: Double(w), h: Double(h), rot: 0), .none, pts, picture: false)
        }
        return nil
    }

    /// The zone's change for an edit `v` (view coordinates, rounded) made in `side`: a new rect or a new box.
    static func back(_ z: ZoneInfo, _ v: ZoneRect, side: PlanSide) -> (rect: ZoneRect?, box: ZoneBox?) {
        let r = z.rect
        func mm(_ x: Double) -> Double { (x * 1000).rounded() / 1000 }
        if z.plane == .volume, var b = z.box {
            if side == .top {
                b.x = v.x; b.y = v.y; b.w = v.w; b.d = v.h; b.rot = v.rot
                return (nil, b)
            }
            b.z = v.y; b.h = v.h
            let old = extent(b, side)
            let turn = abs(b.rot.truncatingRemainder(dividingBy: 180))   // 0 or 180: along its own width; 90: along its depth
            let alongW = turn < 0.05 || turn > 179.95, alongD = abs(turn - 90) < 0.05
            let centre = mm(v.x)
            if abs(v.w - old) <= 0.002 {
                if side == .front { b.x = centre } else { b.y = centre }
            } else if alongW || alongD {
                let w = mm(v.w)
                if side == .front { b.x = centre; if alongW { b.w = w } else { b.d = w } }
                else { b.y = centre; if alongW { b.d = w } else { b.w = w } }
            }   // otherwise only the height changed: the centre and the width stay
            return (nil, b)
        }
        // A flat zone on this view's own plane, or a Tilted one: its centre moves in this view, its third coordinate stays.
        let o = side.back(a: v.x, b: v.y, x: r.x, y: r.y, z: r.z)
        if z.plane.flatSide != nil {
            return (ZoneRect(x: o.x, y: o.y, z: o.z, w: v.w, h: v.h, rot: v.rot), nil)
        }
        return (ZoneRect(x: o.x, y: o.y, z: o.z, w: r.w, h: r.h, rot: r.rot), nil)
    }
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
    private struct Built: Equatable {
        var size: CGSize, rot: Double, edit: Bool, name: String, selected: Bool
        var handles: PlanHandles, outline: [CGPoint]?, scale: CGFloat
    }
    private var built: Built?
    private var edit = false
    private var rect: ZoneRect
    /// Where it lies in the view: the centre, the name's frame and the bounds of the turned frame.
    private(set) var centre = CGPoint.zero
    private(set) var labelRect = CGRect.zero
    private(set) var hit = CGRect.zero
    private var size = CGSize.zero
    /// An outline's bounds (points, relative to the centre); zero without one.
    private var bounds = CGRect.zero
    private var last: ZonePreview?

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
        last = p
        CATransaction.begin(); CATransaction.setDisableActions(true)
        if zone.picture, let p, p.intensity > 0, let img = p.composite {
            fill.contents = img; fill.isHidden = false
        } else {
            fill.isHidden = true; fill.contents = nil
        }
        CATransaction.commit()
    }

    func setContentsScale(_ s: CGFloat) { label.contentsScale = s }

    func update(_ z: PlanZone) {
        let showing = zone.picture
        zone = z
        if z.picture != showing { show(last) }   // ZON-26: the picture lies in this view or not
    }

    /// Position for the zone's `rect` at `scale` points per metre with its centre at `centre`; the paths are rebuilt only
    /// when the size, rot, name, selection, Edit or colours change, so a pan only moves the container.
    func place(_ r: ZoneRect, centre c: CGPoint, scale: CGFloat, edit: Bool, colours: PlanColours) {
        rect = r; centre = c; self.edit = edit
        container.position = c
        let s = CGSize(width: CGFloat(r.w) * scale, height: CGFloat(r.h) * scale)
        let key = Built(size: s, rot: r.rot, edit: edit, name: zone.name, selected: zone.selected,
                        handles: zone.handles, outline: zone.outline, scale: scale)
        if built == nil || built! != key || self.colours != colours {
            built = key; self.colours = colours; size = s
            body.transform = CATransform3DMakeRotation(-CGFloat(r.rot) * .pi / 180, 0, 0, 1)
            fill.frame = CGRect(x: -s.width / 2, y: -s.height / 2, width: s.width, height: s.height)
            // ZON-26: a Tilted zone's frame is the polygon its corners make in this view (zero wide or high when seen edge-on).
            if let o = zone.outline, let first = o.first {
                let pts = o.map { CGPoint(x: $0.x * scale, y: $0.y * scale) }
                let path = CGMutablePath()
                path.move(to: pts[0]); for q in pts.dropFirst() { path.addLine(to: q) }
                path.closeSubpath()
                frame.path = path
                bounds = pts.reduce(CGRect(origin: CGPoint(x: first.x * scale, y: first.y * scale), size: .zero)) { $0.union(CGRect(origin: $1, size: .zero)) }
            } else {
                frame.path = CGPath(rect: fill.frame, transform: nil)
                bounds = fill.frame
            }
            frame.strokeColor = zone.selected ? colours.blue : colours.fg3
            frame.lineWidth = zone.selected ? 2 : 1
            // Handles (Edit): four squares and a round knob 18 pt above the middle of the top edge.
            let corners = PlanZoneGeom.corners.map { CGPoint(x: $0.sx * s.width / 2, y: $0.sy * s.height / 2) }
            for (i, k) in knobs.enumerated() {
                k.isHidden = !edit || zone.handles == .none || (i == 4 && zone.handles != .all)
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
            stem.path = line; stem.strokeColor = colours.blue; stem.lineWidth = 1; stem.isHidden = !edit || zone.handles != .all
            // The name sits inside the top-left corner, upright.
            label.string = zone.name
            label.foregroundColor = zone.selected ? colours.blue : colours.fg2
            let w = ceil((zone.name as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: 10, weight: .medium)]).width) + 4
            let lw = min(w, max(s.width - 6, 12)), lh: CGFloat = 13
            let o = PlanZoneGeom.turned(CGPoint(x: bounds.minX, y: bounds.maxY), rot: r.rot)
            label.frame = CGRect(x: o.x + 3, y: o.y - 3 - lh, width: lw, height: lh)
        }
        let a = CGFloat(r.rot) * .pi / 180
        let hw = (abs(size.width * cos(a)) + abs(size.height * sin(a))) / 2, hh = (abs(size.width * sin(a)) + abs(size.height * cos(a))) / 2
        hit = zone.outline == nil ? CGRect(x: c.x - hw, y: c.y - hh, width: 2 * hw, height: 2 * hh) : bounds.offsetBy(dx: c.x, dy: c.y)
        labelRect = label.frame.offsetBy(dx: c.x, dy: c.y)
    }

    /// A handle under `p` (view points); only in Edit.
    func handle(at p: CGPoint) -> Handle? {
        guard edit, zone.handles != .none else { return nil }
        let reach: CGFloat = 8
        let d = PlanZoneGeom.own(CGPoint(x: p.x - centre.x, y: p.y - centre.y), rot: rect.rot)
        if zone.handles == .all, hypot(d.x, d.y - (size.height / 2 + 18)) <= reach { return .turn }
        for (i, c) in PlanZoneGeom.corners.enumerated() where hypot(d.x - c.sx * size.width / 2, d.y - c.sy * size.height / 2) <= reach {
            return .corner(i)
        }
        return nil
    }

    /// Within `reach` pt of the outline (Edit moves the zone by it).
    func nearOutline(_ p: CGPoint, reach: CGFloat = 6) -> Bool {
        if let o = zone.outline, o.count > 1 {
            // A polygon: the distance to its nearest side (a side of no length is its point).
            let q = CGPoint(x: p.x - centre.x, y: p.y - centre.y), sc = built?.scale ?? 1
            return o.indices.contains { i in
                let a = CGPoint(x: o[i].x * sc, y: o[i].y * sc), b = CGPoint(x: o[(i + 1) % o.count].x * sc, y: o[(i + 1) % o.count].y * sc)
                let dx = b.x - a.x, dy = b.y - a.y, l2 = dx * dx + dy * dy
                let t = l2 > 0 ? min(max(((q.x - a.x) * dx + (q.y - a.y) * dy) / l2, 0), 1) : 0
                return hypot(q.x - (a.x + t * dx), q.y - (a.y + t * dy)) <= reach
            }
        }
        let d = PlanZoneGeom.own(CGPoint(x: p.x - centre.x, y: p.y - centre.y), rot: rect.rot)
        return PlanZoneGeom.edgeDistance(d, half: CGSize(width: size.width / 2, height: size.height / 2)) <= reach
    }
}
