import AppKit
import Combine
import SwiftUI
import UniformTypeIdentifiers

// ZON-18, ZON-19: the Composer window. The app draws no picture and holds no lighting logic: the pictures are the
// engine's previews (UI-71: on CALayers through subjects), the values shown are the zone fixture's live values, and
// every change is a command.

// MARK: - Contents the browser drags

/// The default contents of the browser's tiles. A drag carries one as a JSON string.
enum ComposerContent {
    static let solid: [String: Any] = ["kind": "Solid", "colour": ["r": 1, "g": 1, "b": 1]]
    static let generators = ["Linear", "Radial", "Sweep", "Noise", "Text"]
    /// ZON-27: only a Volume offers these.
    static let volumeGenerators = ["Plane3", "Sphere", "Noise3"]

    static func generator3(_ source: String) -> [String: Any] {
        ["kind": "Generator3", "source": source,
         "map": ["pan": 0, "tilt": source == "Plane3" ? 90 : 0, "centre": [0.5, 0.5, 0.5], "zoom": 1, "repeat": 1] as [String: Any],
         "colours": [["r": 1, "g": 0.5, "b": 0], ["r": 0, "g": 0.1, "b": 0.6]], "crossfade": 1]
    }

    static func generator(_ source: String, image: Int? = nil) -> [String: Any] {
        var map: [String: Any] = [:]
        if source == "Text" { map["text"] = "TEXT" }
        if let image { map["image"] = image }
        return ["kind": "Generator", "source": source, "map": map,
                "colours": [["r": 1, "g": 0.5, "b": 0], ["r": 0, "g": 0.1, "b": 0.6]], "crossfade": 1]
    }
    static func ndi(_ source: String) -> [String: Any] { ["kind": "Ndi", "source": source] }
    static func video(_ media: Int) -> [String: Any] { ["kind": "Video", "media": media, "mode": "Loop"] }

    static func json(_ c: [String: Any]) -> String {
        (try? JSONSerialization.data(withJSONObject: c, options: [.sortedKeys])).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
    }
}

private extension ZoneContent {
    func title(_ media: [MediaInfo]) -> String {
        switch kind {
        case "Generator", "Generator3": return source ?? kind
        case "Video": return media.first { $0.id == self.media }?.name ?? "Video"
        case "Ndi": return source ?? "NDI"
        default: return kind
        }
    }
}

private extension ZoneRGB {
    private static let linear = CGColorSpace(name: CGColorSpace.linearSRGB).flatMap { NSColorSpace(cgColorSpace: $0) }
    /// The engine's colours are linear, as the previews are.
    var color: Color { Color(.sRGBLinear, red: r, green: g, blue: b) }
    init(_ c: Color) {
        let ns = Self.linear.flatMap { NSColor(c).usingColorSpace($0) }
        self.init(r: max(0, min(1, Double(ns?.redComponent ?? 1))), g: max(0, min(1, Double(ns?.greenComponent ?? 1))),
                  b: max(0, min(1, Double(ns?.blueComponent ?? 1))))
    }
    var json: [String: Any] { ["r": r, "g": g, "b": b] }
}

private extension JSONValue {
    subscript(key: String) -> JSONValue? { if case .object(let o) = self { return o[key] }; return nil }
    var string: String? { if case .string(let s) = self { return s }; return nil }
    var double: Double? { if case .number(let d) = self { return d }; return nil }
    var bool: Bool? { if case .bool(let b) = self { return b }; return nil }
}

// MARK: - Live values (UI-71)

/// The zone fixture's values of the last tick, from the preview subject: changes only, at most 10 a second, and
/// without the pictures, so the controls re-draw when a value moved and not on every frame.
private struct LiveValues: Equatable {
    struct Layer: Equatable {
        var opacity = 1.0, scale = 1.0, rotation = 0.0, speed = 1.0, brightness = 0.0
        var content = 0
        var offset = [0.0, 0.0]
        var tint = ZoneRGB()
    }
    var intensity = 0.0
    var layers: [Layer] = []

    init(_ p: ZonePreview) {
        intensity = p.intensity
        layers = p.layers.map { Layer(opacity: $0.opacity, scale: $0.scale, rotation: $0.rotation, speed: $0.speed,
                                      brightness: $0.brightness, content: $0.content, offset: $0.offset, tint: $0.tint) }
    }
    init() {}
}

private final class ZoneLive: ObservableObject {
    @Published var values = LiveValues()
    private var sub: AnyCancellable?

    func follow(_ subject: CurrentValueSubject<ZonePreview?, Never>) {
        sub = subject.compactMap { $0 }.map(LiveValues.init).removeDuplicates()
            .throttle(for: .milliseconds(100), scheduler: DispatchQueue.main, latest: true)
            .sink { [weak self] in self?.values = $0 }
    }
}

// MARK: - A picture on a CALayer (UI-71)

final class PictureView: NSView {
    let picture = CALayer()
    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.backgroundColor = NSColor.black.cgColor
        picture.contentsGravity = .resize
        picture.magnificationFilter = .linear
        picture.actions = ["contents": NSNull(), "bounds": NSNull(), "position": NSNull()]   // no cross-fade between frames
        layer?.addSublayer(picture)
    }
    required init?(coder: NSCoder) { nil }
    override func layout() { super.layout(); picture.frame = bounds }
}

/// The composite of a zone, or one of its layers, straight from the subject onto a layer.
struct LivePicture: NSViewRepresentable {
    enum Pick: Equatable { case composite, layer(Int) }
    let subject: CurrentValueSubject<ZonePreview?, Never>
    let pick: Pick

    final class Coordinator { var sub: AnyCancellable?; var subject: AnyObject?; var pick: Pick? }
    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> PictureView {
        let v = PictureView(frame: .zero)
        bind(v, context.coordinator)
        return v
    }
    func updateNSView(_ v: PictureView, context: Context) {
        if context.coordinator.subject !== subject || context.coordinator.pick != pick { bind(v, context.coordinator) }
    }

    private func bind(_ v: PictureView, _ c: Coordinator) {
        c.subject = subject; c.pick = pick
        let pick = pick
        c.sub = subject.sink { [weak v] p in
            switch pick {
            case .composite: v?.picture.contents = p?.composite
            case .layer(let i): v?.picture.contents = p.flatMap { $0.layers.indices.contains(i) ? $0.layers[i].image : nil }
            }
        }
    }
}

