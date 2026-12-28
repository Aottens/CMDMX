import AppKit
import AVFoundation
import AVKit
import SwiftUI
import UniformTypeIdentifiers

// MED-09: the Media window. The app holds no media logic: it shows `engine.media` and every change is a command.

struct MediaScreen: View {
    @AppStorage("dayTheme") private var day = false
    @Environment(EngineClient.self) private var engine

    var body: some View {
        let t: Theme = day ? .day : .dark
        return MediaWindow()
            .disabled(engine.locked)
            .accessibilityHidden(engine.locked)
            .overlay { if engine.locked { LockCover() } }
            .background(t.bg)
            .foregroundStyle(t.fg)
            .environment(\.theme, t)
            .preferredColorScheme(day ? .light : .dark)
    }
}

/// A muted, looping video on `AVPlayerView`; stopped when the view goes away (UI-70).
private struct VideoLoop: NSViewRepresentable {
    let url: URL
    final class Coordinator { var player: AVQueuePlayer?; var looper: AVPlayerLooper? }
    func makeCoordinator() -> Coordinator { Coordinator() }
    func makeNSView(context: Context) -> AVPlayerView {
        let v = AVPlayerView()
        v.controlsStyle = .minimal
        let player = AVQueuePlayer()
        player.isMuted = true
        context.coordinator.looper = AVPlayerLooper(player: player, templateItem: AVPlayerItem(url: url))
        context.coordinator.player = player
        v.player = player
        player.play()
        return v
    }
    func updateNSView(_ v: AVPlayerView, context: Context) {}
    static func dismantleNSView(_ v: AVPlayerView, coordinator: Coordinator) {
        coordinator.player?.pause()
        coordinator.looper?.disableLooping()
        v.player = nil
    }
}

private struct MediaWindow: View {
    @Environment(\.theme) private var t
    @Environment(\.openWindow) private var openWindow
    @Environment(EngineClient.self) private var engine

    @State private var tab = "All"
    @State private var search = ""
    @State private var tag: String?
    @State private var asList = false
    @State private var selection: Int?
    @State private var shown = true                 // the window is on screen: a video plays and a source is watched
    @State private var dropTargeted = false
    @State private var held: Int?                   // the zone whose preview this window retains
    @State private var renaming = false
    @State private var newName = ""
    @State private var tagText = ""
    @State private var stillImage: NSImage?

    /// Decoded thumbnails, once per entry (the thumbnail text is part of the key).
    private static let thumbs = NSCache<NSString, NSImage>()

    private var visible: [MediaInfo] {
        engine.media.filter { m in
            (tab == "All" || m.kind == ["Stills": "Still", "Videos": "Video", "Sources": "Source"][tab])
                && (search.isEmpty || m.name.localizedCaseInsensitiveContains(search))
                && (tag.map { m.tags.contains($0) } ?? true)
        }
    }
    private var selected: MediaInfo? { engine.media.first { $0.id == selection } }
    private var allTags: [String] { Array(Set(engine.media.flatMap(\.tags))).sorted() }
    private var url: (MediaInfo) -> URL? {
        { m in engine.mediaDir.map { URL(fileURLWithPath: $0).appendingPathComponent(m.file) } }
    }

