import Foundation

@main
@MainActor
enum LifecycleTests {
    enum CaseName: String {
        case parse, structure, ports, nonce, refusal, size, endpoints, whitespace
    }

    static let nonce = "0123456789abcdef0123456789abcdef"
    static let alternate = "fedcba9876543210fedcba9876543210"
    static let exactConfig = [
        #"{"inbounds":[{"type":"socks","tag":"owned-socks","listen":"127.0.0.1","listen_port":31080}],"#,
        #""outbounds":[{"type":"direct","tag":"owned-direct"}],"route":{"rules":[{"inbound":["owned-socks"],"network":["tcp"],"ip_cidr":["127.0.0.1/32"],"#,
        #""port":[31081],"action":"route","outbound":"owned-direct"},{"action":"reject","method":"default","no_drop":true}]}}"#
    ].joined()
    static var active: CaseName = .parse
    static var count = 0

    static func input(_ socks: Int = 31080, _ echo: Int = 31081, _ token: String = nonce) -> Data {
        Data(#"{"version":1,"socks_port":\#(socks),"echo_port":\#(echo),"nonce":"\#(token)"}"#.utf8)
    }

    static func check(_ condition: @autoclosure () -> Bool) throws {
        count += 1
        guard condition() else { throw TestFailure.failed }
    }

    static func reject(_ data: Data, consumed: Set<String> = []) throws {
        count += 1
        do {
            _ = try parseEngineFixture(data, consumedNonces: consumed)
            throw TestFailure.failed
        } catch EngineFixtureError.invalidFixture { }
    }

    static func reject(_ text: String, consumed: Set<String> = []) throws {
        try reject(Data(text.utf8), consumed: consumed)
    }

    static func inspect(_ data: Data, socks: Int, echo: Int) throws {
        count += 1
        guard let root = try JSONSerialization.jsonObject(with: data) as? [String: Any],
              Set(root.keys) == ["inbounds", "outbounds", "route"],
              let inbounds = root["inbounds"] as? [[String: Any]], inbounds.count == 1,
              Set(inbounds[0].keys) == ["type", "tag", "listen", "listen_port"],
              inbounds[0]["type"] as? String == "socks", inbounds[0]["tag"] as? String == "owned-socks",
              inbounds[0]["listen"] as? String == "127.0.0.1", inbounds[0]["listen_port"] as? Int == socks,
              let outbounds = root["outbounds"] as? [[String: Any]], outbounds.count == 1,
              Set(outbounds[0].keys) == ["type", "tag"], outbounds[0]["type"] as? String == "direct",
              outbounds[0]["tag"] as? String == "owned-direct",
              let route = root["route"] as? [String: Any], Set(route.keys) == ["rules"],
              let rules = route["rules"] as? [[String: Any]], rules.count == 2 else {
            throw TestFailure.failed
        }
        let allow = rules[0]
        guard Set(allow.keys) == ["inbound", "network", "ip_cidr", "port", "action", "outbound"],
              allow["inbound"] as? [String] == ["owned-socks"], allow["network"] as? [String] == ["tcp"],
              allow["ip_cidr"] as? [String] == ["127.0.0.1/32"], allow["port"] as? [Int] == [echo],
              allow["action"] as? String == "route", allow["outbound"] as? String == "owned-direct",
              Set(rules[1].keys) == ["action", "method", "no_drop"],
              rules[1]["action"] as? String == "reject", rules[1]["method"] as? String == "default",
              rules[1]["no_drop"] as? Bool == true else { throw TestFailure.failed }
    }

    static func run() throws {
        active = .parse
        let valid = try parseEngineFixture(input(), consumedNonces: [])
        try check(valid.socksPort == 31080 && valid.echoPort == 31081 && valid.nonce == nonce)
        let reorderedText = "{\"nonce\":\"\(nonce)\",\"echo_port\":31081,\"version\":1,\"socks_port\":31080}"
        let reordered = try parseEngineFixture(Data(reorderedText.utf8), consumedNonces: [])
        try check(reordered == valid)

        active = .structure
        let rendered = try renderEngineConfig(valid)
        try check(rendered == Data(exactConfig.utf8))
        try inspect(rendered, socks: 31080, echo: 31081)

        active = .ports
        let socksChanged = try renderEngineConfig(parseEngineFixture(input(45000, 31081), consumedNonces: []))
        try inspect(socksChanged, socks: 45000, echo: 31081)
        let echoChanged = try renderEngineConfig(parseEngineFixture(input(31080, 45001), consumedNonces: []))
        try inspect(echoChanged, socks: 31080, echo: 45001)

        active = .nonce
        let alternateSpec = try parseEngineFixture(input(31080, 31081, alternate), consumedNonces: [])
        let nonceChanged = try renderEngineConfig(alternateSpec)
        try check(nonceChanged == rendered && alternateSpec.nonce == alternate)
        try check(!String(decoding: rendered, as: UTF8.self).contains(nonce))
        try reject(input(), consumed: [nonce])
        let separateSnapshot = try parseEngineFixture(input(), consumedNonces: ["different"])
        try check(separateSnapshot == valid)

        active = .refusal
        let bad = [
            #"{"version":1,"socks_port":null,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":true,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":31080.0,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":3e4,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":-1,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":0,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":99999999999999999999999999999999999999,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":65536,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":2,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef",}"#,
            #"{"version":1,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcde"}"#,
            #"{"version":1,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef\\"}"#,
            #"{"version":"1","socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":031080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":31080,"echo_port":31080,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":1023,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"\u0076ersion":1,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"} {}"#,
            #"{"version":1,"socks_port":31080,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}"#,
            #"{"version":1,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef","extra":0}"#
        ]
        for text in bad { try reject(text) }
        var invalidUTF8 = input()
        invalidUTF8[invalidUTF8.startIndex] = 255
        try reject(invalidUTF8)
        var nonASCII = input()
        nonASCII[nonASCII.startIndex] = 0xc3
        try reject(nonASCII)
        try reject(Data([0x7b, 0x7d]))
        try reject(input(31080, 31081, "0123456789abcdef0123456789abcdeg"))

        active = .endpoints
        let endpoints = try parseEngineFixture(input(1024, 65535), consumedNonces: [])
        try check(endpoints.socksPort == 1024 && endpoints.echoPort == 65535)

        active = .whitespace
        let spaced = Data("{\t\n\r\"version\":1,\"socks_port\":31080,\"echo_port\":31081,\"nonce\":\"\(nonce)\"}\t".utf8)
        let whitespaceValue = try parseEngineFixture(spaced, consumedNonces: [])
        try check(whitespaceValue == valid)

        active = .size
        let padding = Data(repeating: 32, count: 1024 - input().count)
        let exactSize = input() + padding
        try check(exactSize.count == 1024)
        let paddedValue = try parseEngineFixture(exactSize, consumedNonces: [])
        try check(paddedValue == valid)
        try reject(exactSize + Data([32]))
    }

    static func main() {
        do {
            try run()
            print("{\"schema\":1,\"result\":\"passed\",\"tests\":\(count),\"failed_case\":null}")
            exit(0)
        } catch {
            print("{\"schema\":1,\"result\":\"failed\",\"tests\":\(count),\"failed_case\":\"\(active.rawValue)\"}")
            exit(1)
        }
    }
}

enum TestFailure: Error { case failed }