// MARK: - Small controls

/// A text field that sends on Return or, unless `sendsOnLeave` is false, on leaving it (not after Esc, UI-44);
/// `onCommit` answers with the text to show for what it sent, or nil when it sent
/// nothing, and half a second later the field shows what the engine holds (UI-52).
private struct CommitField: View {
    let text: String
    var width: CGFloat = 54
    var sendsOnLeave = true
    let onCommit: (String) -> String?
    @Environment(UIState.self) private var ui
    @State private var draft = ""
    @State private var held = ""     // what the engine holds now, for the look back below
    @State private var sent = 0
    @FocusState private var focus: Bool

    var body: some View {
        TextField("", text: $draft)
            .textFieldStyle(.roundedBorder).font(Typo.mono(Typo.small)).frame(width: width)
            .focused($focus)
            .onSubmit(send)
            .onChange(of: focus) { _, f in if !f { if ui.fieldEscaped || !sendsOnLeave { draft = text } else { send() } } }   // UI-44
            .onAppear { draft = text; held = text }
            // UI-92: typed text is never overwritten; a field still showing the engine's value follows it.
            .onChange(of: text) { old, new in held = new; if !focus || draft == old { draft = new } }
            .task(id: sent) {   // UI-52
                guard sent > 0 else { return }
                let typed = draft
                try? await Task.sleep(nanoseconds: 500_000_000)
                if !Task.isCancelled, draft == typed { draft = held }
            }
    }

    private func send() {
        if draft == text { return }   // an untouched field never sends its rounded number
        if let shown = onCommit(draft) {
            draft = shown
            sent += 1
        } else {
            draft = text
        }
    }
}

private struct NumberField: View {
    let value: Double
    var format = "%.0f"
    var width: CGFloat = 54
    let onCommit: (Double) -> Void
    var body: some View {
        CommitField(text: String(format: format, value), width: width) { s in
            let typed = s.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")
            guard let d = Double(typed), d.isFinite, d != value else { return nil }
            onCommit(d)
            return String(format: format, d)
        }.numberEntry()
    }
}

/// A slider that shows the engine's value, except while it is dragged; it holds the sent value until the engine echoes
/// it (FIX-34). `live: false` sends once, on release (a layer's own parameters are one undo step, not a hundred).
private struct ParamSlider: View {
    @Environment(\.theme) private var t
    var title = ""
    let value: Double
    let range: ClosedRange<Double>
    var log = false
    var live = true
    var format = "%.2f"
    var shown: ((Double) -> String)?
    let onSet: (Double) -> Void
    @State private var dragging: Double?
    @State private var held: Double?
    @State private var last = Date.distantPast

    private func to(_ v: Double) -> Double { log ? log10(max(v, 1e-6)) : v }
    private func from(_ s: Double) -> Double { log ? pow(10, s) : s }

    var body: some View {
        let current = dragging ?? held ?? value
        HStack(spacing: 6) {
            if !title.isEmpty {
                Text(title).font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
            }
            Slider(value: Binding(get: { to(current) }, set: { s in
                let v = from(s)
                dragging = v
                if live, Date().timeIntervalSince(last) >= 0.05 { last = Date(); onSet(v) }
            }), in: to(range.lowerBound)...to(range.upperBound), onEditingChanged: { editing in
                if !editing, let v = dragging {
                    onSet(v); held = v; dragging = nil
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1) { if held == v { held = nil } }
                }
            }).controlSize(.small)
            Text(shown?(current) ?? String(format: format, current))
                .font(Typo.mono(Typo.small)).foregroundStyle(t.fg2).frame(width: 40, alignment: .trailing)
        }
        .onChange(of: value) { _, v in
            if let h = held, abs(v - h) <= 0.005 * (range.upperBound - range.lowerBound) { held = nil }
        }
    }
}

/// ZON-27: an angle wheel, -180...180 degrees; a scroll step turns 1 degree (Shift: 10) and wraps.
private struct AngleWheel: View {
    let title: String
    let value: Double
    let onSet: (Double) -> Void
    var body: some View {
        ParamSlider(title: title, value: value, range: -180...180, live: false, format: "%.0f°", onSet: { onSet($0.rounded()) })
            .background(ScrollCatcher { steps, flags in
                let w = (value + Double(steps) * (flags.contains(.shift) ? 10 : 1) + 180).truncatingRemainder(dividingBy: 360)
                onSet((w < 0 ? w + 360 : w) - 180)
            })
    }
}

/// A colour well in the engine's linear space; sends while it is dragged, at most 10 a second.
private struct ColourWell: View {
    let colour: ZoneRGB
    let onSet: (ZoneRGB) -> Void
    @State private var last = Date.distantPast
    var body: some View {
        ColorPicker("", selection: Binding(get: { colour.color }, set: { c in
            guard Date().timeIntervalSince(last) >= 0.1 else { return }
            last = Date(); onSet(ZoneRGB(c))
        }), supportsOpacity: false).labelsHidden()
    }
}

// MARK: - The window

struct ComposerScreen: View {
    @AppStorage("dayTheme") private var day = false
    @Environment(EngineClient.self) private var engine

    var body: some View {
        let t: Theme = day ? .day : .dark
        return Composer()
            .disabled(engine.locked)
            .accessibilityHidden(engine.locked)
            .overlay { if engine.locked { LockCover() } }
            .background(t.bg)
            .foregroundStyle(t.fg)
            .navigationTitle(engine.show.name.isEmpty ? "Composer" : "Composer · \(engine.show.name)")
            .background(PlanWindowMemory.composer)
            .environment(\.theme, t)
            .preferredColorScheme(day ? .light : .dark)
    }
}

