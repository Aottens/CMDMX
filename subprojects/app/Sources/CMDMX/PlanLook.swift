import CoreGraphics
import Foundation

/// PLN-19: the kind the engine derives from a fixture's profile.
enum PlanKind: String { case mover, bar, wash, dimmer, other }

/// PLN-20..24: the plan's look as pure numbers (symbol size, colour, marks' box, Fit). Layer space is y-up, rot clockwise.
enum PlanLook {
    /// Fit's margin on each side, in pt (PLN-24).
    static let margin: CGFloat = 24
    static let badgeSize: CGFloat = 14, dotSize: CGFloat = 8, ring: CGFloat = 4

    /// PLN-20: 0.4 m across (a bar: 0.25 m deep, 0.25 m per cell), the across size kept between 22 and 72 pt.
    static func size(kind: PlanKind, cells: Int, scale: CGFloat) -> CGSize {
        let across = min(max((kind == .bar ? 0.25 : 0.4) * scale, 22), 72)
        return kind == .bar ? CGSize(width: across * CGFloat(max(cells, 1)), height: across) : CGSize(width: across, height: across)
    }

    /// PLN-22: the colour at its intensity; nil at 0 % (the plan's background shows). No colour = white.
    static func fill(_ rgb: [Double]?, i: Double) -> [Double]? {
        guard i > 0 else { return nil }
        return (rgb ?? [1, 1, 1]).map { $0 * i }
    }

    /// PLN-22: at 0 % the colour at full; above, a lighter tint of the fill.
    static func rim(_ rgb: [Double]?, i: Double) -> [Double] {
        guard let f = fill(rgb, i: i) else { return rgb ?? [1, 1, 1] }
        return f.map { $0 + (1 - $0) * 0.45 }
    }

    /// PLN-23: the number's font size: always drawn inside the symbol, 0.36 of its across size (8 to 20 pt), and never
    /// wider than 85 % of it (a monospaced digit is about 0.6 of the font size wide).
    static func numberFont(_ size: CGSize, digits: Int) -> CGFloat {
        let across = min(size.width, size.height)
        return min(min(max(0.36 * across, 8), 20), 0.85 * across / (0.6 * CGFloat(max(digits, 1))))
    }

    /// PLN-23: dark text on a bright fill, light on a dark one (relative luminance).
    static func darkText(_ rgb: [Double]) -> Bool {
        guard rgb.count == 3 else { return false }
        return 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2] > 0.5
    }

    /// The turned symbol's half sizes.
    private static func half(_ size: CGSize, _ rot: Double) -> (w: CGFloat, h: CGFloat) {
        let a = CGFloat(rot) * .pi / 180
        return ((abs(size.width * cos(a)) + abs(size.height * sin(a))) / 2, (abs(size.width * sin(a)) + abs(size.height * cos(a))) / 2)
    }

    /// The selection-order badge: top-right of the rim.
    static func badge(size: CGSize, rot: Double) -> CGRect {
        let h = half(size, rot)
        return CGRect(x: 0.75 * h.w - badgeSize / 2, y: 0.75 * h.h - badgeSize / 2, width: badgeSize, height: badgeSize)
    }

    /// The in-programmer dot: top-left of the rim.
    static func dot(size: CGSize, rot: Double) -> CGRect {
        let h = half(size, rot)
        return CGRect(x: -0.75 * h.w - dotSize / 2, y: 0.75 * h.h - dotSize / 2, width: dotSize, height: dotSize)
    }

    /// PLN-23: everything a symbol draws, around its centre: the symbol with its selection ring, the badge and the dot.
    static func box(size: CGSize, rot: Double) -> CGRect {
        let h = half(size, rot)
        return CGRect(x: -h.w, y: -h.h, width: 2 * h.w, height: 2 * h.h).insetBy(dx: -ring, dy: -ring)
            .union(badge(size: size, rot: rot)).union(dot(size: size, rot: rot))
    }

    /// PLN-24: the largest scale (5…1000 pt/m) at which every box fits the view inset by the margin, and the plan point
    /// (metres) at the view's middle. All at one spot: 60 pt/m. nil with nothing or no room.
    static func fit(_ items: [(x: Double, y: Double, kind: PlanKind, cells: Int, rot: Double)], view: CGSize)
        -> (scale: CGFloat, centre: CGPoint)? {
        guard let f = items.first, view.width > 0, view.height > 0 else { return nil }
        func extent(_ s: CGFloat) -> CGRect {
            items.reduce(CGRect.null) { r, it in
                let b = box(size: size(kind: it.kind, cells: it.cells, scale: s), rot: it.rot)
                return r.union(b.offsetBy(dx: CGFloat(it.x) * s, dy: CGFloat(it.y) * s))
            }
        }
        func fits(_ s: CGFloat) -> Bool {
            let e = extent(s)
            return e.width <= view.width - 2 * margin && e.height <= view.height - 2 * margin
        }
        var s: CGFloat = 60
        if !items.allSatisfy({ $0.x == f.x && $0.y == f.y }) {
            if fits(1000) { s = 1000 } else if !fits(5) { s = 5 } else {
                var lo: CGFloat = 5, hi: CGFloat = 1000
                for _ in 0..<40 { let m = (lo + hi) / 2; if fits(m) { lo = m } else { hi = m } }
                s = lo
            }
        }
        let e = extent(s)
        return (s, CGPoint(x: e.midX / s, y: e.midY / s))
    }
}
