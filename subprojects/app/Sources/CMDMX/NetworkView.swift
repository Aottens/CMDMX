import SwiftUI

// Network screen (LNK-16): renders `engine.link` and sends `link.set` / `link.off`.
// The daemon validates and refuses with a message; the checks here only spare a round trip.
// The password is never filled from the engine (it never sends it).

struct NetworkView: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @State private var password = ""
    @State private var port = ""
    @State private var problem: String?

    var body: some View {
        let link = engine.link
        HStack(alignment: .top, spacing: 8) {
            PanelWindow(title: "Network", framed: true, accessory: { EmptyView() }) {
                VStack(alignment: .leading, spacing: 8) {
                    if let mac1 = engine.mac1 {   // LNK-16: set on Mac 1 only
                        Text("Set on \(mac1)").font(Typo.ui(11)).foregroundStyle(t.fg2)
                    } else {
                        Text(status(link)).font(Typo.legend(Typo.large, .semibold))
                            .foregroundStyle(link.on ? t.green : t.fg2)
                        SecureField("Password", text: $password).textFieldStyle(.roundedBorder)
                        TextField("Port", text: $port).textFieldStyle(.roundedBorder).numberEntry()
                        HStack(spacing: 8) {
                            Button("Turn on") { turnOn() }.buttonStyle(FlatButton())
                            Button("Turn off") { problem = nil; engine.linkOff() }
                                .buttonStyle(FlatButton()).disabled(!link.on)
                        }
                        if let problem {
                            Text(problem).font(Typo.ui(11)).foregroundStyle(t.amber)
                        } else if let message = engine.lastMessage {
                            Text(message).font(Typo.ui(11)).foregroundStyle(t.amber)
                        }
                        Text("Plain WebSocket: the password and the show cross the network readable. Use it on your own network.")
                            .font(Typo.ui(11)).foregroundStyle(t.fg2)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(8)
            }
            .frame(width: 320)
            if link.on, engine.mac1 == nil {
                PanelWindow(title: "This Mac", framed: true, accessory: { EmptyView() }) {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(link.name).font(Typo.ui(13)).textSelection(.enabled)
                        ForEach(link.addresses, id: \.self) { address in
                            Text(link.port == 7322 ? address : "\(address):\(link.port)")
                                .font(Typo.ui(13)).textSelection(.enabled)
                        }
                        Text("Connected Macs").font(Typo.ui(11)).foregroundStyle(t.fg2)
                        if link.clients.isEmpty {
                            Text("None").font(Typo.ui(11)).foregroundStyle(t.fg2)
                        } else {
                            ForEach(link.clients, id: \.address) { c in
                                Text("\(c.name) · \(c.address)").font(Typo.ui(11))
                            }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(8)
                }
                .frame(width: 320)
            }
            Spacer(minLength: 0)
        }
        .padding(8)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(t.bg)
        .onAppear { if port.isEmpty { port = String(link.port) } }
        .onChange(of: link.port) { _, new in port = String(new) }
        .onChange(of: password) { _, _ in problem = nil; engine.clearMessage() }
        .onChange(of: port) { _, _ in problem = nil; engine.clearMessage() }
    }

    private func status(_ link: LinkState) -> String {
        guard link.on else { return "Off" }
        return "On · \(link.clients.count) \(link.clients.count == 1 ? "Mac" : "Macs") connected"
    }

    private func turnOn() {
        guard (8...64).contains(password.count) else { problem = "Password must be 8 to 64 characters."; return }
        guard let number = Int(port), (1024...65535).contains(number) else {
            problem = "Port must be a number from 1024 to 65535."; return
        }
        problem = nil
        engine.setLink(password: password, port: number)
        password = ""
    }
}
