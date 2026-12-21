import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// Entry point. The app is a thin client: it renders what the engine reports
/// and sends commands back. No lighting logic lives here (see
/// subprojects/app/INTERFACE.md and CLAUDE.md).
@main
struct CMDMXApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    // Held, not observed (UI-70): an observed engine re-evaluates this body, and with it rebuilds the Console menu,
    // on every engine change. The views observe what they show; the menu observes UIState only.
    private let engine = EngineClient.shared
    // Here, not in MainScreen, so the Console menu (UI-86) reaches the same state.
    @State private var ui = UIState()
    @State private var line = TokenLine()

    init() {
        // Console mode is on by default (UI-26); the theme starts dark (UI-02).
        UserDefaults.standard.register(defaults: ["consoleMode": true, "dayTheme": false, "keypadVisible": true])
        // `swift run` launches us without an app bundle; make sure we still get
        // a menu bar, a Dock icon and keyboard focus.
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.activate(ignoringOtherApps: true)
    }

    var body: some Scene {
        // One window only: the main screen.
        Window("CMDMX", id: "main") {
            MainScreen()
                .environmentObject(ui)
                .environmentObject(line)
                .environmentObject(engine)
                .environmentObject(engine.live)
                .environmentObject(engine.livePlaybacks)
                .frame(minWidth: 1280, minHeight: 800)
        }
        .commands {
            ConsoleCommands(ui: ui, line: line, engine: engine)
            // LNK-13, LNK-14: operate another Mac's console.
            CommandGroup(after: .newItem) {
                ShowFileItems(engine: engine, ui: ui)
                Divider()
                Button("Connect to a Mac…") { ui.linkPrefill = nil; ui.linkOpen = true }
                UseLocalEngineItem(engine: engine)
                Divider()
                MvrItems(engine: engine, ui: ui)   // UI-103, UI-107, UI-108
            }
            // ZON-14: the standard About panel with NDI's trademark line and link in its credits.
            CommandGroup(replacing: .appInfo) {
                Button("About CMDMX") {
                    let credits = NSMutableAttributedString(string: "NDI® is a registered trademark of Vizrt NDI AB. ",
                                                            attributes: [.font: NSFont.systemFont(ofSize: 11)])
                    credits.append(NSAttributedString(string: "ndi.video", attributes: [
                        .font: NSFont.systemFont(ofSize: 11), .link: URL(string: "https://ndi.video") as Any]))
                    NSApplication.shared.orderFrontStandardAboutPanel(options: [.credits: credits])
                }
            }
            // EZY-12: the one way out of Easy from the menu; asks the code as the on-screen button does.
            CommandGroup(after: .appInfo) { LeaveEasyItem(ui: ui, engine: engine) }
            // UI-100: CMDMXVIZ from the Window menu, beside Plan, Composer and Media; works locked, no shortcut.
            CommandGroup(after: .windowList) {
                VizItem(engine: engine)   // LNK-12
            }
            // UI-55: replaces the default "CMDMX Help".
            CommandGroup(replacing: .help) {
                Button("CMDMX Manual") { engine.openManual() }.keyboardShortcut("?", modifiers: .command)
            }
        }
        .defaultSize(width: 1440, height: 900)
        .windowResizability(.contentMinSize)

        // PLN-28: the Plan in a window of its own; one only, `openWindow` brings an open one to the front.
        Window("Plan", id: "plan") {
            PlanScreen()
                .environmentObject(ui)
                .environmentObject(line)
                .environmentObject(engine)
                .environmentObject(engine.live)
                .environmentObject(engine.livePlaybacks)
                .frame(minWidth: 480, minHeight: 360)
        }
        .defaultSize(width: 1000, height: 700)
        .windowResizability(.contentMinSize)
        .keyboardShortcut("p", modifiers: [.command, .shift])   // PLN-28: SwiftUI's own Window › Plan item, ⇧⌘P

        // ZON-18: the Composer; a window of its own (⇧⌘Z is redo, UNDO-18).
        Window("Composer", id: "composer") {
            ComposerScreen()
                .environmentObject(engine)
                .environmentObject(ui)   // FIX-82: LockCover reads ui (UI-38, EZY-15)
                .frame(minWidth: 900, minHeight: 600)
        }
        .defaultSize(width: 1100, height: 700)
        .keyboardShortcut("z", modifiers: [.command, .option])

        // MED-09: the media library; one window, ⇧⌘M.
        Window("Media", id: "media") {
            MediaScreen()
                .environmentObject(engine)
                .environmentObject(ui)
                .frame(minWidth: 760, minHeight: 440)
        }
        .defaultSize(width: 1000, height: 640)
        .keyboardShortcut("m", modifiers: [.command, .shift])
    }
}

/// LNK-14: a view of its own, so the menu body does not observe the engine (UI-70).
private struct UseLocalEngineItem: View {
    @ObservedObject var engine: EngineClient
    var body: some View {
        Button("Use this Mac's engine") { engine.useLocalEngine() }.disabled(engine.linkConsole == nil)
    }
}

// SHW-17 (FIX-147): File › Open… and Save As… open the Show screen, as Show on the rail and Disk do.
private struct ShowFileItems: View {
    @ObservedObject var engine: EngineClient
    @ObservedObject var ui: UIState
    var body: some View {
        Button("Open…") { ui.screen = .show }.disabled(engine.locked || ui.easy)
        Button("Save As…") { ui.screen = .show }.disabled(engine.locked || ui.easy)
    }
}

/// UI-103, UI-107, UI-108: Import MVR… and Export MVR…; a view of its own so the menu body does not observe the engine (UI-70).
private struct MvrItems: View {
    @ObservedObject var engine: EngineClient
    let ui: UIState
    private var mvr: UTType? { UTType(filenameExtension: "mvr") }
    var body: some View {
        let here = engine.mac1 == nil
        Button(engine.mac1.map { "Import MVR… — do this on \($0)" } ?? "Import MVR…") {
            let panel = NSOpenPanel()
            panel.allowedContentTypes = mvr.map { [$0] } ?? []
            panel.allowsMultipleSelection = false
            guard panel.runModal() == .OK, let url = panel.url else { return }
            ui.mvrFile = url
            engine.readMvr(path: url.path, fresh: true)
        }.disabled(!here || engine.locked)
        Button(engine.mac1.map { "Export MVR… — do this on \($0)" } ?? "Export MVR…") {
            let panel = NSSavePanel()
            panel.allowedContentTypes = mvr.map { [$0] } ?? []
            panel.nameFieldStringValue = (engine.show.name.isEmpty ? "Show" : engine.show.name) + ".mvr"
            guard panel.runModal() == .OK, let url = panel.url else { return }
            engine.exportMvr(path: url.path)
        }.disabled(!here)
    }
}

private struct VizItem: View {
    @ObservedObject var engine: EngineClient
    var body: some View {
        // LNK-12 (FIX-77): a menu shows no help, so the label says it
        Button(engine.mac1.map { "CMDMXVIZ — do this on \($0)" } ?? "CMDMXVIZ") { VizLauncher.shared.open() }
            .disabled(engine.mac1 != nil)
    }
}

/// EZY-12: Leave Easy in the app menu, only while Easy is on; observes `ui` only (UI-70).
private struct LeaveEasyItem: View {
    @ObservedObject var ui: UIState
    let engine: EngineClient
    var body: some View {
        if ui.easy {
            Button(EasyMenus.leaveEasyTitle) {
                guard !engine.locked else { return }
                ui.leaveEasy(engine)
            }
        }
    }
}