private struct Composer: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @AppStorage("composerZone") private var chosenID = -1
    @State private var layerOf: [Int: Int] = [:]   // the chosen layer per zone, kept for this run only
    @State private var retained: Set<Int> = []
    @State private var wishFrom: Set<Int>?          // a Video zone waits for the movie it imported: the media ids before
    @State private var askingNdi = false            // Ambilight with no NDI source sending: ask for the source's name
    @State private var ndiName = ""
    @State private var renaming: ZoneInfo?
    @State private var newName = ""

    private var zones: [ZoneInfo] { engine.zones.sorted { $0.order < $1.order } }
    private var chosen: ZoneInfo? { zones.first { $0.id == chosenID } ?? zones.first }

    var body: some View {
        HStack(spacing: 0) {
            zoneColumn.frame(width: 210)
            VLine()
            Group {
                if let zone = chosen {
                    ZoneEditor(zone: zone, layer: Binding(
                        get: { min(layerOf[zone.id] ?? 0, max(zone.layers.count - 1, 0)) },
                        set: { layerOf[zone.id] = $0 }))
                        .id(zone.id)
                } else {
                    Text("No zones yet. Make one with New zone.").font(Typo.ui()).foregroundStyle(t.fg3)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            VLine()
            Browser(volume: chosen?.plane == .volume).frame(width: 200)
        }
        .onAppear(perform: syncPreviews)
        .onDisappear(perform: releaseAll)
        // MED-09: the Media window's "Used by" line picks a zone and layer here.
        .onReceive(NotificationCenter.default.publisher(for: Notification.Name("cmdmx.composer.select"))) { n in
            guard let zone = n.userInfo?["zone"] as? Int else { return }
            chosenID = zone
            if let layer = n.userInfo?["layer"] as? Int { layerOf[zone] = layer }
        }
        .onChange(of: engine.zones.map(\.id)) { _, _ in syncPreviews() }
        .onChange(of: engine.videos.map(\.id)) { _, ids in videoArrived(ids) }
        // SwiftUI may reuse the window without a new appear (PLB-06 run): a visible window watches, a hidden one does not.
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didChangeOcclusionStateNotification)) { n in
            guard let w = n.object as? NSWindow, w.identifier == PlanWindowMemory.composerIdentifier else { return }
            if w.occlusionState.contains(.visible) { syncPreviews() } else { releaseAll() }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willCloseNotification)) { n in
            if (n.object as? NSWindow)?.identifier == PlanWindowMemory.composerIdentifier { releaseAll() }
        }
        .alert("Rename zone", isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
            TextField("Name", text: $newName)
            Button("Rename") { if let z = renaming, !newName.isEmpty { engine.zoneRename(z.id, name: newName) } }
            Button("Cancel", role: .cancel) {}
        }
        .alert("No NDI source is sending", isPresented: $askingNdi) {
            TextField("NDI name", text: $ndiName)
            Button("Make") { newZone("Ambilight", ndi: ndiName.trimmingCharacters(in: .whitespaces)) }
                .disabled(ndiName.trimmingCharacters(in: .whitespaces).isEmpty)
            Button("Cancel", role: .cancel) {}
        } message: { Text("The layer follows the source once it sends.") }
    }

    // ZON-15: the Composer retains every zone's preview while it is open.
    private func syncPreviews() {
        let ids = Set(engine.zones.map(\.id))
        for z in ids.subtracting(retained) { engine.liveZones.retain(z) }
        retained = ids   // a zone that is gone lost its count with the list (LiveZones.prune)
    }
    private func releaseAll() {
        for z in retained { engine.liveZones.release(z) }
        retained = []
    }

    // MARK: Zones

    private var zoneColumn: some View {
        let inProgrammer = Set(engine.programmer.inProgrammer)
        return PanelWindow(title: "Zones", info: "\(zones.count)", framed: false, accessory: {
            Menu("New zone") {
                Button("Ambilight") { newZone("Ambilight") }
                Button("Empty") { newZone(nil) }
                Button("Colour wave") { newZone("ColourWave") }
                Button("Ripple from the centre") { newZone("Ripple") }
                Button("Text") { newZone("Text") }
                Button("Video") { newZone("Video") }
            }.menuStyle(.borderlessButton).fixedSize().font(Typo.ui(Typo.small))
        }) {
            ScrollView {
                VStack(spacing: 2) {
                    ForEach(zones) { z in
                        ZoneRow(zone: z, chosen: z.id == chosen?.id, inProgrammer: inProgrammer.contains(Item(fixture: z.fixture)),
                                subject: engine.liveZones.subject(z.id))
                            .contentShape(Rectangle())
                            .onTapGesture { chosenID = z.id }
                            .contextMenu {
                                Button("Rename…") { newName = z.name; renaming = z }
                                Button("Delete", role: .destructive) { engine.zoneDelete(z.id) }
                            }
                    }
                }.padding(6)
            }
        }
    }

    private func nextName() -> String {
        let names = Set(engine.zones.map(\.name))
        var n = 1
        while names.contains("Zone \(n)") { n += 1 }
        return "Zone \(n)"
    }

    private func newZone(_ template: String?, media: Int? = nil, ndi: String? = nil) {
        if template == "Ambilight", ndi == nil {
            guard let first = engine.ndi.sources.first else {
                // MED-03: no source sends; the zone may name one that will (the layer is transparent until it does).
                ndiName = engine.media.first { $0.kind == "Source" }?.ndiName ?? ""
                engine.ndiSources()
                askingNdi = true
                return
            }
            return newZone(template, ndi: first)
        }
        if template == "Video", media == nil, engine.videos.isEmpty { return pickMovie(thenVideo: true) }
        let placed = engine.programmer.selection.contains { s in engine.fixtures.first { $0.id == s.fixture }?.place != nil }
        let source = (ndi?.isEmpty ?? true) ? nil : ndi
        if placed { engine.zoneFromSelection(name: nextName(), template: template, ndi: source) }   // the daemon takes the library's first video
        else { engine.zoneCreate(name: nextName(), template: template, media: media, ndi: source) }
    }

    /// ZON-19: Video with an empty library asks for a file; the zone is made once the movie is in the library.
    private func pickMovie(thenVideo: Bool) {
        if let mac1 = engine.mac1 { engine.say("Do this on \(mac1)"); return }   // LNK-12
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.quickTimeMovie, .mpeg4Movie, .movie]
        panel.allowsMultipleSelection = false
        panel.message = "Choose a movie (MOV, MP4 or M4V)"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        wishFrom = thenVideo ? Set(engine.videos.map(\.id)) : nil
        engine.mediaImport(path: url.path)
    }

    private func videoArrived(_ ids: [Int]) {
        guard let before = wishFrom, let new = ids.first(where: { !before.contains($0) }) else { return }
        wishFrom = nil
        newZone("Video", media: new)
    }
}

private struct ZoneRow: View {
    @Environment(\.theme) private var t
    let zone: ZoneInfo
    let chosen: Bool
    let inProgrammer: Bool
    let subject: CurrentValueSubject<ZonePreview?, Never>

