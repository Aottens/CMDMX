import AppKit
import SwiftUI

// Console mode (UI-26): native full screen with the Dock and menu bar auto-hidden and the display
// kept awake (UI-35). Quitting asks in every mode (UI-36). The choice lives in UserDefaults ("consoleMode").
// The engine is a separate process, but the app stops the one it started or adopted (REL-13).

private let consoleKey = "consoleMode"

final class AppDelegate: NSObject, NSApplicationDelegate {
    /// EZY-12: the app is in Easy mode (UIState keeps it); the SwiftUI adaptor hides this delegate from `NSApp.delegate`, so it is static.
    nonisolated(unsafe) static var easyOn = false

    func applicationDidFinishLaunching(_ notification: Notification) {
        MainActor.assumeIsolated { EasyMenus.observe() }   // EZY-12
        MainActor.assumeIsolated { if EngineClient.shared.linkConsole == nil { DaemonLauncher.shared.start() } }   // LNK-14: a remote app starts and adopts no engine
    }

    /// REL-13: the bundled engine stops with the app (frees the serial port for Lightkey).
    func applicationWillTerminate(_ notification: Notification) {
        MainActor.assumeIsolated { VizLauncher.shared.quitAll(); DaemonLauncher.shared.stop() }
    }

    /// Closing the only window quits (and so asks, UI-36), like Cmd+Q.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        // UI-38: locked, quitting refuses; with the engine offline nothing could unlock, so it asks as UI-36.
        let refused = MainActor.assumeIsolated { () -> Bool in
            let engine = EngineClient.shared
            guard engine.connection == .online else { return false }
            if engine.locked { engine.say("The console is locked. Unlock it to quit."); return true }
            if Self.easyOn { engine.say("Leave Easy to quit."); return true }   // EZY-12: offline it asks as UI-36
            return false
        }
        if refused { return .terminateCancel }
        let alert = NSAlert()
        alert.messageText = "Quit the app?"
        alert.informativeText = MainActor.assumeIsolated { () -> String in
            if let c = EngineClient.shared.linkConsole { return "This app operates \(c.name): \(c.name) keeps running, with its show and its output." }   // LNK-14
            return DaemonLauncher.shared.ownsEngine
                ? "The engine stops with the app: DMX output stops and the USB interface is free for another program."
                : "This app did not start the engine, so DMX keeps running."
        }
        alert.addButton(withTitle: "Quit")
        alert.addButton(withTitle: "Cancel")
        // Return must not quit by accident during a show: Cancel is the default button.
        alert.buttons.first?.keyEquivalent = ""
        alert.buttons.last?.keyEquivalent = "\r"
        let quit = alert.runModal() == .alertFirstButtonReturn
        if quit { PlanWindowMemory.quitting = true }   // PLN-30: the Plan window closing with the app stays "open"
        return quit ? .terminateNow : .terminateCancel
    }
}

/// Sits in front of SwiftUI's own window delegate: asks for the full-screen presentation options
/// and routes "close" through the quit confirmation; everything else is forwarded.
private final class ConsoleWindowDelegate: NSObject, NSWindowDelegate {
    weak var original: NSWindowDelegate?

    override func responds(to selector: Selector!) -> Bool {
        super.responds(to: selector) || (original?.responds(to: selector) ?? false)
    }

    override func forwardingTarget(for selector: Selector!) -> Any? {
        original?.responds(to: selector) == true ? original : nil
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        NSApp.terminate(nil)   // asks via applicationShouldTerminate
        return false
    }

    func window(_ window: NSWindow, willUseFullScreenPresentationOptions proposed: NSApplication.PresentationOptions)
        -> NSApplication.PresentationOptions {
        fullScreenOptions(easy: AppDelegate.easyOn)
    }
}

/// UI-26: console mode hides the Dock and menu bar until the pointer asks; EZY-12: Easy hides the Dock for good, the menu
/// bar still drops down on the pointer, with every item greyed but About, Quit and Leave Easy (`EasyMenus`).
private func fullScreenOptions(easy: Bool) -> NSApplication.PresentationOptions {
    easy ? [.fullScreen, .hideDock, .autoHideMenuBar, .disableHideApplication] : [.fullScreen, .autoHideDock, .autoHideMenuBar]
}

/// EZY-12: in Easy every menu item is disabled except About, Quit and Leave Easy; applied to SwiftUI's own menus too.
@MainActor enum EasyMenus {
    static let leaveEasyTitle = "Leave Easy…"
    private static var disabled = NSHashTable<NSMenuItem>.weakObjects()

