import Foundation
#if canImport(AppIntents)
import AppIntents

@available(iOS 16.0, *)
struct EasyNetConnectIntent: AppIntent {
    static var title: LocalizedStringResource = "连接 EasyNet"
    static var description = IntentDescription("连接最近使用的 EasyNet VPN 服务器")
    static var openAppWhenRun: Bool = false

    func perform() async throws -> some IntentResult & ProvidesDialog {
        let controller = SystemVPNController(hostName: "ios-shortcut")
        _ = try await controller.connectLast()
        return .result(dialog: "EasyNet VPN 已连接")
    }
}

@available(iOS 16.0, *)
struct EasyNetDisconnectIntent: AppIntent {
    static var title: LocalizedStringResource = "断开 EasyNet"
    static var description = IntentDescription("断开当前 EasyNet VPN 连接")
    static var openAppWhenRun: Bool = false

    func perform() async throws -> some IntentResult & ProvidesDialog {
        let controller = SystemVPNController(hostName: "ios-shortcut")
        _ = await controller.disconnectStored()
        return .result(dialog: "EasyNet VPN 已断开")
    }
}
#endif