    var body: some View {
        HStack(spacing: 8) {
            LivePicture(subject: subject, pick: .composite)
                .aspectRatio(zone.canvasAspect, contentMode: .fit)
                .frame(width: 64, height: 64)
                .overlay(Rectangle().strokeBorder(t.line2, lineWidth: hairline))
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 4) {
                    Text(zone.name).font(Typo.ui()).lineLimit(1)
                    if inProgrammer { Circle().fill(t.red).frame(width: 6, height: 6) }
                }
                Text("Zone \(zone.id)").font(Typo.ui(Typo.small)).foregroundStyle(t.fg3)
            }
            Spacer(minLength: 0)
        }
        .padding(4)
        .background(RoundedRectangle(cornerRadius: radius).fill(chosen ? t.surf2 : Color.clear))
        .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(chosen ? t.blue : Color.clear, lineWidth: 1))
    }
}

// MARK: - The chosen zone

/// ZON-21, ZON-22, ZON-27: the plane, its angles, the depth range, and a Volume's slice. A view of its own that does not
/// watch the engine: the editor redraws with the live values, this row only when its zone changes (UI-70).
private struct PlaneRow: View, Equatable {
    @Environment(\.theme) private var t
    let zone: ZoneInfo
    let engine: EngineClient

    nonisolated static func == (a: PlaneRow, b: PlaneRow) -> Bool { a.zone == b.zone }

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) { planeHead; planeTail; Spacer(minLength: 0) }.frame(minHeight: 22)
            VStack(alignment: .leading, spacing: 4) {   // a narrow window: the angles above the depth
                HStack(spacing: 12) { planeHead; Spacer(minLength: 0) }.frame(minHeight: 22)
                HStack(spacing: 12) { planeTail; Spacer(minLength: 0) }.frame(minHeight: 22)
            }
        }
        .padding(.horizontal, 10).padding(.bottom, 4)
    }

    @ViewBuilder private var planeHead: some View {
        Text("Plane").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).fixedSize()
        Menu(planeName) {
            ForEach(["Top", "Front", "Side", "Tilted", "Volume"], id: \.self) { n in Button(n) { choosePlane(n) } }
        }.menuStyle(.borderlessButton).fixedSize().font(Typo.ui(Typo.small))
        if case .tilted(let pan, let tilt) = zone.plane {
            AngleWheel(title: "Pan", value: pan) { engine.zoneSet(zone.id, plane: .tilted(pan: $0, tilt: tilt)) }
                .frame(minWidth: 120, idealWidth: 140, maxWidth: 170)
            AngleWheel(title: "Tilt", value: tilt) { engine.zoneSet(zone.id, plane: .tilted(pan: pan, tilt: $0)) }
                .frame(minWidth: 120, idealWidth: 140, maxWidth: 170)
        }
    }

    @ViewBuilder private var planeTail: some View {
        if zone.plane == .volume {
            Text("Slice").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).fixedSize()
            Menu(zone.slice) {
                ForEach(["Top", "Front", "Side"], id: \.self) { n in Button(n) { engine.zoneSet(zone.id, slice: n) } }
            }.menuStyle(.borderlessButton).fixedSize().font(Typo.ui(Typo.small))
        } else {
            Text("Depth").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).fixedSize()
            Text("near").font(Typo.ui(Typo.small)).foregroundStyle(t.fg3).lineLimit(1).fixedSize()
            depthField(zone.depth.near) { var d = zone.depth; d.near = $0; engine.zoneSet(zone.id, depth: d.json) }
            Text("far").font(Typo.ui(Typo.small)).foregroundStyle(t.fg3).lineLimit(1).fixedSize()
            depthField(zone.depth.far) { var d = zone.depth; d.far = $0; engine.zoneSet(zone.id, depth: d.json) }
                .help("Metres from the zone; empty: no limit")
        }
    }

    private var planeName: String {
        switch zone.plane {
        case .top: return "Top"
        case .front: return "Front"
        case .side: return "Side"
        case .tilted: return "Tilted"
        case .volume: return "Volume"
        }
    }

    private func choosePlane(_ n: String) {
        guard n != planeName else { return }
        let p: ZonePlane
        switch n {
        case "Front": p = .front
        case "Side": p = .side
        case "Tilted": p = .tilted(pan: 0, tilt: 45)
        case "Volume": p = .volume   // the engine makes the box
        default: p = .top
        }
        engine.zoneSet(zone.id, plane: p)
    }

    /// Empty removes the bound; text that is no number is ignored.
    private func depthField(_ v: Double?, _ send: @escaping (Double?) -> Void) -> some View {
        CommitField(text: v.map(planNumber) ?? "", width: 48) { s in
            if s.trimmingCharacters(in: .whitespaces).isEmpty {
                guard v != nil else { return nil }
                send(nil)
                return ""
            }
            guard let d = PlanSnap.number(s), d != v else { return nil }
            send(d)
            return planNumber(d)
        }.numberEntry()
    }
}

