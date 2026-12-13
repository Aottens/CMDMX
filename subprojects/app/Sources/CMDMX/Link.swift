import Combine
import Foundation
import Network
import Security
import SwiftUI

/// LNK-13, LNK-14: the console on another Mac this app operates. nil = this Mac's own engine.
struct LinkConsole: Codable, Equatable, Sendable {
    var host: String
    var port: Int
    var name: String
    var account: String { "\(host):\(port)" }

    static let defaultPort = 7322
    private static let key = "linkConsole"

    /// `192.168.1.20`, `192.168.1.20:7322`, `mac-mini.local[:port]`; nil on anything else (IPv4 and hostnames only for now).
    /// `name` is the typed text until the snapshot names the console.
    static func parse(_ text: String) -> LinkConsole? {
        let s = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let parts = s.split(separator: ":", omittingEmptySubsequences: false).map(String.init)
        guard parts.count <= 2, let host = parts.first, !host.isEmpty,
              host.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == ".") }) else { return nil }
        var port = defaultPort
        if parts.count == 2 {
            guard let p = Int(parts[1]), (1...65535).contains(p) else { return nil }
            port = p
        }
        return LinkConsole(host: host, port: port, name: s)
    }

    var url: URL? {
        var c = URLComponents()
        c.scheme = "ws"; c.host = host; c.port = port
        return c.url
    }

    static var saved: LinkConsole? {
        UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode(LinkConsole.self, from: $0) }
    }
    static func persist(_ console: LinkConsole) {
        if let data = try? JSONEncoder().encode(console) { UserDefaults.standard.set(data, forKey: key) }
    }
    static func forget() { UserDefaults.standard.removeObject(forKey: key) }

    /// This Mac's name for the login (LNK-03: 1 to 64 characters).
    static let thisMac: String = {
        let n = (Host.current().localizedName ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        return String((n.isEmpty ? "Mac" : n).prefix(64))
    }()

    /// LNK-03: the first message on the network listener.
    static func loginText(_ password: String) -> String? {
        let object: [String: Any] = ["v": EngineClient.protocolVersion, "cmd": "login", "password": password, "name": thisMac]
        return (try? JSONSerialization.data(withJSONObject: object)).flatMap { String(data: $0, encoding: .utf8) }
    }

    // LNK-13: the password lives in this Mac's Keychain, one generic password per console; never in UserDefaults.
    private static let service = "CMDMX link"
    private func query() -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: Self.service, kSecAttrAccount as String: account]
    }
    var password: String? {
        var q = query()
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let data = out as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }
    /// FIX-74/LNK-14: the Keychain may prompt the user; read it off the main actor so the window still appears.
    func loadPassword() async -> String? { await Task.detached { self.password }.value }
    func savePassword(_ password: String) {
        let data = Data(password.utf8)
        if SecItemUpdate(query() as CFDictionary, [kSecValueData as String: data] as CFDictionary) == errSecItemNotFound {
            var add = query()
            add[kSecValueData as String] = data
            SecItemAdd(add as CFDictionary, nil)
        }
    }
}

/// LNK-13: the consoles Bonjour finds. Runs only while the Connect sheet is open (UI-70).
@MainActor
final class LinkBrowser: ObservableObject {
    struct Found: Identifiable {
        let id: String   // the Bonjour instance name = Mac 1's computer name
        let endpoint: NWEndpoint
        let version: Int?
        var compatible: Bool { version == EngineClient.protocolVersion }
    }
    @Published private(set) var found: [Found] = []
    private var browser: NWBrowser?

    func start() {
        guard browser == nil else { return }
        let b = NWBrowser(for: .bonjourWithTXTRecord(type: "_cmdmx._tcp", domain: nil), using: .tcp)
        b.browseResultsChangedHandler = { [weak self] results, _ in
            let list = results.compactMap { r -> Found? in
                guard case let .service(name, _, _, _) = r.endpoint else { return nil }
                var v: Int?
                if case let .bonjour(txt) = r.metadata { v = txt["v"].flatMap { Int($0) } }
                return Found(id: name, endpoint: r.endpoint, version: v)
            }.sorted { $0.id < $1.id }
            Task { @MainActor in self?.found = list }
        }
        b.start(queue: .main)
        browser = b
    }

    func stop() { browser?.cancel(); browser = nil; found = [] }

    private final class Once: @unchecked Sendable {
        private var done = false
        private let lock = NSLock()
        func finish(_ c: CheckedContinuation<LinkConsole?, Never>, _ value: LinkConsole?, _ conn: NWConnection) {
            lock.lock(); defer { lock.unlock() }
            guard !done else { return }
            done = true
            conn.cancel()
            c.resume(returning: value)
        }
    }

