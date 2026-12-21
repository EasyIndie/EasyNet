import Foundation
import Security

/// Thin Swift wrapper around the Rust mobile bridge (`easynet_call`).
final class CoreBridge: @unchecked Sendable {
    static let shared = CoreBridge()

    let stateDir: String
    let sourceDir: String

    private init() {
        let fm = FileManager.default
        let support = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        let root = support.appendingPathComponent("EasyNet", isDirectory: true)
        let state = root.appendingPathComponent("state", isDirectory: true)
        let source = root.appendingPathComponent("source", isDirectory: true)
        let protection: [FileAttributeKey: Any] = [
            .posixPermissions: 0o700,
            .protectionKey: FileProtectionType.completeUntilFirstUserAuthentication,
        ]
        for dir in [root, state, source] {
            try? fm.createDirectory(at: dir, withIntermediateDirectories: true, attributes: protection)
            try? fm.setAttributes(protection, ofItemAtPath: dir.path)
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            var mutableDir = dir
            try? mutableDir.setResourceValues(values)
        }
        self.stateDir = state.path
        self.sourceDir = source.path
        copyBundledScripts(into: source, fileManager: fm)
        for dir in [root, state, source] {
            try? fm.setAttributes(protection, ofItemAtPath: dir.path)
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            var mutableDir = dir
            try? mutableDir.setResourceValues(values)
        }
        Self.installSecretKey()
        _ = try? call("state.migrate_secrets", [:])
    }