private struct ZoneEditor: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    let zone: ZoneInfo
    @Binding var layer: Int
    @StateObject private var live = ZoneLive()

    private static let maxLayers = 8
    private static let silent = "NDI source silent: "   // the engine's zone status line (MED-03)
    private var subject: CurrentValueSubject<ZonePreview?, Never> { engine.liveZones.subject(zone.id) }

    var body: some View {
        VStack(spacing: 0) {
            settings
            PlaneRow(zone: zone, engine: engine).equatable()
            ForEach(zone.status, id: \.self) { line in
                Text(line.hasPrefix(Self.silent) ? "No NDI source is sending: " + line.dropFirst(Self.silent.count) : line)
                    .font(Typo.ui(Typo.small)).foregroundStyle(t.amber)
                    .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 10).padding(.bottom, 4)
            }
            HLine()
            cards
            HLine()
            if zone.layers.indices.contains(layer) {
                LayerControls(zone: zone, index: layer, values: live.values.layers[safe: layer] ?? LiveValues.Layer(), select: { layer = $0 })
            } else {
                Text("Add a layer with +, or drag a generator or a video from the browser.")
                    .font(Typo.ui()).foregroundStyle(t.fg3).frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .onAppear { live.follow(subject) }
    }

    // The zone's own values: Intensity goes into the programmer, the rest is the zone's.
    private var settings: some View {
        // One row when the column is wide enough, else name and intensity above the rest (never clipped).
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) { settingsHead; settingsRest; Spacer(minLength: 0) }
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 12) { settingsHead; Spacer(minLength: 0) }
                HStack(spacing: 12) { settingsRest; Spacer(minLength: 0) }
            }
        }
        .padding(.horizontal, 10).padding(.vertical, 4).frame(minHeight: 34)
    }

    @ViewBuilder private var settingsHead: some View {
        Text(zone.name).font(Typo.legend(Typo.body, .semibold)).lineLimit(1).frame(maxWidth: 140, alignment: .leading)
        ParamSlider(title: "Intensity", value: live.values.intensity, range: 0...1, shown: { "\(Int(($0 * 100).rounded())) %" }) {
            engine.zoneSet(zone.id, intensity: $0)
        }.frame(minWidth: 160, maxWidth: 230)
    }

    @ViewBuilder private var settingsRest: some View {
        Text("BPM").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).fixedSize()
        NumberField(value: zone.bpm ?? 30, format: "%.1f", width: 52) { engine.zoneSet(zone.id, bpm: max(0, $0)) }
        Text("Output").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).fixedSize()
        Menu(zone.output ?? "Auto") {
            ForEach(["Auto", "Colour", "Dimmer", "Both"], id: \.self) { o in Button(o) { engine.zoneSet(zone.id, output: o) } }
        }.menuStyle(.borderlessButton).fixedSize().font(Typo.ui(Typo.small))
        Text("Top").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).fixedSize()
        NumberField(value: zone.top ?? 1, format: "%.2f", width: 48) { engine.zoneSet(zone.id, top: $0) }
        Text("Gamma").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).fixedSize()
        NumberField(value: zone.gamma ?? 1, format: "%.2f", width: 48) { engine.zoneSet(zone.id, gamma: $0) }
    }

    // MARK: Layer cards, bottom layer on the left

    private var cards: some View {
        let aspect = zone.canvasAspect
        return ScrollView(.horizontal) {
            HStack(alignment: .top, spacing: 0) {
                ForEach(Array(zone.layers.enumerated()), id: \.offset) { i, l in
                    strip(at: i)
                    card(i, l, aspect: aspect)
                }
                strip(at: zone.layers.count)
                addCard
            }.padding(8)
        }
        .frame(height: 200)
    }

    private func card(_ i: Int, _ l: ZoneLayer, aspect: Double) -> some View {
        let v = live.values.layers[safe: i]
        let opacity = v?.opacity ?? l.opacity ?? 1
        let drawn = l.contents[safe: v?.content ?? l.content ?? 0]
        let silent = drawn?.kind == "Ndi" && (zone.status.contains(Self.silent + (drawn?.source ?? ""))
            || !engine.media.contains { $0.kind == "Source" && $0.ndiName == drawn?.source && $0.live })
        return VStack(alignment: .leading, spacing: 4) {
            LivePicture(subject: subject, pick: .layer(i))
                .aspectRatio(aspect, contentMode: .fit)
                .frame(maxWidth: .infinity).frame(height: 74)
                .overlay(Rectangle().strokeBorder(t.line2, lineWidth: hairline))
                .overlay { if silent { Text("No NDI source is sending").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).multilineTextAlignment(.center).padding(2) } }
                .opacity(opacity == 0 ? 0.4 : 1)
            HStack(spacing: 4) {
                Text("L\(i + 1) · \(drawn?.title(engine.media) ?? "empty")").font(Typo.ui(Typo.small)).lineLimit(1)
                Spacer(minLength: 0)
                Button { engine.zoneLayerSet(zone.id, layer: i, param: "opacity", value: opacity == 0 ? 1.0 : 0.0) } label: {
                    Image(systemName: opacity == 0 ? "eye.slash" : "eye")
                }.buttonStyle(.plain).help(opacity == 0 ? "Show" : "Hide")
            }
            ParamSlider(value: opacity, range: 0...1, live: true, shown: { "\(Int(($0 * 100).rounded()))" }) {
                engine.zoneLayerSet(zone.id, layer: i, param: "opacity", value: $0)
            }
            Menu(l.blend) {
                ForEach(["Over", "Add", "Max", "Multiply", "Screen"], id: \.self) { b in
                    Button(b) { engine.zoneLayerSet(zone.id, layer: i, param: "blend", value: b) }
                }
            }.menuStyle(.borderlessButton).fixedSize().font(Typo.ui(Typo.small))
        }
        .padding(6).frame(width: 150)
        .background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
        .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(i == layer ? t.blue : t.line, lineWidth: i == layer ? 2 : hairline))
        .contentShape(Rectangle())
        .onTapGesture { layer = i }
        .onDrop(of: [.plainText], isTargeted: nil) { providers in
            takeContent(providers) { engine.zoneLayerSet(zone.id, layer: i, param: "content", value: $0); layer = i }
        }
    }

    /// A thin drop strip between cards: a drop adds a layer there.
    private func strip(at i: Int) -> some View {
        DropStrip { providers in
            takeContent(providers) { addLayer($0, at: i) }
        }
    }

    private var addCard: some View {
        Menu {
            Button("Solid white") { addLayer(ComposerContent.solid, at: nil) }
            ForEach(ComposerContent.generators, id: \.self) { s in Button(s) { addLayer(ComposerContent.generator(s), at: nil) } }
            if zone.plane == .volume {
                ForEach(ComposerContent.volumeGenerators, id: \.self) { s in Button(s) { addLayer(ComposerContent.generator3(s), at: nil) } }
            }
            if !engine.videos.isEmpty { Divider() }
            ForEach(engine.videos) { m in Button(m.name) { addLayer(ComposerContent.video(m.id), at: nil) } }
        } label: {
            Image(systemName: "plus").font(.system(size: 18))
                .frame(width: 60, height: 150)
                .background(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line2, style: StrokeStyle(lineWidth: 1, dash: [4, 3])))
        }.menuStyle(.borderlessButton).menuIndicator(.hidden).frame(width: 60)
    }

    private func addLayer(_ content: [String: Any], at: Int?) {
        guard zone.layers.count < Self.maxLayers else { return engine.say("A zone has at most \(Self.maxLayers) layers.") }
        engine.zoneLayerAdd(zone.id, content: content, at: at)
        layer = at ?? zone.layers.count
    }
}

