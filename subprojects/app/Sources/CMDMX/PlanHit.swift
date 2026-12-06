import CoreGraphics
import Foundation

/// PLN-12: hit tests against the turned symbol body, not its upright bounding box.
enum PlanHit {
    /// Offset d from the centre, turned into body space (clockwise rot on screen, y-up layer space).
    private static func local(_ d: CGPoint, _ rot: Double) -> CGPoint {
        let a = CGFloat(rot) * .pi / 180
        let c: CGFloat = cos(a), s: CGFloat = sin(a)
        return CGPoint(x: d.x * c - d.y * s, y: d.x * s + d.y * c)
    }

    /// Is p on the body: a w×h rect (or a circle of diameter w when round) centred at `centre`, turned by `rot` degrees?
    static func contains(_ p: CGPoint, centre: CGPoint, size: CGSize, rot: Double, round: Bool) -> Bool {
        let q = local(CGPoint(x: p.x - centre.x, y: p.y - centre.y), rot)
        if round { return q.x * q.x + q.y * q.y <= size.width * size.width / 4 }
        return abs(q.x) <= size.width / 2 && abs(q.y) <= size.height / 2
    }

    /// Does the axis-aligned `box` touch that body? Separating axes for the rect, closest point for the circle.
    static func intersects(_ box: CGRect, centre: CGPoint, size: CGSize, rot: Double, round: Bool) -> Bool {
        let d = CGPoint(x: box.midX - centre.x, y: box.midY - centre.y)
        let bx: CGFloat = box.width / 2, by: CGFloat = box.height / 2
        if round {
            let dx: CGFloat = max(abs(d.x) - bx, 0), dy: CGFloat = max(abs(d.y) - by, 0)
            return dx * dx + dy * dy <= size.width * size.width / 4
        }
        let a = CGFloat(rot) * .pi / 180
        let c: CGFloat = abs(cos(a)), s: CGFloat = abs(sin(a))
        let hw: CGFloat = size.width / 2, hh: CGFloat = size.height / 2
        // Screen axes: the body's extent there.
        if abs(d.x) > bx + hw * c + hh * s || abs(d.y) > by + hw * s + hh * c { return false }
        // Body axes: the box's extent there.
        let q = local(d, rot)
        return abs(q.x) <= hw + bx * c + by * s && abs(q.y) <= hh + bx * s + by * c
    }
}
