import CoreGraphics
import Foundation

// PLN-13: where a drag lands. Only the symbol held snaps; the others move by the same offset, so an arrangement keeps its shape.
enum PlanSnap {
    /// The move (metres) that takes `held` to `drop`, `drop` first rounded to the nearest grid line when `snap`.
    static func offset(held: CGPoint, drop: CGPoint, grid: Double, snap: Bool) -> CGPoint {
        func line(_ v: CGFloat) -> CGFloat {
            guard snap, grid > 0 else { return v }
            let g = CGFloat(grid)
            return (v / g).rounded() * g
        }
        return CGPoint(x: line(drop.x) - held.x, y: line(drop.y) - held.y)
    }

    /// A typed number: comma or point, finite and below 1e6 (a NaN or ∞ would crash the JSON encoder). FIX-17, FIX-18.
    static func number(_ text: String) -> Double? {
        let t = text.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")
        guard let v = Double(t), v.isFinite, abs(v) < 1e6 else { return nil }
        return v
    }

    /// `p` moved by `offset`, each coordinate rounded to 1 mm (what goes on the wire).
    static func place(_ p: CGPoint, by offset: CGPoint) -> CGPoint {
        CGPoint(x: ((p.x + offset.x) * 1000).rounded() / 1000, y: ((p.y + offset.y) * 1000).rounded() / 1000)
    }
}
