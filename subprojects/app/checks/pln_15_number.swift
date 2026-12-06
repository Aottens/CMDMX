// PLN-15, PLN-16, PLN-17 check for PlanSnap.number (Sources/CMDMX/PlanSnap.swift): a typed plan value is a finite number
// or nothing, so `inf`, `nan` or `1e20` never reach `Int(_:)` or JSONSerialization (FIX-17, FIX-18).
//   swiftc -o /tmp/pln15 subprojects/app/Sources/CMDMX/PlanSnap.swift subprojects/app/checks/pln_15_number.swift && /tmp/pln15
import CoreGraphics
import Foundation

func check(_ ok: Bool, _ name: String) {
    if !ok { print("FAIL \(name)"); failed = true } else { print("ok   \(name)") }
}
var failed = false

func pln_15_a_plain_or_comma_number_is_read() {
    check(PlanSnap.number(" 2.5 ") == 2.5 && PlanSnap.number("0,25") == 0.25 && PlanSnap.number("-3") == -3, #function)
}
func pln_15_inf_and_nan_are_refused() {
    check(["inf", "-inf", "infinity", "nan", "NaN"].allSatisfy { PlanSnap.number($0) == nil }, #function)
}
func pln_15_a_huge_number_is_refused() {
    // Above any plan range (PLN-01: ±500 m, PLN-04: columns 1…64), and far above Int.max for 1e20.
    check(PlanSnap.number("1e20") == nil && PlanSnap.number("1000000") == nil, #function)
}
func pln_15_text_and_empty_are_refused() {
    check(PlanSnap.number("") == nil && PlanSnap.number("abc") == nil, #function)
}

@main enum PLN15 {
    static func main() {
        pln_15_a_plain_or_comma_number_is_read()
        pln_15_inf_and_nan_are_refused()
        pln_15_a_huge_number_is_refused()
        pln_15_text_and_empty_are_refused()
        if failed { exit(1) }
    }
}