    /// An IPv4 address and port for a found console (the listener is IPv4 only for now); nil after 5 s or on failure.
    static func resolve(_ found: Found) async -> LinkConsole? {
        let params = NWParameters.tcp
        (params.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options)?.version = .v4
        let conn = NWConnection(to: found.endpoint, using: params)
        let once = Once()
        return await withCheckedContinuation { c in
            conn.stateUpdateHandler = { state in
                switch state {
                case .ready:
                    if case let .hostPort(host, port)? = conn.currentPath?.remoteEndpoint, case let .ipv4(a) = host,
                       let address = "\(a)".split(separator: "%").first {
                        once.finish(c, LinkConsole(host: String(address), port: Int(port.rawValue), name: found.id), conn)
                    } else { once.finish(c, nil, conn) }
                case .failed, .cancelled: once.finish(c, nil, conn)
                default: break
                }
            }
            conn.start(queue: .global())
            DispatchQueue.global().asyncAfter(deadline: .now() + 5) { once.finish(c, nil, conn) }
        }
    }
}

/// LNK-13: File › Connect to a Mac…
struct ConnectSheet: View {
    @EnvironmentObject private var engine: EngineClient
    @Environment(\.dismiss) private var dismiss
    @StateObject private var browser = LinkBrowser()
    let prefill: String?
    @State private var selected: String?
    @State private var address = ""
    @State private var password = ""
    @State private var busy = false
    @State private var error: String?

    private var found: LinkBrowser.Found? { browser.found.first { $0.id == selected } }
    private var canConnect: Bool {
        !busy && !password.isEmpty && (found != nil || !address.trimmingCharacters(in: .whitespaces).isEmpty)
    }

    /// The saved password of the console this sheet points at (a list row is known by its name only).
    private func fillPassword() {
        guard password.isEmpty, !(engine.linkNeedsPassword && engine.linkError != nil) else { return }   // LNK-14 (FIX-76): a refused password is not filled back in
        let saved = LinkConsole.saved
        let target = found.map { f in saved.flatMap { $0.name == f.id ? $0 : nil } } ?? LinkConsole.parse(address)
        Task {
            if let p = await target?.loadPassword(), password.isEmpty { password = p }
        }
    }

    private func connect() {
        busy = true; error = nil
        Task {
            var console: LinkConsole?
            if let f = found {
                console = await LinkBrowser.resolve(f)
                if console == nil { error = "Could not reach \(f.id)" }
            } else {
                console = LinkConsole.parse(address)
                if console == nil { error = "Not an address: use 192.168.1.20 or 192.168.1.20:7322" }
            }
            if let console {
                error = await engine.connect(to: console, password: password)
                if error == nil { dismiss() }
            }
            busy = false
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Connect to a Mac").font(.headline)
            if browser.found.isEmpty {
                Text("No console found on the network. Type its address below.").foregroundStyle(.secondary)
            }
            ForEach(browser.found) { f in
                Button { selected = selected == f.id ? nil : f.id } label: {
                    HStack {
                        Image(systemName: selected == f.id ? "checkmark.circle.fill" : "circle")
                        Text(f.id)
                        if !f.compatible { Text("another release").foregroundStyle(.secondary) }
                        Spacer()
                    }.contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(!f.compatible || busy)
                .opacity(f.compatible ? 1 : 0.45)
            }
            TextField("192.168.1.20 or 192.168.1.20:7322", text: $address)
                .textFieldStyle(.roundedBorder)
                .disabled(found != nil || busy)
            SecureField("Password", text: $password)
                .textFieldStyle(.roundedBorder)
                .disabled(busy)
            if let error { Text(error).foregroundStyle(.red) }
            HStack {
                if busy { ProgressView().controlSize(.small); Text("Connecting…").foregroundStyle(.secondary) }
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Connect") { connect() }.keyboardShortcut(.defaultAction).disabled(!canConnect)
            }
        }
        .padding(16)
        .frame(width: 460)
        .onAppear {
            browser.start()
            if let prefill { address = prefill }
            if engine.linkNeedsPassword, let e = engine.linkError { error = e }   // LNK-14 (FIX-76): show the refusal, password stays empty
            fillPassword()
        }
        .onDisappear { browser.stop() }
        .onChange(of: selected) { _, _ in fillPassword() }
        .onChange(of: address) { _, _ in fillPassword() }
    }
}