private struct DropStrip: View {
    @Environment(\.theme) private var t
    let drop: ([NSItemProvider]) -> Bool
    @State private var targeted = false
    var body: some View {
        Rectangle().fill(targeted ? t.blue : Color.clear).frame(width: 12, height: 150)
            .contentShape(Rectangle())
            .onDrop(of: [.plainText], isTargeted: $targeted, perform: drop)
    }
}

/// Reads a dropped content (its JSON as text) and hands it on, on the main queue.
func takeContent(_ providers: [NSItemProvider], _ then: @escaping ([String: Any]) -> Void) -> Bool {
    guard let p = providers.first else { return false }
    _ = p.loadObject(ofClass: NSString.self) { s, _ in
        guard let text = s as? String, let data = text.data(using: .utf8),
              let o = try? JSONSerialization.jsonObject(with: data) as? [String: Any], o["kind"] is String else { return }
        DispatchQueue.main.async { then(o) }
    }
    return true
}

// MARK: - The chosen layer

private struct LayerControls: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    let zone: ZoneInfo
    let index: Int
    let values: LiveValues.Layer
    let select: (Int) -> Void

    private var layer: ZoneLayer { zone.layers[index] }
    private func set(_ param: String, _ value: Any) { engine.zoneLayerSet(zone.id, layer: index, param: param, value: value) }
    private var drawn: ZoneContent? { layer.contents[safe: values.content] }

    @ViewBuilder private var controlColumns: some View {
            VStack(spacing: 4) {
                ParamSlider(title: "Offset U", value: values.offset[safe: 0] ?? 0, range: -1...1) { set("offset", [$0, values.offset[safe: 1] ?? 0]) }
                ParamSlider(title: "Offset V", value: values.offset[safe: 1] ?? 0, range: -1...1) { set("offset", [values.offset[safe: 0] ?? 0, $0]) }
                ParamSlider(title: "Scale", value: values.scale, range: 0.1...10, log: true) { set("scale", $0) }
                ParamSlider(title: "Rotation", value: values.rotation, range: 0...360, format: "%.0f°") { set("rotation", $0) }
            }.frame(minWidth: 220, alignment: .leading)
            VStack(spacing: 4) {
                ParamSlider(title: "Brightness", value: values.brightness, range: -1...1) { set("brightness", $0) }
                ParamSlider(title: "Contrast", value: layer.contrast, range: 0...2, live: false) { set("contrast", $0) }
                ParamSlider(title: "Speed", value: values.speed, range: -4...4) { set("speed", $0) }
                HStack(spacing: 6) {
                    Text("Tint").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
                    ColourWell(colour: values.tint) { set("tint", $0.json) }
                    Spacer(minLength: 0)
                }
            }.frame(minWidth: 220, alignment: .leading)
            VStack(alignment: .leading, spacing: 4) { maskControls; entryControls }.frame(minWidth: 220, alignment: .leading)
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                chips
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .top, spacing: 20) { controlColumns }
                    VStack(alignment: .leading, spacing: 10) { controlColumns }
                }
                HStack(spacing: 6) {
                    Button("Move left") { engine.zoneLayerMove(zone.id, layer: index, to: index - 1); select(index - 1) }
                        .disabled(index == 0)
                    Button("Move right") { engine.zoneLayerMove(zone.id, layer: index, to: index + 1); select(index + 1) }
                        .disabled(index >= zone.layers.count - 1)
                    Button("Remove layer") { engine.zoneLayerRemove(zone.id, layer: index) }
                }.buttonStyle(FlatButton(compact: true))
            }.padding(10)
        }
    }

    // The content list: a click picks (and reuses) an entry; the one drawn is lit.
    private var chips: some View {
        HStack(spacing: 4) {
            Text("Content").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
            ScrollView(.horizontal) {
                HStack(spacing: 4) {
                    ForEach(Array(layer.contents.enumerated()), id: \.offset) { i, c in
                        let on = i == values.content
                        Button(c.title(engine.media)) { set("content", c.json) }
                            .buttonStyle(.plain).font(Typo.ui(Typo.small))
                            .padding(.horizontal, 8).padding(.vertical, 3)
                            .background(RoundedRectangle(cornerRadius: radius).fill(on ? t.blue : t.surf2))
                            .foregroundStyle(on ? Color.white : t.fg)
                    }
                }
            }
        }
    }

    // MARK: Mask (ZON-06)

    private var maskKey: String {
        switch layer.maskKind {
        case "Shape": return layer.mask["shape"]?.string == "Ellipse" ? "Ellipse" : "Rect"
        default: return layer.maskKind
        }
    }
    private var invert: Bool { layer.mask["invert"]?.bool ?? false }
    private var softness: Double { layer.mask["softness"]?.double ?? 0 }

    private func setMask(_ key: String, softness s: Double? = nil, invert i: Bool? = nil, image: Int? = nil) {
        let inv = i ?? invert
        switch key {
        case "None": set("mask", ["kind": "None"])
        case "Below": set("mask", ["kind": "Below", "invert": inv])
        case "Image":
            guard let id = image ?? layer.mask["image"].flatMap({ $0.double }).map(Int.init) ?? engine.stills.first?.id else {
                return engine.say("No stills in the library: import one in Media first.")
            }
            set("mask", ["kind": "Image", "image": id, "invert": inv])
        default: set("mask", ["kind": "Shape", "shape": key, "softness": s ?? softness, "invert": inv])
        }
    }

    private var maskControls: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 6) {
                Text("Mask").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
                Menu([("None", "None"), ("Below", "Below"), ("Rect", "Rectangle"), ("Ellipse", "Ellipse"), ("Image", "Image")]
                    .first { $0.0 == maskKey }?.1 ?? "None") {
                    Button("None") { setMask("None") }
                    Button("Below") { setMask("Below") }
                    Button("Rectangle") { setMask("Rect") }
                    Button("Ellipse") { setMask("Ellipse") }
                    Button("Image") { setMask("Image") }
                }.menuStyle(.borderlessButton).fixedSize().font(Typo.ui(Typo.small))
                if maskKey != "None" {
                    Toggle("Invert", isOn: Binding(get: { invert }, set: { setMask(maskKey, invert: $0) }))
                        .toggleStyle(.checkbox).font(Typo.ui(Typo.small))
                }
            }
            if layer.maskKind == "Shape" {
                ParamSlider(title: "Softness", value: softness, range: 0...1, live: false, shown: { "\(Int(($0 * 100).rounded())) %" }) {
                    setMask(maskKey, softness: $0)
                }
            }
            if layer.maskKind == "Image" {
                let current = layer.mask["image"]?.double.map(Int.init)
                Picker("Image", selection: Binding(get: { current ?? -1 }, set: { setMask("Image", image: $0) })) {
                    ForEach(engine.stills) { Text($0.name).tag($0.id) }
                }.font(Typo.ui(Typo.small)).frame(maxWidth: 200)
            }
        }
    }

    // MARK: The entry drawn

    /// Edits a copy of the drawn entry and sends it as the layer's content: the engine lists it and picks it.
    private func change(_ e: ZoneContent, _ edit: (inout [String: Any]) -> Void) {
        var j = e.json
        edit(&j)
        set("content", j)
    }

    /// ZON-27: a Generator3's map, sent whole with the one value changed.
    private func map3(_ e: ZoneContent, _ key: String, _ v: Any) {
        change(e) { j in var m = (j["map"] as? [String: Any]) ?? [:]; m[key] = v; j["map"] = m }
    }

    private func centre(_ e: ZoneContent, _ c: [Double], _ k: Int, _ title: String) -> some View {
        ParamSlider(title: title, value: c[safe: k] ?? 0.5, range: 0...1, live: false) { v in
            var n = c; n[k] = v; map3(e, "centre", n)
        }
    }

    @ViewBuilder private func volumeControls(_ e: ZoneContent) -> some View {
        let m = e.map ?? ZoneMap()
        let c = (0..<3).map { m.centre[safe: $0] ?? 0.5 }
        let zoom = ParamSlider(title: "Zoom", value: m.zoom, range: 0.1...10, log: true, live: false) { map3(e, "zoom", $0) }
        let rep = ParamSlider(title: "Repeat", value: m.repeatCount, range: 1...16, live: false, format: "%.0f") { map3(e, "repeat", Int($0.rounded())) }
        switch e.source {
        case "Plane3":
            AngleWheel(title: "Pan", value: m.pan) { map3(e, "pan", $0) }
            AngleWheel(title: "Tilt", value: m.tilt) { map3(e, "tilt", $0) }
            zoom; rep
        case "Sphere":
            centre(e, c, 0, "Across"); centre(e, c, 1, "Deep"); centre(e, c, 2, "Up"); zoom; rep
        default: zoom   // Noise3
        }
    }

    @ViewBuilder private var entryControls: some View {
        if let e = drawn {
            switch e.kind {
            case "Video":
                HStack(spacing: 6) {
                    Text("Mode").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
                    Menu(e.mode ?? "Loop") {
                        ForEach(["Loop", "Once", "Bounce", "Hold"], id: \.self) { m in Button(m) { change(e) { $0["mode"] = m } } }
                    }.menuStyle(.borderlessButton).fixedSize().font(Typo.ui(Typo.small))
                }
            case "Solid":
                HStack(spacing: 6) {
                    Text("Colour").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
                    ColourWell(colour: e.colour ?? ZoneRGB()) { c in change(e) { $0["colour"] = c.json; $0["palette"] = nil } }
                }
            case "Generator", "Generator3":
                HStack(spacing: 6) {
                    Text("Colours").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
                    ForEach(0..<2, id: \.self) { k in
                        ColourWell(colour: e.colours[safe: k] ?? ZoneRGB()) { c in
                            change(e) { j in
                                var all = e.colours.map(\.json)
                                while all.count < 2 { all.append(ZoneRGB().json) }
                                all[k] = c.json
                                j["colours"] = all
                            }
                        }
                    }
                }
                if e.source == "Text" {
                    HStack(spacing: 6) {
                        Text("Text").font(Typo.ui(Typo.small)).foregroundStyle(t.fg2).frame(width: 52, alignment: .leading)
                        CommitField(text: e.map?.text ?? "", width: 150, sendsOnLeave: false) { s in
                            change(e) { j in var m = (j["map"] as? [String: Any]) ?? [:]; m["text"] = s; j["map"] = m }
                            return s
                        }.id(index)   // a draft goes when another layer is picked; sent on Return only, as Remove layer puts another layer at this index
                    }
                }
                if e.kind == "Generator3" { volumeControls(e) }
                if e.source == "Image" {
                    Picker("Image", selection: Binding(get: { e.map?.image ?? -1 }, set: { id in
                        change(e) { j in var m = (j["map"] as? [String: Any]) ?? [:]; m["image"] = id; j["map"] = m }
                    })) { ForEach(engine.stills) { Text($0.name).tag($0.id) } }
                        .font(Typo.ui(Typo.small)).frame(maxWidth: 200)
                }
            default: EmptyView()
            }
        }
    }
}

