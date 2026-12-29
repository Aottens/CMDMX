// Watches the USB-MIDI box and plays the console to it, before the real console is in the picture (HWB-01).
//
//   swift midi.swift watch 30          print what the box sends, for 30 s
//   swift midi.swift led 1 8           LED of key 1 to velocity 8 (red, wire-map.md), then stop
//   swift midi.swift fader 1 75        send fader 1's motor to 75 %, watch for 3 s
//   swift midi.swift touch 1 100 30    ask the motor for 100 % again every 0.5 s, for 30 s: a fader that is not
//                                      touched keeps silent, a touched one sends its position (HW-16)
import CoreMIDI
import Foundation

setlinebuf(stdout)
let args = Array(CommandLine.arguments.dropFirst())
let name = ProcessInfo.processInfo.environment["MIDI_NAME"] ?? "CMDMX Desk"
let notes: [Int: String] = [0: "key 1 (upper 1)", 1: "key 2 (upper 2)", 10: "key 3 (lower 1)", 11: "key 4 (lower 2)"]
let keyNote = [1: 0, 2: 1, 3: 10, 4: 11]

func fail(_ s: String) -> Never { print(s); exit(1) }
func number(_ i: Int, _ range: ClosedRange<Int>) -> Int {
    guard args.count > i, let n = Int(args[i]), range.contains(n) else { fail("argument \(i) must be \(range)") }
    return n
}
func title(_ e: MIDIEndpointRef) -> String {
    var s: Unmanaged<CFString>?
    MIDIObjectGetStringProperty(e, kMIDIPropertyDisplayName, &s)
    return (s?.takeRetainedValue() as String?) ?? ""
}

var msb = [Int: Int]()
let start = Date()
func show(_ s: String) { print(String(format: "%7.2f  ", Date().timeIntervalSince(start)) + s) }
func received(_ status: UInt8, _ a: Int, _ b: Int) {
    switch (status & 0xF0, a) {
    case (0x90, _) where b > 0: show("\(notes[a] ?? "note \(a)") pressed")
    case (0x90, _), (0x80, _): show("\(notes[a] ?? "note \(a)") released")
    case (0xB0, 0...1): msb[a] = b
    case (0xB0, 32...33):
        let v = (msb[a - 32] ?? 0) * 128 + b
        show("fader \(a - 31): \(v) = " + String(format: "%.1f %%", Double(v) / 163.83))
    case (0xB0, 64): show("encoder \(b < 64 ? "right" : "left") \(b < 64 ? b : 128 - b)")
    default: show("other: \(status) \(a) \(b)")
    }
}

var client = MIDIClientRef(), input = MIDIPortRef(), output = MIDIPortRef()
MIDIClientCreateWithBlock("hw-box" as CFString, &client, nil)
MIDIInputPortCreateWithProtocol(client, "in" as CFString, ._1_0, &input) { list, _ in
    for packet in list.unsafeSequence() {
        for w in packet.words() where w >> 28 == 2 {
            received(UInt8(w >> 16 & 0xFF), Int(w >> 8 & 0x7F), Int(w & 0x7F))
        }
    }
}
MIDIOutputPortCreate(client, "out" as CFString, &output)
guard let source = (0..<MIDIGetNumberOfSources()).map(MIDIGetSource).first(where: { title($0).contains(name) }),
      let target = (0..<MIDIGetNumberOfDestinations()).map(MIDIGetDestination).first(where: { title($0).contains(name) })
else { fail("\(name) is not on this Mac") }
MIDIPortConnectSource(input, source, nil)

func send(_ bytes: [UInt8]) {
    var list = MIDIPacketList()
    let p = MIDIPacketListInit(&list)
    MIDIPacketListAdd(&list, MemoryLayout<MIDIPacketList>.size, p, 0, bytes.count, bytes)
    MIDISend(output, target, &list)
}
func sendFader(_ n: Int, _ percent: Int) {
    let v = percent * 16383 / 100
    send([0xB0, UInt8(n - 1), UInt8(v / 128), 0xB0, UInt8(n + 31), UInt8(v % 128)])
}
func wait(_ seconds: Double) { RunLoop.current.run(until: Date().addingTimeInterval(seconds)) }

switch args.first {
case "watch":
    wait(Double(number(1, 1...3600)))
case "led":
    send([0x90, UInt8(keyNote[number(1, 1...4)] ?? 0), UInt8(number(2, 0...127))])
    wait(0.2)
case "fader":
    sendFader(number(1, 1...2), number(2, 0...100))
    wait(3)
case "touch":
    for _ in 0..<number(3, 1...600) * 2 { sendFader(number(1, 1...2), number(2, 0...100)); wait(0.5) }
default:
    fail("watch <s> | led <key> <velocity> | fader <n> <percent> | touch <n> <percent> <s>")
}
