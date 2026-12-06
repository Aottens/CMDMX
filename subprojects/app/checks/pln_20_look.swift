// PLN-20, PLN-22, PLN-23, PLN-24 check for PlanLook (Sources/CMDMX/PlanLook.swift): symbol sizes that grow with the zoom,
// colour that stays visible at 0 %, the number always inside the symbol, and a Fit that cuts nothing off.
// The app has no Swift test target (CLAUDE.md), so this compiles beside the one pure file and asserts:
//   swiftc -o /tmp/pln20 subprojects/app/Sources/CMDMX/PlanLook.swift subprojects/app/checks/pln_20_look.swift && /tmp/pln20
import CoreGraphics
import Foundation

func check(_ ok: Bool, _ name: String) {
    if !ok { print("FAIL \(name)"); failed = true } else { print("ok   \(name)") }
}
var failed = false

func near(_ a: CGFloat, _ b: CGFloat, _ eps: CGFloat = 1e-6) -> Bool { abs(a - b) < eps }

// MARK: PLN-20 size

func pln_20_a_round_or_square_symbol_is_0_4_m_across() {
    for kind in [PlanKind.mover, .wash, .dimmer, .other] {
        let s = PlanLook.size(kind: kind, cells: 0, scale: 100)
        check(near(s.width, 40) && near(s.height, 40), "\(#function) \(kind)")
    }
}
func pln_20_the_across_size_stays_between_22_and_72_pt() {
    check(near(PlanLook.size(kind: .wash, cells: 0, scale: 10).width, 22), #function + " far")
    check(near(PlanLook.size(kind: .wash, cells: 0, scale: 1000).width, 72), #function + " near")
}
func pln_20_a_bar_is_0_25_m_deep_and_0_25_m_per_cell() {
    let s = PlanLook.size(kind: .bar, cells: 8, scale: 120)
    check(near(s.width, 240) && near(s.height, 30), #function)
}
func pln_20_a_bar_length_scales_with_its_clamped_depth() {
    let far = PlanLook.size(kind: .bar, cells: 8, scale: 10)   // depth 2.5 pt → 22 pt
    check(near(far.height, 22) && near(far.width, 176), #function + " far")
    let near_ = PlanLook.size(kind: .bar, cells: 4, scale: 1000)   // depth 250 pt → 72 pt
    check(near(near_.height, 72) && near(near_.width, 288), #function + " near")
}
func pln_20_zooming_in_makes_symbols_bigger() {
    check(PlanLook.size(kind: .dimmer, cells: 0, scale: 80).width > PlanLook.size(kind: .dimmer, cells: 0, scale: 60).width,
          #function)
}
func pln_20_a_fixture_with_cells_that_is_not_a_bar_is_round_or_square() {
    // A mover with cells (PLN-19 puts mover first) keeps the mover's 0.4 m.
    let s = PlanLook.size(kind: .mover, cells: 3, scale: 100)
    check(near(s.width, 40) && near(s.height, 40), #function)
}

// MARK: PLN-22 colour

func pln_22_at_0_percent_there_is_no_fill_and_the_rim_has_the_colour_at_full() {
    check(PlanLook.fill([1, 0, 0], i: 0) == nil, #function + " fill")
    check(PlanLook.rim([1, 0, 0], i: 0) == [1, 0, 0], #function + " rim")
}
func pln_22_above_0_the_fill_is_the_colour_at_its_intensity() {
    check(PlanLook.fill([1, 0.5, 0], i: 0.5) == [0.5, 0.25, 0], #function)
}
func pln_22_above_0_the_rim_is_a_lighter_tint_of_the_fill() {
    let fill = [0.5, 0.25, 0.0], rim = PlanLook.rim([1, 0.5, 0], i: 0.5)
    check(rim.count == 3 && zip(rim, fill).allSatisfy { $0 >= $1 && $0 <= 1 } && rim.reduce(0, +) > fill.reduce(0, +),
          #function)
}
func pln_22_a_fixture_without_colour_is_white() {
    check(PlanLook.fill(nil, i: 1) == [1, 1, 1] && PlanLook.rim(nil, i: 0) == [1, 1, 1], #function)
}

// MARK: PLN-23 marks

func pln_23_the_number_is_always_drawn_and_fits_inside_the_symbol() {
    check(near(PlanLook.numberFont(CGSize(width: 22, height: 22), digits: 3), 8), #function + " smallest")
    check(near(PlanLook.numberFont(CGSize(width: 72, height: 72), digits: 3), 20), #function + " largest")
    for (size, digits) in [(CGSize(width: 22, height: 22), 4), (CGSize(width: 176, height: 22), 3), (CGSize(width: 30, height: 30), 5)] {
        let f = PlanLook.numberFont(size, digits: digits)
        check(f > 0 && 0.6 * f * CGFloat(digits) <= 0.85 * min(size.width, size.height) + 1e-9, "\(#function) fits \(size) \(digits)")
    }
}
func pln_23_dark_text_on_a_bright_fill_light_text_on_a_dark_one() {
    check(PlanLook.darkText([1, 1, 1]), #function + " white")
    check(PlanLook.darkText([1, 1, 0]), #function + " yellow")
    check(!PlanLook.darkText([0, 0, 1]), #function + " blue")
    check(!PlanLook.darkText([0.1, 0.1, 0.1]), #function + " dim")
}
func pln_23_the_box_holds_the_symbol_and_its_badge() {
    for (size, rot) in [(CGSize(width: 22, height: 22), 0.0), (CGSize(width: 72, height: 72), 0.0),
                        (CGSize(width: 176, height: 22), 90.0), (CGSize(width: 176, height: 22), 30.0)] {
        let b = PlanLook.box(size: size, rot: rot)
        let a = CGFloat(rot) * .pi / 180
        let hw = (abs(size.width * cos(a)) + abs(size.height * sin(a))) / 2
        let hh = (abs(size.width * sin(a)) + abs(size.height * cos(a))) / 2
        check(b.minX <= -hw && b.maxX >= hw && b.minY <= -hh && b.maxY >= hh, "\(#function) symbol \(size) \(rot)")
        let badge = PlanLook.badge(size: size, rot: rot)
        check(b.contains(CGPoint(x: badge.minX, y: badge.minY)) && b.maxX >= badge.maxX - 1e-9 && b.maxY >= badge.maxY - 1e-9,
              "\(#function) badge \(size) \(rot)")
        check(badge.midX > 0 && badge.midY > 0, "\(#function) badge top-right \(size) \(rot)")
    }
}
func pln_23_neighbours_1_m_apart_at_a_zoom_where_symbols_do_not_touch_keep_their_marks_apart() {
    // At 60 pt/m two symbols 1 m apart are 60 pt apart, each 24 pt across: their boxes must not overlap.
    let s = PlanLook.size(kind: .wash, cells: 0, scale: 60)
    let b = PlanLook.box(size: s, rot: 0)
    check(b.maxX < 60 + b.minX && b.maxY < 60 + b.minY, #function)
}

// MARK: PLN-24 Fit

typealias Item = (x: Double, y: Double, kind: PlanKind, cells: Int, rot: Double)

func boxesFit(_ items: [Item], view: CGSize, scale: CGFloat, centre: CGPoint) -> (inside: Bool, tight: Bool) {
    var inside = true, tight = false
    let m = PlanLook.margin
    for it in items {
        let p = CGPoint(x: view.width / 2 + (CGFloat(it.x) - centre.x) * scale, y: view.height / 2 + (CGFloat(it.y) - centre.y) * scale)
        let b = PlanLook.box(size: PlanLook.size(kind: it.kind, cells: it.cells, scale: scale), rot: it.rot).offsetBy(dx: p.x, dy: p.y)
        if b.minX < m - 0.01 || b.minY < m - 0.01 || b.maxX > view.width - m + 0.01 || b.maxY > view.height - m + 0.01 { inside = false }
        if b.minX < m + 1 || b.minY < m + 1 || b.maxX > view.width - m - 1 || b.maxY > view.height - m - 1 { tight = true }
    }
    return (inside, tight)
}

func pln_24_fit_puts_every_box_inside_a_24_pt_margin_on_a_grid_at_1_m() {
    // The Demo rig in a grid at 1 m: 4 movers, 20 washes, 6 dimmers, and a bar in front.
    var items: [Item] = []
    for i in 0..<30 {
        let kind: PlanKind = i < 4 ? .mover : i < 24 ? .wash : .dimmer
        items.append((x: Double(i % 8), y: Double(i / 8) + 1, kind: kind, cells: 0, rot: 0))
    }
    items.append((x: 3.5, y: 0, kind: .bar, cells: 8, rot: 0))
    for view in [CGSize(width: 600, height: 400), CGSize(width: 1400, height: 900), CGSize(width: 300, height: 600)] {
        guard let f = PlanLook.fit(items, view: view) else { check(false, "\(#function) \(view) nil"); continue }
        let r = boxesFit(items, view: view, scale: f.scale, centre: f.centre)
        check(r.inside, "\(#function) \(view) inside")
        check(r.tight, "\(#function) \(view) uses the space")
    }
}
func pln_24_fit_includes_a_turned_bar() {
    let items: [Item] = [(x: 0, y: 0, kind: .wash, cells: 0, rot: 0), (x: 2, y: 0, kind: .bar, cells: 12, rot: 90)]
    let view = CGSize(width: 800, height: 400)   // a 12-cell bar turned up is 264 pt long at the 22 pt minimum, too long for 300
    guard let f = PlanLook.fit(items, view: view) else { return check(false, #function + " nil") }
    check(boxesFit(items, view: view, scale: f.scale, centre: f.centre).inside, #function)
}
func pln_24_one_fixture_is_centred_at_60_pt_per_m() {
    guard let f = PlanLook.fit([(x: 3, y: 2, kind: .dimmer, cells: 0, rot: 0)], view: CGSize(width: 500, height: 400))
    else { return check(false, #function + " nil") }
    check(near(f.scale, 60), #function + " scale")
    let b = PlanLook.box(size: PlanLook.size(kind: .dimmer, cells: 0, scale: 60), rot: 0)
    // The box (symbol plus badge) is centred, so the fixture itself sits a little off the middle.
    check(near(f.centre.x - 3, b.midX / 60, 1e-4) && near(f.centre.y - 2, b.midY / 60, 1e-4), #function + " centre")
}
func pln_24_nothing_placed_or_no_room_fits_nothing() {
    check(PlanLook.fit([], view: CGSize(width: 500, height: 400)) == nil, #function + " empty")
    check(PlanLook.fit([(x: 0, y: 0, kind: .wash, cells: 0, rot: 0)], view: .zero) == nil, #function + " zero view")
}

@main
struct Main {
    static func main() {
        pln_20_a_round_or_square_symbol_is_0_4_m_across()
        pln_20_the_across_size_stays_between_22_and_72_pt()
        pln_20_a_bar_is_0_25_m_deep_and_0_25_m_per_cell()
        pln_20_a_bar_length_scales_with_its_clamped_depth()
        pln_20_zooming_in_makes_symbols_bigger()
        pln_20_a_fixture_with_cells_that_is_not_a_bar_is_round_or_square()
        pln_22_at_0_percent_there_is_no_fill_and_the_rim_has_the_colour_at_full()
        pln_22_above_0_the_fill_is_the_colour_at_its_intensity()
        pln_22_above_0_the_rim_is_a_lighter_tint_of_the_fill()
        pln_22_a_fixture_without_colour_is_white()
        pln_23_the_number_is_always_drawn_and_fits_inside_the_symbol()
        pln_23_dark_text_on_a_bright_fill_light_text_on_a_dark_one()
        pln_23_the_box_holds_the_symbol_and_its_badge()
        pln_23_neighbours_1_m_apart_at_a_zoom_where_symbols_do_not_touch_keep_their_marks_apart()
        pln_24_fit_puts_every_box_inside_a_24_pt_margin_on_a_grid_at_1_m()
        pln_24_fit_includes_a_turned_bar()
        pln_24_one_fixture_is_centred_at_60_pt_per_m()
        pln_24_nothing_placed_or_no_room_fits_nothing()
        if failed { exit(1) }
        print("all PLN-20..24 checks pass")
    }
}
