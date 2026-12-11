import AppKit
import Darwin

/// UI-100/101: starts the bundled CMDMXVIZ (Contents/Helpers) against this app's engine and quits it with the app.
/// A separate process; no lighting logic here.
@MainActor
final class VizLauncher {
    static let shared = VizLauncher()
    private let bundleID = "nl.colourmotion.dmx.viz"
    private var helperURL: URL { Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/CMDMXVIZ.app") }

    /// The running CMDMXVIZ instances that are this bundle's helper (not a copy elsewhere).
    private func running() -> [NSRunningApplication] {
        let me = helperURL.resolvingSymlinksInPath().standardizedFileURL
        return NSRunningApplication.runningApplications(withBundleIdentifier: bundleID).filter {
            $0.bundleURL?.resolvingSymlinksInPath().standardizedFileURL == me
        }
    }

    func open() {
        guard FileManager.default.fileExists(atPath: helperURL.path) else {
            EngineClient.shared.say("CMDMXVIZ is not in this build"); return
        }
        if let app = running().first { app.activate(); return }
        let config = NSWorkspace.OpenConfiguration()
        config.arguments = ["--ipc-port", String(EngineClient.ipcPort)]
        config.createsNewApplicationInstance = false
        config.activates = true
        NSWorkspace.shared.openApplication(at: helperURL, configuration: config) { _, error in
            if let error {
                Task { @MainActor in EngineClient.shared.say("CMDMXVIZ could not be started: \(error.localizedDescription)") }
            }
        }
    }

    /// UI-101: ask politely, wait up to 2 s, then force.
    func quitAll() {
        let apps = running()
        apps.forEach { $0.terminate() }
        // kill(pid, 0), not isTerminated: that one is updated on the main run loop, which this wait blocks.
        let alive = { (a: NSRunningApplication) in kill(a.processIdentifier, 0) == 0 }
        for _ in 0..<20 where apps.contains(where: alive) { usleep(100_000) }
        apps.filter(alive).forEach { $0.forceTerminate() }
    }
}