// MARK: - The browser

private struct Browser: View {
    let volume: Bool   // ZON-27: the chosen zone is a Volume
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(\.openWindow) private var openWindow

    private func thumb(_ b64: String?) -> NSImage? { b64.flatMap { Data(base64Encoded: $0) }.flatMap(NSImage.init(data:)) }

    var body: some View {
        PanelWindow(title: "Browser", framed: false, accessory: { EmptyView() }) {
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    section("Generators") {
                        LazyVGrid(columns: [GridItem(.flexible(), spacing: 6), GridItem(.flexible(), spacing: 6)], spacing: 6) {
                            tile("Solid", ComposerContent.solid)
                            ForEach(ComposerContent.generators, id: \.self) { tile($0, ComposerContent.generator($0)) }
                            if volume { ForEach(ComposerContent.volumeGenerators, id: \.self) { tile($0, ComposerContent.generator3($0)) } }
                        }
                    }
                    section("Stills", accessory: { importButton }) {
                        if engine.stills.isEmpty { Text("None in the library").font(Typo.ui(Typo.small)).foregroundStyle(t.fg3) }
                        LazyVGrid(columns: [GridItem(.flexible(), spacing: 6), GridItem(.flexible(), spacing: 6)], spacing: 6) {
                            ForEach(engine.stills) { im in
                                VStack(spacing: 2) {
                                    Group {
                                        if let ns = thumb(im.thumbnail) { Image(nsImage: ns).resizable().interpolation(.none).aspectRatio(contentMode: .fit) }
                                        else { Rectangle().fill(t.surf2) }
                                    }.frame(height: 56)
                                    Text(im.name).font(Typo.ui(Typo.small)).lineLimit(1)
                                }
                                .padding(4).background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
                                .onDrag { NSItemProvider(object: ComposerContent.json(ComposerContent.generator("Image", image: im.id)) as NSString) }
                                .mediaMenu(im)
                            }
                        }
                    }
                    section("Videos", accessory: { importButton }) {
                        if engine.videos.isEmpty { Text("None in the library").font(Typo.ui(Typo.small)).foregroundStyle(t.fg3) }
                        ForEach(engine.videos) { m in
                            HStack(spacing: 6) {
                                Group {
                                    if let ns = thumb(m.thumbnail) { Image(nsImage: ns).resizable().aspectRatio(contentMode: .fit) }
                                    else { Image(systemName: "film").foregroundStyle(t.fg3) }
                                }.frame(width: 40, height: 40).background(t.surf2)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(m.name).font(Typo.ui(Typo.small)).lineLimit(1)
                                    if m.missing { Text("missing").font(Typo.ui(Typo.small)).foregroundStyle(t.red) }
                                }
                                Spacer(minLength: 0)
                            }
                            .padding(4).background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
                            .onDrag { NSItemProvider(object: ComposerContent.json(ComposerContent.video(m.id)) as NSString) }
                            .mediaMenu(m)
                        }
                    }
                    section("Sources", accessory: { importButton }) {
                        let kept = engine.media.filter { $0.kind == "Source" }
                        if kept.isEmpty { Text("None in the library").font(Typo.ui(Typo.small)).foregroundStyle(t.fg3) }
                        ForEach(kept) { m in
                            HStack(spacing: 6) {
                                Image(systemName: "antenna.radiowaves.left.and.right").foregroundStyle(m.live ? t.fg : t.fg3)
                                Text(m.name).font(Typo.ui(Typo.small)).lineLimit(1)
                                Spacer(minLength: 0)
                                Text(m.live ? "live" : "off").font(Typo.ui(Typo.small)).foregroundStyle(m.live ? t.fg2 : t.fg3)
                            }
                            .padding(6).background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
                            .onDrag { NSItemProvider(object: ComposerContent.json(ComposerContent.ndi(m.ndiName)) as NSString) }
                            .mediaMenu(m)
                        }
                    }
                    section("NDI") { ndiSection }
                }.padding(8)
            }
        }
        // ZON-14: look for sources while the Browser is on screen, every 2 s.
        .task {
            while !Task.isCancelled {
                engine.ndiSources()
                try? await Task.sleep(nanoseconds: 2_000_000_000)
            }
        }
    }

    private var importButton: some View {
        Button("Import…") { importMedia(engine) }.buttonStyle(FlatButton(compact: true))
            .disabled(engine.mac1 != nil).help(engine.mac1.map { "Do this on \($0)" } ?? "")   // LNK-12
    }

    @ViewBuilder private var ndiSection: some View {
        let small = Typo.ui(Typo.small)
        if !engine.ndi.available {
            Text("Install the NDI runtime to use NDI sources").font(small).foregroundStyle(t.fg3)
        } else if engine.ndi.sources.isEmpty {
            Text("No NDI sources found").font(small).foregroundStyle(t.fg3)
        }
        ForEach(engine.ndi.sources, id: \.self) { name in
            HStack(spacing: 6) {
                Image(systemName: "antenna.radiowaves.left.and.right").foregroundStyle(t.fg3)
                Text(name).font(small).lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(6).background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
            .onDrag { NSItemProvider(object: ComposerContent.json(ComposerContent.ndi(name)) as NSString) }
        }
        Text("NDI® is a registered trademark of Vizrt NDI AB").font(small).foregroundStyle(t.fg3)
        if let url = URL(string: "https://ndi.video") { Link("ndi.video", destination: url).font(small) }
    }

    private func section<C: View, A: View>(_ title: String, @ViewBuilder accessory: () -> A = { EmptyView() }, @ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(title.uppercased()).font(Typo.legend(Typo.small, .semibold)).foregroundStyle(t.fg2)
                Spacer(minLength: 0)
                accessory()
            }
            content()
        }
    }

    private func tile(_ title: String, _ content: [String: Any]) -> some View {
        Text(title).font(Typo.ui(Typo.small)).frame(maxWidth: .infinity).padding(.vertical, 12)
            .background(RoundedRectangle(cornerRadius: radius).fill(t.surf2))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line2, lineWidth: hairline))
            .onDrag { NSItemProvider(object: ComposerContent.json(content) as NSString) }
    }
}