    /// Re-walk on Easy changes and whenever a menu opens or gains items (SwiftUI rebuilds them on state changes).
    static func observe() {
        for name in [NSMenu.didBeginTrackingNotification, NSMenu.didAddItemNotification, NSMenu.didChangeItemNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated { if AppDelegate.easyOn { apply() } }
            }
        }
    }

    static func apply() {
        guard let main = NSApp.mainMenu else { return }
        walk(main, top: true)
    }

    private static func walk(_ menu: NSMenu, top: Bool) {
        let easy = AppDelegate.easyOn
        if menu.autoenablesItems == easy { menu.autoenablesItems = !easy }
        for item in menu.items {
            if let sub = item.submenu { walk(sub, top: false) }
            if top { continue }   // the bar's own titles stay clickable
            let keep = item.title.hasPrefix("About") || item.title == leaveEasyTitle
                || item.action == #selector(NSApplication.terminate(_:))
            if easy {
                if !keep, item.isEnabled { item.isEnabled = false; disabled.add(item) }
            } else if disabled.contains(item) {
                item.isEnabled = true; disabled.remove(item)
            }
        }
    }
}

/// Invisible view that finds the main window and makes it follow the console flag.
struct WindowConfigurator: NSViewRepresentable {
    let console: Bool
    /// EZY-12: Easy; `console` is already true then.
    var easy = false

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView {
        let view = WindowObserverView()
        view.onWindow = { [weak coordinator = context.coordinator] window in coordinator?.attach(window, console: console, easy: easy) }
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {
        context.coordinator.console = console
        if let window = view.window { context.coordinator.attach(window, console: console, easy: easy) }
    }

    private final class WindowObserverView: NSView {
        var onWindow: ((NSWindow) -> Void)?
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window { DispatchQueue.main.async { self.onWindow?(window) } }
        }
    }

    @MainActor
    final class Coordinator {
        var console = true
        private let delegate = ConsoleWindowDelegate()
        private var observers: [NSObjectProtocol] = []
        private var displayActivity: NSObjectProtocol?
        private var easy = false
        /// EZY-09: the other windows (Plan, Composer, Media) Easy ordered out; they come back when it ends.
        private var hidden: [NSWindow] = []

        func attach(_ window: NSWindow, console: Bool, easy: Bool) {
            self.console = console
            let easyChanged = easy != self.easy
            self.easy = easy
            // UI-35: console mode keeps the display awake; system sleep stays the engine's (OUT-38).
            if console, displayActivity == nil {
                displayActivity = ProcessInfo.processInfo.beginActivity(
                    options: .idleDisplaySleepDisabled, reason: "CMDMX console mode")
            } else if !console, let activity = displayActivity {
                ProcessInfo.processInfo.endActivity(activity)
                displayActivity = nil
            }
            if easyChanged {
                EasyMenus.apply()   // EZY-12
                if easy {
                    hidden = NSApp.windows.filter { $0 !== window && $0.isVisible && $0.canBecomeMain }
                    hidden.forEach { $0.orderOut(nil) }
                } else {
                    hidden.forEach { $0.orderFront(nil) }
                    hidden = []
                    window.makeKeyAndOrderFront(nil)
                }
                // Already full screen: the system asked the delegate only when it entered, so set the options now.
                if window.styleMask.contains(.fullScreen), console { NSApp.presentationOptions = fullScreenOptions(easy: easy) }
            }
            window.collectionBehavior.insert(.fullScreenPrimary)
            if window.delegate !== delegate {
                delegate.original = window.delegate
                window.delegate = delegate
            }
            if observers.isEmpty {
                // Leaving or entering full screen by hand (green button, Ctrl-Cmd-F) flips the flag,
                // so "console on" always means "full screen".
                let center = NotificationCenter.default
                observers = [
                    // EZY-12: while Easy forces full screen the toggle is not written; leaving full screen then goes back in.
                    center.addObserver(forName: NSWindow.didEnterFullScreenNotification, object: window, queue: .main) { [weak self] _ in
                        if MainActor.assumeIsolated({ self?.easy }) != true { UserDefaults.standard.set(true, forKey: consoleKey) }
                    },
                    center.addObserver(forName: NSWindow.didExitFullScreenNotification, object: window, queue: .main) { [weak self, weak window] _ in
                        if MainActor.assumeIsolated({ self?.easy }) == true {
                            DispatchQueue.main.async { if let window, !window.styleMask.contains(.fullScreen) { window.toggleFullScreen(nil) } }
                        } else {
                            UserDefaults.standard.set(false, forKey: consoleKey)
                        }
                    },
                ]
            }
            syncFullScreen(window)
        }

        /// AppKit ignores a full-screen toggle while a sheet is attached (EZY-13: the Leave Easy prompt is still closing
        /// when Easy ends), so it waits for the sheet to go.
        private func syncFullScreen(_ window: NSWindow) {
            guard console != window.styleMask.contains(.fullScreen) else { return }
            if window.attachedSheet != nil {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { [weak self, weak window] in
                    if let self, let window { self.syncFullScreen(window) }
                }
                return
            }
            window.toggleFullScreen(nil)
        }
    }
}
