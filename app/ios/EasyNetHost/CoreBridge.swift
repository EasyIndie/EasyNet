import Foundation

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
