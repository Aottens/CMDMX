import SwiftUI
import AppKit

// Assistant screen (AST-08): the switch that lets an assistant change the show, who is connected, and the lines
// that set up `cmdmx-mcp`. The engine owns the switch; this only shows it and sends `assistant.allow`.

struct AssistantView: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient

    private var path: String { Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/cmdmx-mcp").path }
    private var claudeCode: String { "claude mcp add cmdmx -- " + (path.contains(" ") ? "\"\(path)\"" : path) }
    private var claudeDesktop: String { "\"cmdmx\": { \"command\": \"\(path)\" }" }

    var body: some View {
        PanelWindow(title: "Assistant", framed: true, accessory: { EmptyView() }) {
            VStack(alignment: .leading, spacing: 10) {
                Toggle("Allow the assistant to change the show",
                       isOn: Binding(get: { engine.assistantAllowed }, set: { engine.assistantAllow($0) }))
                Text(engine.assistantConnected == 0 ? "No assistant connected"
                     : engine.assistantConnected == 1 ? "Assistant connected"
                     : "\(engine.assistantConnected) assistants connected")
                    .font(Typo.legend(Typo.large, .semibold))
                    .foregroundStyle(engine.assistantConnected == 0 ? t.fg2 : t.green)
                line("Claude Code", claudeCode)
                line("Claude Desktop (under mcpServers)", claudeDesktop)
                Text("See the manual page Programming with an assistant.")
                    .font(Typo.ui(11)).foregroundStyle(t.fg2)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(8)
        }
        .frame(width: 640)
        .padding(8)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(t.bg)
    }

    private func line(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(Typo.ui(11)).foregroundStyle(t.fg2)
            HStack(spacing: 8) {
                Text(text).font(Typo.mono(11)).textSelection(.enabled).lineLimit(2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Button("Copy") {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(text, forType: .string)
                }.buttonStyle(FlatButton())
            }
        }
    }
}

/// AST-08: the strip above the workspaces while an allowed assistant is connected; a small mark when it is not allowed.
struct AssistantBanner: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient

    var body: some View {
        if engine.assistantConnected > 0 {
            if engine.assistantAllowed {
                HStack(spacing: 8) {
                    Text("Assistant may change the show").font(Typo.legend(Typo.large, .semibold))
                    Spacer(minLength: 0)
                    Button("Off") { engine.assistantAllow(false) }.buttonStyle(FlatButton())
                }
                .foregroundStyle(Color.black)
                .padding(.horizontal, 8).frame(height: 22)
                .background(t.amber)
            } else {
                HStack {
                    Text("Assistant connected").font(Typo.ui(10)).foregroundStyle(t.fg2)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 8).frame(height: 14)
            }
        }
    }
}
