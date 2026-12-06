// PLN-13 check for PlanSnap (Sources/CMDMX/PlanSnap.swift): a drag snaps only the symbol held; the others move by the
// same amount, so an arrangement keeps its shape. The app has no Swift test target (CLAUDE.md):
//   swiftc -o /tmp/pln13 subprojects/app/Sources/CMDMX/PlanSnap.swift subprojects/app/checks/pln_13_snap.swift && /tmp/pln13
import CoreGraphics
import Foundation

func check(_ ok: Bool, _ name: String) {
    if !ok { print("FAIL \(name)"); failed = true } else { print("ok   \(name)") }
}
var failed = false

func near(_ a: CGPoint, _ x: CGFloat, _ y: CGFloat) -> Bool { abs(a.x - x) < 1e-9 && abs(a.y - y) < 1e-9 }

func pln_13_held_symbol_lands_on_the_grid() {
    // Held at (0.3, 0.1), dropped where (1.12, 0.74) would be: the grid of 0.5 takes it to (1.0, 0.5).
    let o = PlanSnap.offset(held: CGPoint(x: 0.3, y: 0.1), drop: CGPoint(x: 1.12, y: 0.74), grid: 0.5, snap: true)
    check(near(o, 0.7, 0.4), #function)
}
func pln_13_command_held_does_not_snap() {
    let o = PlanSnap.offset(held: CGPoint(x: 0.3, y: 0.1), drop: CGPoint(x: 1.12, y: 0.74), grid: 0.5, snap: false)
    check(near(o, 0.82, 0.64), #function)
}
func pln_13_snap_rounds_to_the_nearest_line_below_zero_too() {
    let o = PlanSnap.offset(held: .zero, drop: CGPoint(x: -0.26, y: -0.74), grid: 0.5, snap: true)
    check(near(o, -0.5, -0.5), #function)
}
func pln_13_the_others_keep_their_distance_to_the_held_one() {
    // A row 1 m apart, held by its first fixture: after the drop the second is still 1 m to the right.
    let held = CGPoint(x: 0.3, y: 0.1), other = CGPoint(x: 1.3, y: 0.1)
    let o = PlanSnap.offset(held: held, drop: CGPoint(x: 1.12, y: 0.74), grid: 0.5, snap: true)
    let a = PlanSnap.place(held, by: o), b = PlanSnap.place(other, by: o)
    check(near(a, 1.0, 0.5) && near(b, 2.0, 0.5), #function)
}
func pln_13_places_are_rounded_to_a_millimetre() {
    // 0.1 * 7 is 0.7000000000000001 in floating point: the place sent is 0.7.
    let o = PlanSnap.offset(held: .zero, drop: CGPoint(x: 0.69, y: 0.71), grid: 0.1, snap: true)
    let p = PlanSnap.place(.zero, by: o)
    check(p.x == 0.7 && p.y == 0.7, #function)
    let q = PlanSnap.place(CGPoint(x: 0.12345, y: -0.98765), by: .zero)
    check(q.x == 0.123 && q.y == -0.988, #function)
}

@main enum PLN13 {
    static func main() {
        pln_13_held_symbol_lands_on_the_grid()
        pln_13_command_held_does_not_snap()
        pln_13_snap_rounds_to_the_nearest_line_below_zero_too()
        pln_13_the_others_keep_their_distance_to_the_held_one()
        pln_13_places_are_rounded_to_a_millimetre()
        if failed { exit(1) }
    }
}
