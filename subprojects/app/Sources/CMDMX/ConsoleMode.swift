import AppKit
import SwiftUI

// Console mode (UI-26): native full screen with the Dock and menu bar auto-hidden and the display
// kept awake (UI-35). Quitting asks in every mode (UI-36). The choice lives in UserDefaults ("consoleMode").
// The engine is a separate process, but the app stops the one it started or adopted (REL-13).

private let consoleKey = "consoleMode"

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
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
            guard engine.locked, engine.connection == .online else { return false }
            engine.say("The console is locked. Unlock it to quit.")
            return true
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
        [.fullScreen, .autoHideDock, .autoHideMenuBar]
    }
}

/// Invisible view that finds the main window and makes it follow the console flag.
struct WindowConfigurator: NSViewRepresentable {
    let console: Bool

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView {
        let view = WindowObserverView()
        view.onWindow = { [weak coordinator = context.coordinator] window in coordinator?.attach(window, console: console) }
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {
        context.coordinator.console = console
        if let window = view.window { context.coordinator.attach(window, console: console) }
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

        func attach(_ window: NSWindow, console: Bool) {
            self.console = console
            // UI-35: console mode keeps the display awake; system sleep stays the engine's (OUT-38).
            if console, displayActivity == nil {
                displayActivity = ProcessInfo.processInfo.beginActivity(
                    options: .idleDisplaySleepDisabled, reason: "CMDMX console mode")
            } else if !console, let activity = displayActivity {
                ProcessInfo.processInfo.endActivity(activity)
                displayActivity = nil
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
                    center.addObserver(forName: NSWindow.didEnterFullScreenNotification, object: window, queue: .main) { _ in
                        UserDefaults.standard.set(true, forKey: consoleKey)
                    },
                    center.addObserver(forName: NSWindow.didExitFullScreenNotification, object: window, queue: .main) { _ in
                        UserDefaults.standard.set(false, forKey: consoleKey)
                    },
                ]
            }
            if console != window.styleMask.contains(.fullScreen) { window.toggleFullScreen(nil) }
        }
    }
}
