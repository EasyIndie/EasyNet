import Foundation

enum EngineFixtureError: Error, Equatable, CustomStringConvertible {
    case invalidFixture
    var description: String { "invalid_fixture" }
}

struct FixtureSpec: Equatable {
    let socksPort: Int
    let echoPort: Int
    let nonce: String

    private init(socksPort: Int, echoPort: Int, nonce: String) {
        self.socksPort = socksPort
        self.echoPort = echoPort
        self.nonce = nonce
    }

    static func validated(socksPort: Int, echoPort: Int, nonce: String,
                          consumedNonces: Set<String>) throws -> FixtureSpec {
        let nonceValid = nonce.utf8.count == 32 && nonce.utf8.allSatisfy {
            (48...57).contains($0) || (97...102).contains($0)
        }
        guard (1024...65535).contains(socksPort), (1024...65535).contains(echoPort),
              socksPort != echoPort, nonceValid, !consumedNonces.contains(nonce) else {
            throw EngineFixtureError.invalidFixture
        }
        return FixtureSpec(socksPort: socksPort, echoPort: echoPort, nonce: nonce)
    }
}

private struct FixtureReader {
    let bytes: [UInt8]
    var index = 0

    mutating func whitespace() {
        while index < bytes.count && [9, 10, 13, 32].contains(bytes[index]) { index += 1 }
    }

    mutating func take(_ byte: UInt8) throws {
        whitespace()
        guard index < bytes.count, bytes[index] == byte else { throw EngineFixtureError.invalidFixture }
        index += 1
    }

    mutating func string() throws -> String {
        whitespace()
        guard index < bytes.count, bytes[index] == 34 else { throw EngineFixtureError.invalidFixture }
        index += 1
        let start = index
        while index < bytes.count && bytes[index] != 34 {
            guard bytes[index] < 128, bytes[index] != 92, bytes[index] >= 32 else {
                throw EngineFixtureError.invalidFixture
            }
            index += 1
        }
        guard index < bytes.count else { throw EngineFixtureError.invalidFixture }
        let value = String(decoding: bytes[start..<index], as: UTF8.self)
        index += 1
        return value
    }

    mutating func integer() throws -> Int {
        whitespace()
        let start = index
        while index < bytes.count && bytes[index] >= 48 && bytes[index] <= 57 { index += 1 }
        guard start < index else { throw EngineFixtureError.invalidFixture }
        let digits = bytes[start..<index]
        guard digits.count == 1 || digits.first != 48,
              let value = Int(String(decoding: digits, as: UTF8.self)) else {
            throw EngineFixtureError.invalidFixture
        }
        return value
    }
}

func parseEngineFixture(_ data: Data, consumedNonces: Set<String>) throws -> FixtureSpec {
    guard !data.isEmpty, data.count <= 1024, data.allSatisfy({ $0 < 128 }),
          !data.contains(92) else { throw EngineFixtureError.invalidFixture }
    var reader = FixtureReader(bytes: Array(data))
    var values: [String: String] = [:]
    try reader.take(123)
    reader.whitespace()
    if reader.index < reader.bytes.count, reader.bytes[reader.index] != 125 {
        while true {
            let key = try reader.string()
            guard ["version", "socks_port", "echo_port", "nonce"].contains(key), values[key] == nil else {
                throw EngineFixtureError.invalidFixture
            }
            try reader.take(58)
            let value: String
            if key == "nonce" { value = try reader.string() }
            else { value = String(try reader.integer()) }
            values[key] = value
            reader.whitespace()
            if reader.index < reader.bytes.count, reader.bytes[reader.index] == 44 {
                reader.index += 1
            } else { break }
        }
    }
    try reader.take(125)
    reader.whitespace()
    guard reader.index == reader.bytes.count, values.count == 4, values["version"] == "1",
          let socks = Int(values["socks_port"] ?? ""), let echo = Int(values["echo_port"] ?? ""),
          let nonce = values["nonce"] else { throw EngineFixtureError.invalidFixture }
    return try FixtureSpec.validated(socksPort: socks, echoPort: echo, nonce: nonce,
                                     consumedNonces: consumedNonces)
}

func renderEngineConfig(_ fixture: FixtureSpec) throws -> Data {
    let nonceOK = fixture.nonce.utf8.count == 32 && fixture.nonce.utf8.allSatisfy {
        (48...57).contains($0) || (97...102).contains($0)
    }
    guard (1024...65535).contains(fixture.socksPort), (1024...65535).contains(fixture.echoPort),
          fixture.socksPort != fixture.echoPort, nonceOK else { throw EngineFixtureError.invalidFixture }
    let json = [
        "{\"inbounds\":[{\"type\":\"socks\",\"tag\":\"owned-socks\",\"listen\":\"127.0.0.1\",\"listen_port\":\(fixture.socksPort)}],",
        "\"outbounds\":[{\"type\":\"direct\",\"tag\":\"owned-direct\"}],\"route\":{\"rules\":[",
        "{\"inbound\":[\"owned-socks\"],\"network\":[\"tcp\"],\"ip_cidr\":[\"127.0.0.1/32\"],",
        "\"port\":[\(fixture.echoPort)],\"action\":\"route\",\"outbound\":\"owned-direct\"},",
        "{\"action\":\"reject\",\"method\":\"default\",\"no_drop\":true}]}}"
    ].joined()
    let data = Data(json.utf8)
    guard data.count <= 4096 else { throw EngineFixtureError.invalidFixture }
    return data
}
