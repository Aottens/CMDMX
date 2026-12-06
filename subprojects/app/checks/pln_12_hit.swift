// PLN-12 check for PlanHit (Sources/CMDMX/PlanHit.swift): taps and boxes hit the turned shape, not its upright frame.
// The app has no Swift test target (CLAUDE.md), so this compiles beside the one pure file and asserts:
//   swiftc -o /tmp/pln12 subprojects/app/Sources/CMDMX/PlanHit.swift subprojects/app/checks/pln_12_hit.swift && /tmp/pln12
import CoreGraphics

func check(_ ok: Bool, _ name: String) {
    if !ok { print("FAIL \(name)"); failed = true } else { print("ok   \(name)") }
}
var failed = false

let c = CGPoint(x: 100, y: 100)
let bar = CGSize(width: 80, height: 10)   // an 8-cell bar
let dot = CGSize(width: 20, height: 20)

// Rot turns clockwise on screen, layer space y-up: at 45 the right end goes down.
func pln_12_tap_on_a_turned_bar_hits_the_bar() {
    check(PlanHit.contains(CGPoint(x: 120, y: 80), centre: c, size: bar, rot: 45, round: false), #function)
}
func pln_12_tap_in_an_empty_corner_of_a_turned_bar_misses() {
    // Inside the upright 64×64 frame, off the bar.
    check(!PlanHit.contains(CGPoint(x: 120, y: 120), centre: c, size: bar, rot: 45, round: false), #function)
}
func pln_12_tap_on_a_bar_at_90_hits_below_the_centre() {
    check(PlanHit.contains(CGPoint(x: 100, y: 70), centre: c, size: bar, rot: 90, round: false), #function)
    check(!PlanHit.contains(CGPoint(x: 130, y: 100), centre: c, size: bar, rot: 90, round: false), #function)
}
func pln_12_tap_on_a_round_symbol_is_a_distance_test() {
    check(PlanHit.contains(CGPoint(x: 107, y: 107), centre: c, size: dot, rot: 0, round: true), #function)
    check(!PlanHit.contains(CGPoint(x: 109, y: 109), centre: c, size: dot, rot: 0, round: true), #function)
}
func pln_12_box_over_an_empty_corner_of_a_turned_bar_does_not_touch_it() {
    let box = CGRect(x: 115, y: 115, width: 20, height: 20)
    check(!PlanHit.intersects(box, centre: c, size: bar, rot: 45, round: false), #function)
}
func pln_12_box_over_the_bar_touches_it() {
    let box = CGRect(x: 120, y: 70, width: 10, height: 10)
    check(PlanHit.intersects(box, centre: c, size: bar, rot: 45, round: false), #function)
    let wide = CGRect(x: 0, y: 95, width: 300, height: 2)   // crosses the middle
    check(PlanHit.intersects(wide, centre: c, size: bar, rot: 45, round: false), #function)
}
func pln_12_box_near_a_round_symbols_corner_does_not_touch_it() {
    let box = CGRect(x: 108, y: 108, width: 10, height: 10)
    check(!PlanHit.intersects(box, centre: c, size: dot, rot: 0, round: true), #function)
    let edge = CGRect(x: 105, y: 95, width: 10, height: 10)
    check(PlanHit.intersects(edge, centre: c, size: dot, rot: 0, round: true), #function)
}
func pln_12_unturned_bar_keeps_its_rect() {
    check(PlanHit.contains(CGPoint(x: 139, y: 104), centre: c, size: bar, rot: 0, round: false), #function)
    check(!PlanHit.contains(CGPoint(x: 100, y: 106), centre: c, size: bar, rot: 0, round: false), #function)
    check(PlanHit.intersects(CGRect(x: 139, y: 0, width: 1, height: 200), centre: c, size: bar, rot: 0, round: false), #function)
}

@main enum PLN12 {
    static func main() {
        pln_12_tap_on_a_turned_bar_hits_the_bar()
        pln_12_tap_in_an_empty_corner_of_a_turned_bar_misses()
        pln_12_tap_on_a_bar_at_90_hits_below_the_centre()
        pln_12_tap_on_a_round_symbol_is_a_distance_test()
        pln_12_box_over_an_empty_corner_of_a_turned_bar_does_not_touch_it()
        pln_12_box_over_the_bar_touches_it()
        pln_12_box_near_a_round_symbols_corner_does_not_touch_it()
        pln_12_unturned_bar_keeps_its_rect()
        if failed { exit(1) }
    }
}