    private static func loadOrCreateSecretKey() -> Data? {
        let baseQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "com.easynet.app",
            kSecAttrAccount as String: "state-secret-key-v1",
        ]
        var query = baseQuery
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var item: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &item)
        if status == errSecSuccess, let data = item as? Data, data.count == 32 {
            return data
        }
        guard status == errSecItemNotFound else {
            NSLog("EasyNet: cannot read Keychain secret key (status \(status))")
            return nil
        }
        var bytes = [UInt8](repeating: 0, count: 32)
        guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess else {
            NSLog("EasyNet: cannot generate random secret key")
            return nil
        }
        let data = Data(bytes)
        var addQuery = baseQuery
        addQuery[kSecValueData as String] = data
        addQuery[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let addStatus = SecItemAdd(addQuery as CFDictionary, nil)
        if addStatus == errSecSuccess || addStatus == errSecDuplicateItem {
            return data
        }
        NSLog("EasyNet: cannot store Keychain secret key (status \(addStatus))")
        return nil
    }

    private static func installSecretKey() {
        guard let key = loadOrCreateSecretKey(), key.count == 32 else { return }
        let ok = key.withUnsafeBytes { raw -> Int32 in
            guard let base = raw.bindMemory(to: UInt8.self).baseAddress else { return 0 }
            return easynet_set_secret_key(base, UInt(key.count))
        }
        if ok != 1 {
            NSLog("EasyNet: Rust core rejected Keychain secret key")
        }
    }

    func call(_ method: String, _ args: [String: Any] = [:]) throws -> [String: Any] {
        let data = try JSONSerialization.data(withJSONObject: args, options: [])
        guard let argsJSON = String(data: data, encoding: .utf8) else {
            throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "cannot encode bridge arguments",
            ])
        }
        let pointer = method.withCString { methodPtr in
            argsJSON.withCString { argsPtr in
                stateDir.withCString { statePtr in
                    easynet_call(methodPtr, argsPtr, statePtr)
                }
            }
        }
        guard let pointer else {
            throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "EasyNet core returned no response",
            ])
        }
        defer { easynet_free_string(pointer) }
        let response = String(cString: pointer)
        guard let responseData = response.data(using: .utf8),
              let object = try JSONSerialization.jsonObject(with: responseData) as? [String: Any]
        else {
            throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "invalid response from EasyNet core",
            ])
        }
        if object["ok"] as? Bool == true {
            return object["result"] as? [String: Any] ?? [:]
        }
        let message = object["error"] as? String ?? "EasyNet core error"
        throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
            NSLocalizedDescriptionKey: message,
        ])
    }

    private final class EventBox {
        let onEvent: (String) -> Void
        init(_ onEvent: @escaping (String) -> Void) { self.onEvent = onEvent }
    }

    private static let bridgeEventCallback: @convention(c) (UnsafePointer<CChar>?, UnsafeMutableRawPointer?) -> Void = { pointer, context in
        guard let pointer, let context else { return }
        let text = String(cString: pointer)
        let box = Unmanaged<EventBox>.fromOpaque(context).takeUnretainedValue()
        box.onEvent(text)
    }

    func callWithEvents(
        _ method: String,
        _ args: [String: Any] = [:],
        onEvent: @escaping (String) -> Void
    ) throws -> [String: Any] {
        let data = try JSONSerialization.data(withJSONObject: args, options: [])
        guard let argsJSON = String(data: data, encoding: .utf8) else {
            throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "cannot encode bridge arguments",
            ])
        }
        let box = EventBox(onEvent)
        let boxPointer = Unmanaged.passUnretained(box).toOpaque()
        let pointer = method.withCString { methodPtr in
            argsJSON.withCString { argsPtr in
                stateDir.withCString { statePtr in
                    easynet_call_with_events(methodPtr, argsPtr, statePtr, Self.bridgeEventCallback, boxPointer)
                }
            }
        }
        guard let pointer else {
            throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "EasyNet core returned no response",
            ])
        }
        defer { easynet_free_string(pointer) }
        let response = String(cString: pointer)
        guard let responseData = response.data(using: .utf8),
              let object = try JSONSerialization.jsonObject(with: responseData) as? [String: Any]
        else {
            throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "invalid response from EasyNet core",
            ])
        }
        if object["ok"] as? Bool == true {
            return object["result"] as? [String: Any] ?? [:]
        }
        let message = object["error"] as? String ?? "EasyNet core error"
        throw NSError(domain: "EasyNetCore", code: 1, userInfo: [
            NSLocalizedDescriptionKey: message,
        ])
    }

    func callWithEventsAsync(
        _ method: String,
        _ args: [String: Any] = [:],
        onEvent: @escaping (String) -> Void
    ) async throws -> [String: Any] {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                do {
                    continuation.resume(returning: try self.callWithEvents(method, args, onEvent: onEvent))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func callAsync(_ method: String, _ args: [String: Any] = [:]) async throws -> [String: Any] {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                do {
                    continuation.resume(returning: try self.call(method, args))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private func copyBundledScripts(into source: URL, fileManager fm: FileManager) {
        let destination = source.appendingPathComponent("server", isDirectory: true)
        let candidates: [URL] = [
            Bundle.main.url(forResource: "server", withExtension: nil),
            Bundle.main.resourceURL?.appendingPathComponent("server"),
        ].compactMap { $0 }
        guard let bundled = candidates.first(where: {
            fm.fileExists(atPath: $0.appendingPathComponent("deploy.sh").path)
                || fm.fileExists(atPath: $0.appendingPathComponent("server/deploy.sh").path)
        }) else {
            NSLog("EasyNet: bundled scripts directory not found")
            return
        }
        let scriptsSource = fm.fileExists(atPath: bundled.appendingPathComponent("deploy.sh").path)
            ? bundled
            : bundled.appendingPathComponent("server")
        let bundledDeploy = scriptsSource.appendingPathComponent("deploy.sh")
        let currentDeploy = destination.appendingPathComponent("deploy.sh")
        if let bundledData = try? Data(contentsOf: bundledDeploy),
           let currentData = try? Data(contentsOf: currentDeploy),
           bundledData == currentData
        {
            return
        }
        do {
            try? fm.removeItem(at: destination)
            try fm.copyItem(at: scriptsSource, to: destination)
            markScriptsExecutable(destination, fileManager: fm)
        } catch {
            NSLog("EasyNet: cannot copy bundled scripts: \(error.localizedDescription)")
        }
    }

    private func markScriptsExecutable(_ directory: URL, fileManager fm: FileManager) {
        guard let enumerator = fm.enumerator(at: directory, includingPropertiesForKeys: nil) else { return }
        for case let url as URL in enumerator {
            var isDirectory: ObjCBool = false
            guard fm.fileExists(atPath: url.path, isDirectory: &isDirectory), !isDirectory.boolValue else {
                continue
            }
            let name = url.lastPathComponent
            if name.hasSuffix(".sh") || name == "easynet" || name == "install.sh" || name == "uninstall.sh" {
                try? fm.setAttributes([.posixPermissions: 0o755], ofItemAtPath: url.path)
            }
        }
    }
}
