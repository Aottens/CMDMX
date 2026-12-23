import SwiftUI
import CoreImage.CIFilterBuiltins

// Remote screen (RMT-15, RMT-31): renders `engine.remote`; the phone's patch page and the Easy page for tablets, each
// with its own password and switch on one port.
// The engine validates and refuses with a message; the checks here only spare a round trip.
// The password is never filled from the engine (it never sends it).

struct RemoteView: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @State private var username = ""
    @State private var password = ""
    @State private var easyPassword = ""
    @State private var port = ""
    @State private var problem: String?
    @State private var easyProblem: String?

    var body: some View {
        let remote = engine.remote
        let easy = remote.easy ?? .init()
        ScrollView([.horizontal, .vertical]) {
            if let mac1 = engine.mac1 {   // LNK-16: set on Mac 1 only
                Text("Set on \(mac1)").font(Typo.ui(11)).foregroundStyle(t.fg2)
                    .frame(maxWidth: .infinity, alignment: .leading).padding(8)
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 8) {
                            Text("Port").font(Typo.ui()).foregroundStyle(t.fg2)
                            TextField("Port", text: $port).textFieldStyle(.roundedBorder).numberEntry().frame(width: 90)
                        }
                        if (remote.on || easy.on), Int(port) != remote.port {
                            Text("A new port disconnects every phone and tablet.")
                                .font(Typo.ui(11)).foregroundStyle(t.fg2)
                        }
                        if let message = engine.lastMessage {
                            Text(message).font(Typo.ui(11)).foregroundStyle(t.amber)
                        }
                        Text("Plain HTTP: the password crosses the network readable.")
                            .font(Typo.ui(11)).foregroundStyle(t.fg2)
                    }
                    .padding(.horizontal, 8)
                    HStack(alignment: .top, spacing: 8) {
                        PanelWindow(title: "Patch on a phone", framed: true, accessory: { EmptyView() }) {
                            VStack(alignment: .leading, spacing: 8) {
                                RemoteStatus(on: remote.on, clients: remote.clients, noun: "phone")
                                TextField("Username", text: $username).textFieldStyle(.roundedBorder)
                                SecureField("Password", text: $password).textFieldStyle(.roundedBorder)
                                HStack(spacing: 8) {
                                    Button("Turn on") { turnOn() }.buttonStyle(FlatButton())
                                    Button("Turn off") { problem = nil; engine.remoteOff() }
                                        .buttonStyle(FlatButton()).disabled(!remote.on)
                                }
                                if let problem { Text(problem).font(Typo.ui(11)).foregroundStyle(t.amber) }
                                if remote.on { RemoteAddresses(addresses: remote.addresses, port: remote.port, path: "") }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(8)
                        }
                        .frame(width: 320)
                        PanelWindow(title: "Easy on a tablet", framed: true, accessory: { EmptyView() }) {
                            VStack(alignment: .leading, spacing: 8) {
                                RemoteStatus(on: easy.on, clients: easy.clients, noun: "tablet")
                                if !engine.hasEasyView {
                                    Text("This show has no Easy view yet").font(Typo.ui(11)).foregroundStyle(t.fg2)
                                    Button("Edit Easy view") { ui.screen = .easy }.buttonStyle(FlatButton())
                                }
                                SecureField("Password", text: $easyPassword).textFieldStyle(.roundedBorder)
                                HStack(spacing: 8) {
                                    Button("Turn on") { turnOnEasy() }.buttonStyle(FlatButton())
                                    Button("Turn off") { easyProblem = nil; engine.remoteEasyOff() }
                                        .buttonStyle(FlatButton()).disabled(!easy.on)
                                }
                                if let easyProblem { Text(easyProblem).font(Typo.ui(11)).foregroundStyle(t.amber) }
                                if easy.on { RemoteAddresses(addresses: remote.addresses, port: remote.port, path: "/easy") }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(8)
                        }
                        .frame(width: 320)
                    }
                }
                .padding(8)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(t.bg)
        .onAppear { prefill(remote) }
        .onChange(of: remote) { _, new in prefill(new) }
        // A login set elsewhere (another client, the engine restarted) shows as it is.
        .onChange(of: remote.port) { _, new in port = String(new) }
        .onChange(of: remote.username) { _, new in if let new { username = new } }
        .onChange(of: username) { _, _ in problem = nil; engine.clearMessage() }
        .onChange(of: password) { _, _ in problem = nil; engine.clearMessage() }
        .onChange(of: easyPassword) { _, _ in easyProblem = nil; engine.clearMessage() }
        .onChange(of: port) { _, _ in problem = nil; easyProblem = nil; engine.clearMessage() }
    }

    /// Fills only empty fields, so typing is never overwritten.
    private func prefill(_ remote: RemoteState) {
        if username.isEmpty, let name = remote.username { username = name }
        if port.isEmpty { port = String(remote.port) }
    }

    private func turnOn() {
        guard !username.isEmpty, !password.isEmpty else { problem = "Username and password are required."; return }
        guard let number = Int(port), (1024...65535).contains(number) else {
            problem = "Port must be a number from 1024 to 65535."; return
        }
        problem = nil
        engine.setRemoteLogin(username: username, password: password, port: number)
        password = ""
    }

    private func turnOnEasy() {
        guard (8...64).contains(easyPassword.count) else { easyProblem = "The password is 8 to 64 characters."; return }
        guard let number = Int(port), (1024...65535).contains(number) else {
            easyProblem = "Port must be a number from 1024 to 65535."; return
        }
        easyProblem = nil
        engine.setRemoteEasy(password: easyPassword, port: number)
        easyPassword = ""
    }
}

/// "On · 2 tablets connected" / "Off", shared by both panels.
private struct RemoteStatus: View {
    @Environment(\.theme) private var t
    let on: Bool, clients: Int, noun: String
    var body: some View {
        Text(on ? "On · \(clients) \(noun)\(clients == 1 ? "" : "s") connected" : "Off")
            .font(Typo.legend(Typo.large, .semibold)).foregroundStyle(on ? t.green : t.fg2)
    }
}

/// The addresses and the QR code of the first (the address only, never a password).
private struct RemoteAddresses: View {
    @Environment(\.theme) private var t
    let addresses: [String], port: Int, path: String
    var body: some View {
        if addresses.isEmpty {
            Text("No network address: is the Mac on the network?").font(Typo.ui(11)).foregroundStyle(t.amber)
        } else {
            let urls = addresses.map { "http://\($0):\(port)\(path)" }
            ForEach(urls, id: \.self) { Text($0).font(Typo.ui(13)).textSelection(.enabled) }
            if let first = urls.first, let image = Self.qr(first) {
                // Black on white with a quiet zone, so phones read it on the dark theme.
                Image(nsImage: image).interpolation(.none).resizable()
                    .frame(width: 180, height: 180).padding(12).background(Color.white)
            }
        }
    }

    static func qr(_ text: String) -> NSImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        guard let output = filter.outputImage else { return nil }
        let scaled = output.transformed(by: CGAffineTransform(scaleX: 8, y: 8))   // crisp modules
        let rep = NSCIImageRep(ciImage: scaled)
        let image = NSImage(size: rep.size)
        image.addRepresentation(rep)
        return image
    }
}