    var body: some View {
        VStack(spacing: 0) {
            titleRow
            HLine()
            HStack(spacing: 0) {
                Group { if asList { list } else { grid } }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .overlay {   // FIX-232: say why the list is empty; clicks and drops pass through
                        if visible.isEmpty {
                            Text(engine.media.isEmpty ? "None in the library" : "No match").font(Typo.ui()).foregroundStyle(t.fg3)
                                .allowsHitTesting(false)
                        }
                    }
                VLine()
                detail.frame(width: 300)
            }
        }
        .overlay { if dropTargeted { Rectangle().strokeBorder(t.blue, lineWidth: 2) } }
        .onDrop(of: [.fileURL], isTargeted: $dropTargeted) { providers in
            Task { await importDropped(providers) }
            return true
        }
        .onAppear { engine.listShows() }
        .onDisappear { follow(nil) }
        .onReceive(NotificationCenter.default.publisher(for: Notification.Name("cmdmx.media.show"))) { n in
            guard let id = n.userInfo?["media"] as? Int else { return }
            tab = "All"; search = ""; tag = nil; selection = id
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didChangeOcclusionStateNotification)) { n in
            if let w = n.object as? NSWindow, w.title == "Media" { shown = w.occlusionState.contains(.visible) }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willCloseNotification)) { n in
            if (n.object as? NSWindow)?.title == "Media" { shown = false }
        }
        .onChange(of: previewZone, initial: true) { _, zone in follow(zone) }
        .task(id: stillKey) { stillImage = stillKey.flatMap { _ in selected.flatMap(url).flatMap { NSImage(contentsOf: $0) } } }
        .alert("Rename", isPresented: $renaming) {
            TextField("Name", text: $newName)
            Button("Rename") { if let id = selection, !newName.isEmpty { engine.mediaRename(id, name: newName) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    // MARK: Title row

    private var titleRow: some View {
        HStack(spacing: 8) {
            Picker("", selection: $tab) {
                ForEach(["All", "Stills", "Videos", "Sources"], id: \.self) { Text($0).tag($0) }
            }.pickerStyle(.segmented).labelsHidden().frame(width: 260)
            TextField("Search", text: $search).textFieldStyle(.roundedBorder).frame(width: 160)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 4) {
                    ForEach(allTags, id: \.self) { name in
                        Button(name) { tag = tag == name ? nil : name }
                            .buttonStyle(FlatButton(compact: true))
                            .opacity(tag == nil || tag == name ? 1 : 0.5)
                    }
                }
            }
            Spacer(minLength: 0)
            Picker("", selection: $asList) {
                Image(systemName: "square.grid.2x2").tag(false)
                Image(systemName: "list.bullet").tag(true)
            }.pickerStyle(.segmented).labelsHidden().frame(width: 70).help("Grid or list")
            Button("Import…", action: pickImport).buttonStyle(FlatButton(compact: true))
                .disabled(engine.mac1 != nil).help(engine.mac1.map { "Do this on \($0)" } ?? "")   // LNK-12
            if let c = engine.collect { Text("Collecting \(c.done)/\(c.total)").font(.caption).foregroundStyle(.secondary) }
            Button("Collect media…", action: pickCollect).buttonStyle(FlatButton(compact: true))
                .disabled(engine.collect != nil || engine.mac1 != nil)
                .help(engine.mac1.map { "Do this on \($0)" } ?? "")   // LNK-12
            Button("Remove unused") { engine.mediaRemoveUnused() }
                .buttonStyle(FlatButton(compact: true))
                .disabled(!engine.media.contains { $0.users.isEmpty })
        }
        .padding(.horizontal, 8).frame(height: 30)
    }

    private func pickCollect() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.prompt = "Collect"
        if panel.runModal() == .OK, let url = panel.url { engine.showCollect(path: url.path) }
    }

    private func pickImport() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.allowedContentTypes = [.png, .jpeg, .heic, .tiff, .quickTimeMovie, .mpeg4Movie, UTType("com.apple.m4v-video")].compactMap { $0 }
        if panel.runModal() == .OK, !panel.urls.isEmpty { engine.mediaImport(paths: panel.urls.map(\.path)) }
    }

    /// Every file dropped from Finder in one command; the daemon warns about the ones it refuses.
    private func importDropped(_ providers: [NSItemProvider]) async {
        var paths: [String] = []
        for p in providers {
            if let item = try? await p.loadItem(forTypeIdentifier: UTType.fileURL.identifier),
               let data = item as? Data, let u = URL(dataRepresentation: data, relativeTo: nil) { paths.append(u.path) }
        }
        if !paths.isEmpty, engine.mac1 == nil { engine.mediaImport(paths: paths) }   // LNK-12
    }

    // MARK: Grid and list

    private func thumb(_ m: MediaInfo) -> NSImage? {
        guard let b64 = m.thumbnail else { return nil }
        let key = "\(m.id)-\(m.sha256)-\(b64.count)" as NSString
        if let hit = Self.thumbs.object(forKey: key) { return hit }
        guard let data = Data(base64Encoded: b64), let img = NSImage(data: data) else { return nil }
        Self.thumbs.setObject(img, forKey: key)
        return img
    }

    private func badge(_ m: MediaInfo) -> (String, Color)? {
        if m.missing { return ("missing", t.red) }
        if m.kind == "Source" { return m.live ? ("live", t.green) : ("off", t.fg3) }
        return nil
    }

    private var grid: some View {
        ScrollView {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 110), spacing: 8)], spacing: 8) {
                ForEach(visible) { m in
                    VStack(spacing: 2) {
                        ZStack(alignment: .topTrailing) {
                            Group {
                                if let img = thumb(m) { Image(nsImage: img).resizable().scaledToFit() }
                                else { Image(systemName: m.kind == "Source" ? "dot.radiowaves.left.and.right" : m.kind == "Audio" ? "music.note" : "photo").foregroundStyle(t.fg3) }
                            }
                            .frame(width: 96, height: 96).background(Color.black)
                            if let (text, colour) = badge(m) {
                                Text(text).font(Typo.mono(Typo.small)).padding(.horizontal, 3).background(colour).foregroundStyle(.white)
                            }
                        }
                        .overlay(Rectangle().strokeBorder(selection == m.id ? t.blue : t.line, lineWidth: selection == m.id ? 2 : 1))
                        Text(m.name).font(Typo.ui()).lineLimit(1)
                    }
                    .contentShape(Rectangle())
                    .onTapGesture { selection = m.id }
                    .onDrag { drag(m) }
                }
            }.padding(8)
        }
    }

    private var list: some View {
        // The drag sits on the row, not on the name: an .onDrag on a cell eats the click that selects the row.
        Table(of: MediaInfo.self, selection: $selection) {
            TableColumn("Name") { m in Text(m.name) }
            TableColumn("Kind") { m in Text(m.kind) }.width(60)
            TableColumn("Size") { m in Text(sizeText(m)) }.width(90)
            TableColumn("Length") { m in Text(m.kind == "Video" || m.kind == "Audio" ? clock(m.duration) : "") }.width(60)
            TableColumn("Used by") { m in Text(m.users.isEmpty ? "" : String(m.users.count)) }.width(60)
        } rows: {
            ForEach(visible) { m in TableRow(m).itemProvider { drag(m) } }
        }
    }

    private func drag(_ m: MediaInfo) -> NSItemProvider {
        let content: [String: Any]
        switch m.kind {
        case "Video": content = ComposerContent.video(m.id)
        case "Source": content = ComposerContent.ndi(m.ndiName)
        case "Audio": return NSItemProvider()
        default: content = ComposerContent.generator("Image", image: m.id)
        }
        return NSItemProvider(object: ComposerContent.json(content) as NSString)
    }

    private func sizeText(_ m: MediaInfo) -> String {
        if m.bytes >= 1_000_000 { return String(format: "%.1f MB", Double(m.bytes) / 1_000_000) }
        if m.bytes > 0 { return "\(m.bytes / 1000) kB" }
        return m.width > 0 ? "\(m.width) × \(m.height)" : ""
    }
    private func clock(_ s: Double) -> String { String(format: "%d:%02d", Int(s) / 60, Int(s) % 60) }

    // MARK: Detail

    /// The zone whose live picture shows a selected source: the first Layer user.
    private var previewZone: Int? {
        guard shown, let m = selected, m.kind == "Source" else { return nil }
        return m.users.first { $0.kind == "Layer" && $0.zone != nil }?.zone
    }
    private func follow(_ zone: Int?) {
        guard zone != held else { return }
        if let h = held { engine.liveZones.release(h) }
        if let z = zone { engine.liveZones.retain(z) }
        held = zone
    }

    private var stillKey: String? {
        guard shown, let m = selected, m.kind == "Still", !m.missing else { return nil }
        return "\(m.id)-\(m.sha256)-\(engine.mediaDir ?? "")"
    }

    @ViewBuilder private var detail: some View {
        if let m = selected {
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    preview(m).frame(maxWidth: .infinity).frame(height: 170).background(Color.black)
                    Text(m.name).font(Typo.legend(Typo.body, .semibold)).lineLimit(2)
                    facts(m)
                    usedBy(m)
                    HLine()
                    tags(m)
                    actions(m)
                }.padding(8)
            }
        } else {
            Text("Choose an entry.").font(Typo.ui()).foregroundStyle(t.fg3).frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    @ViewBuilder private func preview(_ m: MediaInfo) -> some View {
        if !shown || m.missing {
            Text(m.missing ? "missing" : "").foregroundStyle(t.red)
        } else if m.kind == "Video", let u = url(m) {
            VideoLoop(url: u).id("\(m.id)-\(m.sha256)")
        } else if m.kind == "Source" {
            if let zone = previewZone {
                LivePicture(subject: engine.liveZones.subject(zone), pick: .layer(m.users.first { $0.zone == zone }?.layer ?? 0))
            } else {
                VStack(spacing: 4) {
                    Text(m.live ? "live" : "off").foregroundStyle(m.live ? t.green : t.fg3)
                    Text("Not used by a layer").font(Typo.ui()).foregroundStyle(t.fg3)
                }
            }
        } else if let img = stillImage ?? thumb(m) {
            Image(nsImage: img).resizable().scaledToFit()
        }
    }

    private func facts(_ m: MediaInfo) -> some View {
        let rows: [(String, String)] = [
            ("Kind", m.kind), ("File", m.file), ("Size", m.bytes > 0 ? sizeText(m) : ""),
            ("W × H", m.width > 0 ? "\(m.width) × \(m.height)" : ""),
            ("Length", m.kind == "Video" || m.kind == "Audio" ? clock(m.duration) : ""), ("fps", m.fps > 0 ? String(format: "%g", m.fps) : ""),
            ("Codec", m.codec), ("NDI name", m.ndiName), ("sha256", String(m.sha256.prefix(12))),
        ].filter { !$0.1.isEmpty }
        return VStack(alignment: .leading, spacing: 2) {
            ForEach(rows, id: \.0) { r in
                HStack(alignment: .top) {
                    Text(r.0).foregroundStyle(t.fg3).frame(width: 64, alignment: .leading)
                    Text(r.1).textSelection(.enabled).lineLimit(2)
                }.font(Typo.mono(Typo.small))
            }
        }
    }

    private func usedBy(_ m: MediaInfo) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("USED BY").font(Typo.legend(Typo.small, .semibold)).foregroundStyle(t.fg3)
            if m.users.isEmpty { Text("Nothing").font(Typo.ui()).foregroundStyle(t.fg3) }
            ForEach(Array(m.users.enumerated()), id: \.offset) { _, u in
                if (u.kind == "Layer" || u.kind == "Mask"), let zone = u.zone {
                    Button(u.label) { openComposer(zone: zone, layer: u.layer) }.buttonStyle(.link)
                } else {
                    Text(u.label).font(Typo.ui())
                }
            }
        }
    }

    private func openComposer(zone: Int, layer: Int?) {
        openWindow(id: "composer")
        var info: [String: Int] = ["zone": zone]
        if let layer { info["layer"] = layer }
        // The Composer may only just have opened: it listens once it is on screen.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
            NotificationCenter.default.post(name: Notification.Name("cmdmx.composer.select"), object: nil, userInfo: info)
        }
    }

    private func tags(_ m: MediaInfo) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("TAGS").font(Typo.legend(Typo.small, .semibold)).foregroundStyle(t.fg3)
            TextField("comma, separated", text: $tagText)
                .textFieldStyle(.roundedBorder)
                .onSubmit {
                    engine.mediaTag(m.id, tags: tagText.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty })
                }
                .id(m.id)
                .onAppear { tagText = m.tags.joined(separator: ", ") }
                .onChange(of: m.id) { _, _ in tagText = m.tags.joined(separator: ", ") }
                .onChange(of: m.tags) { _, tags in tagText = tags.joined(separator: ", ") }
        }
    }

    private func actions(_ m: MediaInfo) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Button("Rename") { newName = m.name; renaming = true }
                Button("Replace…") { replace(m) }.disabled(m.kind == "Source" || engine.mac1 != nil)
                    .help(engine.mac1.map { "Do this on \($0)" } ?? "")   // LNK-12
                Button("Reveal in Finder") {
                    if let u = url(m) { NSWorkspace.shared.activateFileViewerSelecting([u]) }
                }.disabled(m.kind == "Source" || url(m) == nil || engine.mac1 != nil)
                    .help(engine.mac1.map { "Do this on \($0)" } ?? "")   // LNK-12
            }
            Button("Remove") { engine.mediaRemove(m.id); selection = nil }
                .disabled(!m.users.isEmpty)
                .help(m.users.first.map { "Used by \($0.label)" } ?? "Remove from the library")
            if let first = m.users.first {
                Text("Used by \(first.label)").font(Typo.ui()).foregroundStyle(t.fg3)
            }
        }.buttonStyle(FlatButton(compact: true))
    }

    private func replace(_ m: MediaInfo) {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        switch m.kind {
        case "Video": panel.allowedContentTypes = [.quickTimeMovie, .mpeg4Movie, UTType("com.apple.m4v-video")].compactMap { $0 }
        case "Audio": panel.allowedContentTypes = [.wav, .aiff, .mp3, .mpeg4Audio, UTType("org.xiph.flac")].compactMap { $0 }
        default: panel.allowedContentTypes = [.png, .jpeg, .heic, .tiff]
        }
        if panel.runModal() == .OK, let u = panel.url { engine.mediaReplace(m.id, path: u.path) }
    }
}