// MARK: - The library in the Composer and the Effect editor (FIX-31)

extension EngineClient {
    var stills: [MediaInfo] { media.filter { $0.kind == "Still" } }
    var videos: [MediaInfo] { media.filter { $0.kind == "Video" } }
}

/// Import… for the library: several files, any kind the library takes, sound too (a picker of stills only takes stills' types).
@MainActor func importMedia(_ engine: EngineClient, stillsOnly: Bool = false) {
    let panel = NSOpenPanel()
    var types: [UTType] = [.png, .jpeg, .heic, .tiff]
    if !stillsOnly { types += [.quickTimeMovie, .mpeg4Movie] + ["m4v", "wav", "aiff", "mp3", "m4a", "flac"].compactMap { UTType(filenameExtension: $0) } }
    panel.allowedContentTypes = types
    panel.allowsMultipleSelection = true
    if panel.runModal() == .OK { engine.mediaImport(paths: panel.urls.map(\.path)) }
}

private struct MediaMenu: ViewModifier {
    @Environment(EngineClient.self) private var engine
    @Environment(\.openWindow) private var openWindow
    let m: MediaInfo
    var stillsOnly = false

    func body(content: Content) -> some View {
        content.contextMenu {
            // LNK-12 (FIX-77): a menu shows no help, so the label says it
            Button(engine.mac1.map { "Import… — do this on \($0)" } ?? "Import…") { importMedia(engine, stillsOnly: stillsOnly) }
                .disabled(engine.mac1 != nil)
            Button(m.users.first.map { "Remove (used by \($0.label))" } ?? "Remove") { engine.mediaRemove(m.id) }
                .disabled(!m.users.isEmpty)
            Button("Show in Media") {
                openWindow(id: "media")
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                    NotificationCenter.default.post(name: Notification.Name("cmdmx.media.show"), object: nil, userInfo: ["media": m.id])
                }
            }
        }
    }
}

extension View {
    func mediaMenu(_ m: MediaInfo, stillsOnly: Bool = false) -> some View { modifier(MediaMenu(m: m, stillsOnly: stillsOnly)) }
}
