// Candidate source only. Target exports, SBPL grammar and effects require a separate grant.
import Foundation
import Darwin
import Security
import CryptoKit

enum GuardianFault: String, Error, Codable {
    case invalidFixture = "invalid_fixture", identity, profile, denial, spawn, readiness
    case overflow, timeout, cancelled, cleanup, reapUnproved = "reap_unproved"
}

nonisolated(unsafe) var guardianSignalCancelled = false

enum Role: String, CaseIterable { case supervisor, guardian, hostShim = "host-shim", echo, controlHelper = "control-helper" }
enum Operation: String { case start, cancel, stop }
struct Control: Equatable {
    let run: String
    let generation: Int
    let op: Operation
    var data: Data { Data("{\"v\":1,\"run\":\"\(run)\",\"generation\":\(generation),\"op\":\"\(op.rawValue)\"}\n".utf8) }
    static func parse(_ data: Data, run: String, generation: Int) throws -> Control {
        guard data.count <= 512, data.last == 10, data.allSatisfy({ $0 < 128 }), !data.contains(92),
              validToken(run), (1...3).contains(generation) else { throw GuardianFault.invalidFixture }
        // A recognizer preserves duplicate keys and canonical integers; JSONSerialization does not.
        var parser = ControlReader(bytes: Array(data))
        let fields = try parser.object()
        guard fields.count == 4, fields["v"] == "1", fields["run"] == run,
              fields["generation"] == String(generation), let op = Operation(rawValue: fields["op"] ?? "") else {
            throw GuardianFault.invalidFixture
        }
        return Control(run: run, generation: generation, op: op)
    }
}
private struct ControlReader {
    var bytes: [UInt8]; var at = 0
    mutating func space() { while at < bytes.count && [9,10,13,32].contains(bytes[at]) { at += 1 } }
    mutating func take(_ value: UInt8) throws {
        space(); guard at < bytes.count && bytes[at] == value else { throw GuardianFault.invalidFixture }; at += 1
    }
    mutating func string() throws -> String {
        try take(34); let start = at
        while at < bytes.count && bytes[at] != 34 {
            guard (32...126).contains(bytes[at]), bytes[at] != 92 else { throw GuardianFault.invalidFixture }; at += 1
        }
        guard at < bytes.count else { throw GuardianFault.invalidFixture }
        let result = String(decoding: bytes[start..<at], as: UTF8.self); at += 1; return result
    }
    mutating func integer() throws -> String {
        space(); let start = at
        while at < bytes.count && (48...57).contains(bytes[at]) { at += 1 }
        guard at > start, at - start == 1 || bytes[start] != 48 else { throw GuardianFault.invalidFixture }
        return String(decoding: bytes[start..<at], as: UTF8.self)
    }
    mutating func object() throws -> [String:String] {
        try take(123); var result: [String:String] = [:]
        while true {
            let key = try string()
            guard ["v","run","generation","op"].contains(key), result[key] == nil else { throw GuardianFault.invalidFixture }
            try take(58); result[key] = ["run","op"].contains(key) ? try string() : try integer()
            space(); guard at < bytes.count else { throw GuardianFault.invalidFixture }
            if bytes[at] == 125 { at += 1; break }; try take(44)
        }
        space(); guard at == bytes.count else { throw GuardianFault.invalidFixture }; return result
    }
}
func validToken(_ text: String) -> Bool { text.utf8.count == 32 && text.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) } }
func sha(_ data: Data) -> String { SHA256.hash(data: data).map { String(format:"%02x",$0) }.joined() }
func now() -> Double { ProcessInfo.processInfo.systemUptime }
func deadline(_ end: Double) throws { guard now() < end else { throw GuardianFault.timeout } }
func pause(_ end: Double, _ seconds: Double = 0.01) throws {
    try deadline(end); usleep(useconds_t(min(seconds, max(0,end-now())) * 1_000_000)); try deadline(end)
}
func safePath(_ path: String) throws -> String {
    guard path.hasPrefix("/"), path.utf8.count <= 1024, path.utf8.allSatisfy({ (33...126).contains($0) && ![34,92].contains($0) }),
          !path.split(separator:"/",omittingEmptySubsequences:false).contains(".."), !path.contains("//") else { throw GuardianFault.identity }
    return path
}

struct Birth: Codable, Equatable, Hashable {
    let pid: pid_t; let parent: pid_t; let uid: uid_t; let group: pid_t; let session: pid_t
    let seconds: UInt64; let micros: UInt64; let status: UInt32
    func sameIdentity(_ other: Birth) -> Bool {
        pid == other.pid && uid == other.uid && group == other.group && session == other.session && seconds == other.seconds && micros == other.micros
    }
}
struct C26Close: Codable, Equatable { let fd: Int32; let rc: Int32 }
struct C26Absence: Codable, Equatable {
    let kind: String; let at_ms: UInt64; let pid: pid_t
    let pidinfo_rc: Int32; let pidinfo_errno: Int32; let pgid_rc: Int32; let pgid_errno: Int32
    func valid(_ birth: Birth) -> Bool {
        kind == "absence" && at_ms < 1 << 53 && pid == birth.pid && pidinfo_rc == 0 && pidinfo_errno == ESRCH && pgid_rc == -1 && pgid_errno == ESRCH
    }
}
struct C26Reap: Codable, Equatable {
    let kind: String; let pid: pid_t; let status: Int32; let drained: Bool; let bytes: [Int]; let close_results: [C26Close]
    func valid(_ birth: Birth) -> Bool {
        kind == "direct_reap" && pid == birth.pid && status >= 0 && drained && bytes.count == 2 && bytes.allSatisfy{(0...65536).contains($0)} &&
        close_results.count == 4 && Set(close_results.map{$0.fd}) == Set([7,8,9,10]) && close_results.allSatisfy{$0.rc == 0}
    }
}
enum C26Observation: Codable, Equatable {
    case absence(C26Absence), reap(C26Reap)
    enum Keys: String, CodingKey { case kind }
    init(from decoder: Decoder) throws {
        let kind = try decoder.container(keyedBy:Keys.self).decode(String.self,forKey:.kind)
        switch kind { case "absence": self = .absence(try C26Absence(from:decoder)); case "direct_reap": self = .reap(try C26Reap(from:decoder)); default: throw GuardianFault.reapUnproved }
    }
    func encode(to encoder: Encoder) throws {
        switch self { case .absence(let value): try value.encode(to:encoder); case .reap(let value): try value.encode(to:encoder) }
    }
}
struct C26Owner: Codable, Equatable {
    let birth: Birth; var wait: Int32?; var closed: Bool; var absence: Bool; var observations: [C26Observation]; var state: String
    enum Keys: String, CodingKey { case birth, wait, closed, absence, observations, state }
    init(_ birth: Birth) { self.birth = birth; wait = nil; closed = false; absence = false; observations = []; state = "registered" }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy:Keys.self); birth = try c.decode(Birth.self,forKey:.birth)
        wait = try c.decodeIfPresent(Int32.self,forKey:.wait); closed = try c.decode(Bool.self,forKey:.closed)
        absence = try c.decode(Bool.self,forKey:.absence); observations = try c.decode([C26Observation].self,forKey:.observations); state = try c.decode(String.self,forKey:.state)
    }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy:Keys.self); try c.encode(birth,forKey:.birth)
        if let wait { try c.encode(wait,forKey:.wait) } else { try c.encodeNil(forKey:.wait) }
        try c.encode(closed,forKey:.closed); try c.encode(absence,forKey:.absence); try c.encode(observations,forKey:.observations); try c.encode(state,forKey:.state)
    }
}
struct C26Frame: Codable, Equatable {
    let v: Int; let run: String; let generation: Int; var kind: String; var owners: [String:C26Owner]
    func data() throws -> Data {
        let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys,.withoutEscapingSlashes]
        var data = try encoder.encode(self); data.append(10)
        guard data.count <= 4096, !data.contains(92), data.allSatisfy({$0 < 128}) else { throw GuardianFault.reapUnproved }; return data
    }
    static func parse(_ data: Data, run: String, generation: Int, s: pid_t, b: pid_t, uid: uid_t) throws -> C26Frame {
        guard !data.isEmpty, data.count <= 4096, data.last == 10, data.filter({$0 == 10}).count == 1,
              data.allSatisfy({$0 < 128}), !data.contains(92) else { throw GuardianFault.reapUnproved }
        do {
            let value = try JSONDecoder().decode(C26Frame.self,from:data)
            guard try value.data() == data else { throw GuardianFault.reapUnproved }
            try value.validate(run:run,generation:generation,s:s,b:b,uid:uid); return value
        } catch { throw GuardianFault.reapUnproved }
    }
    func validate(run: String, generation: Int, s: pid_t, b: pid_t, uid: uid_t) throws {
        guard v == 1, self.run == run, validToken(run), self.generation == generation, (1...3).contains(generation),
              ["registered","terminal"].contains(kind), Set(owners.keys) == Set(["S","G","E","H","echo"]) else { throw GuardianFault.reapUnproved }
        let births = owners.mapValues{$0.birth}; let g = births["G"]!.pid
        guard Set(births.values.map{$0.pid}).count == 5, births.values.allSatisfy({birth in
            [birth.pid,birth.parent,birth.group,birth.session].allSatisfy{$0 > 1} && birth.uid == uid && birth.seconds > 0 && birth.micros < 1_000_000 && birth.session == s
        }), births["S"]!.pid == s, births["S"]!.parent == b, births["S"]!.group == s,
        ["G","H","echo"].allSatisfy({births[$0]!.parent == s}), births["G"]!.group == g,
        births["E"]!.parent == g, births["E"]!.group == g, ["H","echo"].allSatisfy({births[$0]!.group == s}) else { throw GuardianFault.reapUnproved }
        for (role,o) in owners {
            if kind == "registered" {
                guard o.wait == nil, !o.closed, !o.absence, o.observations.isEmpty,
                      (role == "E" ? ["registered","ready"] : ["registered"]).contains(o.state) else { throw GuardianFault.reapUnproved }
            } else {
                guard o.state == "terminal" else { throw GuardianFault.reapUnproved }
                switch role {
                case "E":
                    guard let status = o.wait, status >= 0, o.closed, !o.absence, o.observations.count == 1,
                          case .reap(let observation) = o.observations[0], observation.status == status, observation.valid(o.birth) else { throw GuardianFault.reapUnproved }
                case "H","echo":
                    guard o.wait == nil, o.closed, o.absence, o.observations.count == 2,
                          case .absence(let first) = o.observations[0], case .absence(let second) = o.observations[1],
                          first.valid(o.birth), second.valid(o.birth), second.at_ms >= first.at_ms + 10 else { throw GuardianFault.reapUnproved }
                default: guard o.wait == nil, !o.closed, !o.absence, o.observations.isEmpty else { throw GuardianFault.reapUnproved }
                }
            }
        }
    }
    func sameBirths(_ other: C26Frame) -> Bool { owners.mapValues{$0.birth} == other.owners.mapValues{$0.birth} }
}
struct C26Handshake {
    private(set) var registration: C26Frame?; private(set) var acknowledged = false
    private(set) var ready = false; private(set) var terminal = false
    mutating func register(_ frame: C26Frame) throws {
        guard registration == nil, frame.kind == "registered", let s = frame.owners["S"]?.birth, frame.owners.values.allSatisfy({$0.state == "registered"}) else { throw GuardianFault.reapUnproved }
        try frame.validate(run:frame.run,generation:frame.generation,s:s.pid,b:s.parent,uid:s.uid); registration = frame
    }
    mutating func ack(_ bytes: Data) throws {
        guard let registration, !acknowledged, try registration.data() == bytes else { throw GuardianFault.reapUnproved }; acknowledged = true
    }
    mutating func readiness() throws -> C26Frame {
        guard acknowledged, !ready, var frame = registration else { throw GuardianFault.reapUnproved }
        frame.owners["E"]!.state = "ready"; ready = true; return frame
    }
    mutating func complete(_ frame: C26Frame) throws {
        guard ready, !terminal, frame.kind == "terminal", let registration, frame.sameBirths(registration) else { throw GuardianFault.reapUnproved }
        let s = registration.owners["S"]!.birth
        try frame.validate(run:registration.run,generation:registration.generation,s:s.pid,b:s.parent,uid:s.uid); terminal = true
    }
}
struct C26Reader {
    var pending = Data(); var ended = false; var total = 0; var frames = 0
    mutating func feed(_ bytes: Data, eof: Bool = false) throws -> [Data] {
        guard !ended else { throw GuardianFault.reapUnproved }; total += bytes.count; pending.append(bytes)
        guard total <= 32768, pending.count <= 8192 else { throw GuardianFault.reapUnproved }
        var result: [Data] = []
        while let i = pending.firstIndex(of:10) {
            let line = Data(pending[...i]); pending.removeSubrange(...i); frames += 1
            guard line.count <= 4096, frames <= 8 else { throw GuardianFault.reapUnproved }; result.append(line)
        }
        guard pending.count < 4096 else { throw GuardianFault.reapUnproved }
        if eof { guard pending.isEmpty else { throw GuardianFault.reapUnproved }; ended = true }; return result
    }
    mutating func read(_ fd: Int32, until end: Double, check: (Double) throws -> Void = deadline,
                       readCall: ((Int32) -> (Int,Int32,Data))? = nil) throws -> [Data] {
        try check(end)
        let result: (Int,Int32,Data)
        if let readCall { result = readCall(fd) }
        else { var bytes = [UInt8](repeating:0,count:4096); errno = 0
            let count = Darwin.read(fd,&bytes,bytes.count); result = (count,errno,Data(bytes.prefix(max(0,count)))) }
        let (count,number,data) = result
        if count >= 0 { guard count <= 4096, count == data.count else { throw GuardianFault.reapUnproved }; return try feed(data,eof:count == 0) }
        guard data.isEmpty, number == EAGAIN || number == EINTR else { throw GuardianFault.reapUnproved }; return []
    }
}
struct C26Writer {
    let data: Data; private(set) var offset = 0
    var remaining: Data { Data(data.dropFirst(offset)) }; var complete: Bool { offset == data.count }
    init(_ data: Data) throws {
        guard !data.isEmpty, data.count <= 4096, data.last == 10, data.filter({$0 == 10}).count == 1,
              data.allSatisfy({$0 < 128}), !data.contains(92) else { throw GuardianFault.reapUnproved }; self.data = data
    }
    mutating func advance(_ count: Int, errno number: Int32) throws {
        guard !complete else { throw GuardianFault.reapUnproved }
        if count > 0 { guard count <= data.count-offset else { throw GuardianFault.reapUnproved }; offset += count }
        else { guard count < 0, number == EINTR || number == EAGAIN else { throw GuardianFault.reapUnproved } }
    }
}
func c26Send(_ data: Data, fd: Int32, until end: Double) throws {
    var writer = try C26Writer(data)
    while !writer.complete {
        try deadline(end); let remaining = writer.remaining; errno = 0
        let count = remaining.withUnsafeBytes{Darwin.write(fd,$0.baseAddress,remaining.count)}; let number = errno
        try writer.advance(count,errno:number)
        if count < 0 { try pause(end) }
    }
}
func c26Nonblocking(_ fd: Int32, get: (Int32) -> Int32 = {fcntl($0,F_GETFL)},
                    set: (Int32,Int32) -> Int32 = {fcntl($0,F_SETFL,$1)}) throws {
    let flags = get(fd); guard flags >= 0, set(fd,flags | O_NONBLOCK) == 0 else { throw GuardianFault.reapUnproved }
}
struct C26Channels {
    static let engineMappings: [(Int32,Int32)] = [(7,1),(8,2)]
    var terminalMappings: [(Int32,Int32)] { [(terminal,11)] }
    let registration: Int32; let terminal: Int32; let ack: Int32; let resources: OwnedResources
    static func lexical(action: String, environment: [String:String] = ProcessInfo.processInfo.environment) throws -> [Int32] {
        let keys = ["EASYNET_C26_REG","EASYNET_C26_TERMINAL","EASYNET_C26_ACK"]
        let supplied = environment.keys.filter{$0.hasPrefix("EASYNET_C26_")}
        if supplied.isEmpty { guard action != "supervisor-death" else { throw GuardianFault.reapUnproved }; return [] }
        guard action == "supervisor-death", Set(supplied) == Set(keys) else { throw GuardianFault.reapUnproved }
        let fds = try keys.map { key -> Int32 in
            guard let text = environment[key], let fd = Int32(text), fd >= 3, String(fd) == text else { throw GuardianFault.reapUnproved }; return fd
        }
        guard Set(fds).count == 3 else { throw GuardianFault.reapUnproved }; return fds
    }
    static func inherited(action: String, environment: [String:String] = ProcessInfo.processInfo.environment,
                          inspect: (Int32) -> Bool = {fd in var info = stat(); return fstat(fd,&info) == 0 && info.st_mode & S_IFMT == S_IFIFO && fcntl(fd,F_SETFD,FD_CLOEXEC) == 0},
                          nonblocking: (Int32) throws -> Void = {try c26Nonblocking($0)},
                          closeFD: @escaping (Int32) -> Int32 = Darwin.close) throws -> C26Channels? {
        let fds = try lexical(action:action,environment:environment); if fds.isEmpty { return nil }
        let resources = OwnedResources(); let kinds = ["c26-reg","c26-term","c26-ack"]
        for (kind,fd) in zip(kinds,fds) { resources.own(kind) { closeFD(fd) } }
        do {
            for fd in fds { guard inspect(fd) else { throw GuardianFault.reapUnproved }; try nonblocking(fd) }
            return C26Channels(registration:fds[0],terminal:fds[1],ack:fds[2],resources:resources)
        } catch { throw ResourceFailure(code:.reapUnproved,proof:resources.finish()) }
    }
}
struct C26Release {
    private(set) var released = false; private(set) var handshake = C26Handshake()
    mutating func accept(_ bytes: Data, reader: C26Reader, run: String, generation: Int,
                         supervisor: Birth, guardian: Birth, engine: Birth,
                         setup: () throws -> Void, observe: (Birth) throws -> Birth,
                         release: () throws -> Void) throws -> C26Frame {
        guard !released, !reader.ended, reader.pending.isEmpty else { throw GuardianFault.reapUnproved }
        try setup()
        let value = try C26Frame.parse(bytes,run:run,generation:generation,s:supervisor.pid,b:supervisor.parent,uid:guardian.uid)
        guard value.kind == "registered", value.owners.values.allSatisfy({$0.state == "registered"}),
              value.owners["S"]!.birth.sameIdentity(supervisor), value.owners["G"]!.birth.sameIdentity(guardian),
              value.owners["E"]!.birth == engine else { throw GuardianFault.reapUnproved }
        for owner in value.owners.values { let current = try observe(owner.birth)
            guard current.sameIdentity(owner.birth), current.parent == owner.birth.parent else { throw GuardianFault.reapUnproved } }
        try handshake.register(value); try handshake.ack(bytes)
        try release(); released = true; return value
    }
}

func c26NativeAbsence(_ original: Birth, until end: Double,
                      clock: () -> Double = now, idle: (Double) throws -> Void = { try pause($0) },
                      observe: (Birth) throws -> (Int32,Int32,Int32,Int32) = {birth in
    var info = proc_bsdinfo(); errno = 0
    let rc = proc_pidinfo(birth.pid,Int32(PROC_PIDTBSDINFO),UInt64(0),&info,Int32(MemoryLayout<proc_bsdinfo>.size)); let number = errno
    errno = 0; let group = getpgid(birth.pid); return (rc,number,group,errno)
}) throws -> [C26Observation] {
    var result: [C26Observation] = []
    for i in 0..<2 {
        guard clock() < end else { throw GuardianFault.timeout }
        let (rc,number,group,groupError) = try observe(original); let time = clock()*1000
        guard time >= 0, time < Double(1 << 53) else { throw GuardianFault.reapUnproved }
        let observation = C26Absence(kind:"absence",at_ms:UInt64(time),pid:original.pid,pidinfo_rc:rc,pidinfo_errno:number,pgid_rc:group,pgid_errno:groupError)
        guard observation.valid(original) else { throw GuardianFault.reapUnproved }; result.append(.absence(observation))
        if i == 0 { try idle(end) }
    }
    guard case .absence(let first) = result[0], case .absence(let last) = result[1], last.at_ms >= first.at_ms + 10 else { throw GuardianFault.reapUnproved }; return result
}

protocol KernelAPI {
    func readReapPolicy() throws -> Bool
    func clock() -> Double
    func idle(until: Double) throws
    func birth(_ pid: pid_t) throws -> Birth
    func group(_ group: pid_t) throws -> [pid_t]
    func originalAbsent(_ birth: Birth) throws -> Bool
    func terminal(_ pid: pid_t, until: Double) throws -> Bool
    func signal(_ pid: pid_t, _ value: Int32) throws
    func reap(_ pid: pid_t, until: Double) throws -> Int32
}
struct DarwinKernel: KernelAPI {
    func readReapPolicy() throws -> Bool {
        var observed = sigaction(); errno = 0
        guard Darwin.sigaction(SIGCHLD,nil,&observed) == 0 else { throw GuardianFault.reapUnproved }
        return observed.__sigaction_u.__sa_handler == SIG_DFL && observed.sa_flags & (SA_NOCLDWAIT | SA_SIGINFO) == 0
    }
    func clock() -> Double { now() }
    func idle(until end: Double) throws { try pause(end) }
    func birth(_ pid: pid_t) throws -> Birth {
        var info = proc_bsdinfo(); let size = MemoryLayout<proc_bsdinfo>.size
        guard size <= Int32.max, pid > 0 else { throw GuardianFault.identity }
        errno = 0
        let count = proc_pidinfo(pid, Int32(PROC_PIDTBSDINFO), UInt64(0), &info, Int32(size))
        guard count == Int32(size), info.pbi_pid == UInt32(pid), info.pbi_start_tvsec > 0,
              info.pbi_start_tvusec < 1_000_000 else { throw GuardianFault.identity }
        errno = 0; let group = getpgid(pid); guard group > 0, UInt32(group) == info.pbi_pgid else { throw GuardianFault.identity }
        errno = 0; let session = getsid(pid); guard session > 0 else { throw GuardianFault.identity }
        return Birth(pid:pid,parent:pid_t(info.pbi_ppid),uid:info.pbi_uid,group:group,session:session,
                     seconds:info.pbi_start_tvsec,micros:info.pbi_start_tvusec,status:info.pbi_status)
    }
    func group(_ group: pid_t) throws -> [pid_t] {
        var pids = [pid_t](repeating:0,count:9); errno = 0
        let count = pids.withUnsafeMutableBytes { proc_listpgrppids(group,$0.baseAddress,Int32($0.count)) }
        let number = errno
        guard (0...8).contains(count), number == 0 else { throw GuardianFault.identity }
        let result = Array(pids.prefix(Int(count)))
        guard result.allSatisfy({$0 > 0}), Set(result).count == result.count else { throw GuardianFault.identity }
        return result.sorted()
    }
    func originalAbsent(_ original: Birth) throws -> Bool {
        var info = proc_bsdinfo(); let size = MemoryLayout<proc_bsdinfo>.size
        guard size <= Int32.max else { throw GuardianFault.reapUnproved }; errno = 0
        let count = proc_pidinfo(original.pid,Int32(PROC_PIDTBSDINFO),UInt64(0),&info,Int32(size)); let error = errno
        if count == Int32(size) {
            guard info.pbi_pid == UInt32(original.pid), info.pbi_start_tvsec > 0, info.pbi_start_tvusec < 1_000_000 else { throw GuardianFault.reapUnproved }
            return info.pbi_start_tvsec != original.seconds || info.pbi_start_tvusec != original.micros
        }
        guard count == 0, error == ESRCH else { throw GuardianFault.reapUnproved }
        errno = 0; let group = getpgid(original.pid); let groupError = errno
        guard group == -1, groupError == ESRCH else { throw GuardianFault.reapUnproved }; return true
    }
    func terminal(_ pid: pid_t, until end: Double) throws -> Bool {
        var info = siginfo_t()
        while true {
            guard try readReapPolicy() else { throw GuardianFault.reapUnproved }; errno = 0
            let result = waitid(P_PID,id_t(pid),&info,WEXITED | WNOHANG | WNOWAIT)
            if result == 0 { return info.si_pid == pid }
            if errno != EINTR { throw GuardianFault.reapUnproved }; try deadline(end)
        }
    }
    func signal(_ pid: pid_t, _ value: Int32) throws {
        guard pid != 0, pid != -1, kill(pid,value) == 0 else { throw GuardianFault.cleanup }
    }
    func reap(_ pid: pid_t, until end: Double) throws -> Int32 {
        var status: Int32 = 0
        while true {
            guard try readReapPolicy() else { throw GuardianFault.reapUnproved }; errno = 0
            let rc = waitpid(pid,&status,WNOHANG)
            if rc == pid { return status }
            if rc < 0 && errno != EINTR { throw GuardianFault.reapUnproved }
            try pause(end)
        }
    }
}
struct ResourceResult: Codable { let kind: String; let result: Int32 }
struct ResourceProof: Codable {
    var results: [ResourceResult] = []
    var proved: Bool { results.allSatisfy{$0.result == 0} }
}
struct ResourceFailure: Error { let code: GuardianFault; let proof: ResourceProof }
final class OwnedResources {
    private var pending: [(String,() -> Int32)] = []; private(set) var proof = ResourceProof()
    func own(_ kind: String, _ dispose: @escaping () -> Int32) { pending.append((kind,dispose)) }
    func transfer() { pending.removeAll() }
    func dispose(_ kind: String) {
        if let i = pending.firstIndex(where:{$0.0 == kind}) { let item = pending.remove(at:i); proof.results.append(ResourceResult(kind:item.0,result:item.1())) }
    }
    @discardableResult func finish() -> ResourceProof {
        while let (kind,dispose) = pending.popLast() { proof.results.append(ResourceResult(kind:kind,result:dispose())) }
        return proof
    }
}
final class DirectOwner {
    let pid: pid_t; let parent: pid_t; let policyWitness: Bool
    var normalWait: NormalWait?
    var currentMappings: [CurrentMappedFD] = []; var currentClosed: [NormalClose] = []; var currentNullClose: NormalClose? = nil
    var resources = ResourceProof(); var barrierProved = false; var releaseBarrier: (() throws -> Bool)?; var registered: Birth?; var signalRegisteredGroup = false; var fdUnproved = false; var held = true; var evidence = CleanupEvidence()
    init(pid: pid_t, parent: pid_t, policyWitness: Bool) { self.pid = pid; self.parent = parent; self.policyWitness = policyWitness }
}
struct HeldChild {
    let birth: Birth; let owner: DirectOwner
    var held: Bool { owner.held }
    init(birth: Birth, owner: DirectOwner? = nil) { self.birth = birth; self.owner = owner ?? DirectOwner(pid:birth.pid,parent:birth.parent,policyWitness:true); self.owner.registered = birth }
    mutating func reap(_ api: KernelAPI, until end: Double) throws -> Int32 {
        guard held, owner.releaseBarrier == nil || owner.barrierProved else { throw GuardianFault.reapUnproved }
        let value = try api.reap(birth.pid,until:end); owner.normalWait = NormalWait(kind:"direct_wait",pid:birth.pid,status:value); owner.held = false; owner.evidence.exit = value; owner.evidence.reaped = true; return value
    }
    mutating func cleanupDirect(_ api: KernelAPI, output: inout Drainer, until end: Double) -> CleanupEvidence {
        var outputs: [Drainer?] = [output]
        let proof = cleanupHeldChildren(api,owners:[owner],outputs:&outputs,until:end)[0]
        output = outputs[0]!; return proof
    }
    func validate(_ api: KernelAPI, parent: pid_t) throws {
        guard held, owner.policyWitness, try api.readReapPolicy(), birth.parent == parent, birth.uid == getuid() else { throw GuardianFault.identity }
        let observed = try api.birth(birth.pid); guard observed.sameIdentity(birth), observed.parent == parent else { throw GuardianFault.identity }
    }
    func signal(_ api: KernelAPI, value: Int32, parent: pid_t, wholeGroup: Bool = false) throws {
        try validate(api,parent:parent)
        guard !wholeGroup || birth.group == birth.pid else { throw GuardianFault.identity }
        try api.signal(wholeGroup ? -birth.group : birth.pid,value)
    }
}
func cleanupHeldChildren(_ api: KernelAPI, owners: [DirectOwner], outputs: inout [Drainer?], until end: Double) -> [CleanupEvidence] {
    precondition(owners.count == outputs.count)
    var proofs = owners.map{$0.evidence}; var allowed = Set<Int>()
    func fault(_ i: Int, _ error: Error) { proofs[i].errorCount += 1; if proofs[i].errors.count < 16 { proofs[i].errors.append((error as? GuardianFault)?.rawValue ?? GuardianFault.cleanup.rawValue) } }
    for i in owners.indices where owners[i].held {
        do {
            guard owners[i].pid > 1, owners[i].parent == getpid(), owners[i].policyWitness, try api.readReapPolicy() else { throw GuardianFault.reapUnproved }
            allowed.insert(i)
        } catch { fault(i,error) }
    }
    func issue(_ value: Int32) {
        for i in owners.indices where owners[i].held && allowed.contains(i) {
            do { guard try api.readReapPolicy() else { throw GuardianFault.reapUnproved }
                if owners[i].signalRegisteredGroup {
                    do {
                        guard let original = owners[i].registered, original.group == owners[i].pid else { throw GuardianFault.identity }
                        let current = try api.birth(owners[i].pid)
                        guard current.sameIdentity(original), current.parent == getpid() else { throw GuardianFault.identity }
                        try api.signal(-owners[i].pid,value)
                    } catch { fault(i,error) }
                }
                try api.signal(owners[i].pid,value); proofs[i].signals.append(value) }
            catch { fault(i,error); if (try? api.readReapPolicy()) != true { allowed.remove(i) } }
        }
    }
    func sweep() {
        for i in owners.indices {
            if outputs[i] != nil { do { try outputs[i]!.tick() } catch { fault(i,error); outputs[i]!.closeAll() } }
            guard owners[i].held, allowed.contains(i) else { continue }
            do {
                if try api.terminal(owners[i].pid,until:end) {
                    guard owners[i].releaseBarrier == nil || outputs[i]?.drained == true, try owners[i].releaseBarrier?() ?? true else { throw GuardianFault.reapUnproved }; if owners[i].releaseBarrier != nil { owners[i].barrierProved = true }
                    let actual = try api.reap(owners[i].pid,until:end); owners[i].normalWait = NormalWait(kind:"direct_wait",pid:owners[i].pid,status:actual); proofs[i].exit = actual; proofs[i].reaped = true; owners[i].held = false
                }
            } catch { fault(i,error) }
        }
    }
    func phase(_ limit: Double) {
        sweep()
        while api.clock() < limit && owners.contains(where:{$0.held}) {
            do { try api.idle(until:limit) } catch { break }; sweep()
        }
    }
    issue(SIGTERM); phase(min(end-2,api.clock()+2))
    issue(SIGKILL); phase(min(end,api.clock()+2))
    for i in owners.indices {
        proofs[i].drained = outputs[i]?.drained ?? false
        if outputs[i]?.overflow == true { fault(i,GuardianFault.overflow) }
        outputs[i]?.closeAll(); proofs[i].closed = owners[i].resources.proved && !owners[i].fdUnproved && (outputs[i] == nil || outputs[i]!.fds.allSatisfy{$0 < 0} && outputs[i]!.closeErrors == 0)
        if !owners[i].resources.proved { fault(i,GuardianFault.cleanup) }; if owners[i].held { fault(i,GuardianFault.reapUnproved) }
        owners[i].evidence = proofs[i]
    }
    return proofs
}
func exactGroup(_ api: KernelAPI, leader: HeldChild, registered: [Birth], until end: Double) throws -> [Birth] {
    guard leader.held, leader.birth.group == leader.birth.pid else { throw GuardianFault.identity }
    func snapshot() throws -> [Birth] {
        let pids = try api.group(leader.birth.group)
        guard pids.contains(leader.birth.pid), pids.count <= 8 else { throw GuardianFault.identity }
        return try pids.map { pid in
            let actual = try api.birth(pid)
            guard let expected = registered.first(where:{$0.pid == pid}), actual.sameIdentity(expected), actual.group == leader.birth.group else { throw GuardianFault.identity }
            return actual
        }
    }
    let first = try snapshot(); try pause(end); let second = try snapshot()
    guard first.count == second.count, zip(first,second).allSatisfy({$0.sameIdentity($1)}) else { throw GuardianFault.identity }; return second
}
func orphanReap(_ api: KernelAPI, registered: [Birth], until end: Double) throws {
    guard !registered.isEmpty else { throw GuardianFault.reapUnproved }
    guard try registered.allSatisfy({try api.originalAbsent($0)}) else { throw GuardianFault.reapUnproved }
    try pause(end)
    guard try registered.allSatisfy({try api.originalAbsent($0)}) else { throw GuardianFault.reapUnproved }
}

final class Pipe {
    var read: Int32; var write: Int32; private(set) var closedFDs = 0; private(set) var closeErrors = 0
    private(set) var normalCloses: [NormalClose] = []
    private let closeFD: (Int32) -> Int32
    init(read: Int32, write: Int32, closeFD: @escaping (Int32) -> Int32 = Darwin.close) { self.read = read; self.write = write; self.closeFD = closeFD }
    func closeRead() { if read >= 0 { let owned = read; read = -1; errno = 0; let rc = closeFD(owned); normalCloses.append(NormalClose(fd:owned,rc:rc,errno:errno)); if rc == 0 { closedFDs += 1 } else { closeErrors += 1 } } }
    func closeWrite() { if write >= 0 { let owned = write; write = -1; errno = 0; let rc = closeFD(owned); normalCloses.append(NormalClose(fd:owned,rc:rc,errno:errno)); if rc == 0 { closedFDs += 1 } else { closeErrors += 1 } } }
    func takeRead() -> Int32 { let value = read; read = -1; return value }
    func closeAll() { closeRead(); closeWrite() }
    static func make(acquire: ((OwnedResources) throws -> [Int32])? = nil, mark: (Int32) -> Int32 = {fcntl($0,F_SETFD,FD_CLOEXEC)}, closeFD: @escaping (Int32) -> Int32 = Darwin.close) throws -> Pipe {
        let resources = OwnedResources()
        do {
            var fds: [Int32]
            if let acquire { fds = try acquire(resources) } else { fds = [0,0]; guard pipe(&fds) == 0 else { throw GuardianFault.spawn } }
            for fd in Set(fds) where fd >= 0 { resources.own("pipe") { closeFD(fd) } }
            guard fds.count == 2, Set(fds).count == 2, fds.allSatisfy({$0 >= 0}), fds.allSatisfy({mark($0) == 0}) else { throw GuardianFault.spawn }
            resources.transfer(); return Pipe(read:fds[0],write:fds[1],closeFD:closeFD)
        } catch { throw ResourceFailure(code:.spawn,proof:resources.finish()) }
    }
}
struct Drainer {
    var fds: [Int32]; var bytes: [Int] = [0,0]; var retained: [Data] = [Data(),Data()]
    private(set) var normalFDs: [Int32] = []; private(set) var normalCloses: [NormalClose] = []
    private var readCall: (Int32,Int) -> (Int,Int32,Data) = normalReadCall
    var eof: [Bool] = [false,false]; var closedFDs = 0; var closeErrors = 0; var closeResults: [C26Close] = []
    init(syntheticEOF: Bool) { fds = [-1,-1]; eof = [syntheticEOF,syntheticEOF] }
    private var closeFD: (Int32) -> Int32 = Darwin.close
    init(_ fds: [Int32], prepare: (Int32) -> Bool = {fd in let flags = fcntl(fd,F_GETFL); return flags >= 0 && fcntl(fd,F_SETFL,flags | O_NONBLOCK) == 0}, closeFD: @escaping (Int32) -> Int32 = Darwin.close, readCall: @escaping (Int32,Int) -> (Int,Int32,Data) = normalReadCall) throws {
        let resources = OwnedResources(); self.fds = fds; self.normalFDs = fds; self.closeFD = closeFD; self.readCall = readCall
        for fd in Set(fds) where fd >= 0 { resources.own("drainer") { closeFD(fd) } }
        guard fds.count == 2, Set(fds).count == 2, fds.allSatisfy({$0 >= 0}), fds.allSatisfy(prepare) else {
            self.fds = [-1,-1]; throw ResourceFailure(code:.cleanup,proof:resources.finish())
        }
        resources.transfer()
    }
    mutating func tick() throws {
        for i in 0..<2 where !eof[i] {
            let (n,readError,data) = readCall(fds[i],8192)
            guard n <= 8192, n < 0 || n == data.count && readError == 0 else { throw GuardianFault.cleanup }
            if n == 0 { eof[i] = true }
            else if n > 0 {
                guard bytes[i] <= Int.max - n else { throw GuardianFault.overflow }; bytes[i] += n
                retained[i].append(contentsOf:data.prefix(min(n,max(0,65536-retained[i].count))))
            } else if readError != EAGAIN && readError != EINTR { throw GuardianFault.cleanup }
        }
    }
    var drained: Bool { eof.allSatisfy{$0} }
    var overflow: Bool { bytes.contains{$0 > 65536} }
    mutating func finish(until end: Double) throws {
        while !drained { try deadline(end); try tick(); if !drained { try pause(end) } }
    }
    mutating func closeAll() { let acquired = Set(fds); fds = [-1,-1]; for fd in acquired.sorted() where fd >= 0 { errno = 0; let rc = closeFD(fd); normalCloses.append(NormalClose(fd:fd,rc:rc,errno:errno)); closeResults.append(C26Close(fd:fd,rc:rc)); if rc == 0 { closedFDs += 1 } else { closeErrors += 1 } } }
}
func send(_ data: Data, fd: Int32, until end: Double) throws {
    let flags = fcntl(fd,F_GETFL); guard flags >= 0, fcntl(fd,F_SETFL,flags | O_NONBLOCK) == 0 else { throw GuardianFault.cleanup }
    var at = 0
    while at < data.count {
        try deadline(end)
        let n = data.withUnsafeBytes { Darwin.write(fd,$0.baseAddress!.advanced(by:at),data.count-at) }
        if n > 0 { at += n } else if errno == EINTR || errno == EAGAIN { try pause(end) } else { throw GuardianFault.cleanup }
    }
}
struct FrameReader {
    var buffer = Data(); var frames = 0; var ended = false
    mutating func read(_ fd: Int32, until end: Double) throws -> Data? {
        try deadline(end)
        if let index = buffer.firstIndex(of:10) {
            let frame = Data(buffer[...index]); buffer.removeSubrange(...index); frames += 1
            guard frames <= 16, frame.count <= 512 else { throw GuardianFault.invalidFixture }; return frame
        }
        guard buffer.count <= 512 else { throw GuardianFault.invalidFixture }
        var bytes = [UInt8](repeating:0,count:512); let n = Darwin.read(fd,&bytes,512)
        if n == 0 { guard buffer.isEmpty else { throw GuardianFault.invalidFixture }; ended = true; return nil }
        if n > 0 { buffer.append(contentsOf:bytes.prefix(n)); return try read(fd,until:end) }
        if errno == EAGAIN || errno == EINTR { return nil }; throw GuardianFault.cleanup
    }
}

// Canonical B input candidate: snapshot concordance assumes the trusted exclusive B namespace.
indirect enum NativeFixtureValue {
    case string(String), number(Int), array([NativeFixtureValue]), object([String:NativeFixtureValue])
    var text: String {
        switch self {
        case .string(let s): return "\""+s+"\""
        case .number(let n): return String(n)
        case .array(let a): return "["+a.map{$0.text}.joined(separator:",")+"]"
        case .object(let o): return "{"+o.keys.sorted().map{"\""+$0+"\":"+o[$0]!.text}.joined(separator:",")+"}"
        }
    }
    var string: String? { if case .string(let s) = self { return s }; return nil }
    var number: Int? { if case .number(let n) = self { return n }; return nil }
    var array: [NativeFixtureValue]? { if case .array(let a) = self { return a }; return nil }
    var object: [String:NativeFixtureValue]? { if case .object(let o) = self { return o }; return nil }
}
struct NativeFixtureRecognizer {
    let bytes: [UInt8]; var at = 0; var nodes = 0
    mutating func take(_ byte: UInt8) throws {
        guard at < bytes.count, bytes[at] == byte else { throw GuardianFault.invalidFixture }; at += 1
    }
    mutating func value(_ depth: Int = 0) throws -> NativeFixtureValue {
        nodes += 1; guard depth <= 6, nodes <= 512, at < bytes.count else { throw GuardianFault.invalidFixture }
        switch bytes[at] {
        case 34:
            at += 1; let start = at
            while at < bytes.count && bytes[at] != 34 {
                guard (32...126).contains(bytes[at]), bytes[at] != 92, at-start < 512 else { throw GuardianFault.invalidFixture }; at += 1
            }
            let s = String(decoding:bytes[start..<at],as:UTF8.self); try take(34); return .string(s)
        case 91:
            at += 1; var a: [NativeFixtureValue] = []
            if at < bytes.count && bytes[at] == 93 { at += 1; return .array(a) }
            while true {
                guard a.count < 210 else { throw GuardianFault.invalidFixture }; a.append(try value(depth+1))
                if at < bytes.count && bytes[at] == 93 { at += 1; return .array(a) }; try take(44)
            }
        case 123:
            at += 1; var o: [String:NativeFixtureValue] = [:]
            while true {
                guard o.count < 16, let key = try value(depth+1).string, o[key] == nil else { throw GuardianFault.invalidFixture }
                try take(58); o[key] = try value(depth+1)
                if at < bytes.count && bytes[at] == 125 { at += 1; return .object(o) }; try take(44)
            }
        case 48...57:
            let start = at
            while at < bytes.count && (48...57).contains(bytes[at]) { at += 1; guard at-start <= 6 else { throw GuardianFault.invalidFixture } }
            guard at-start == 1 || bytes[start] != 48, let n = Int(String(decoding:bytes[start..<at],as:UTF8.self)) else { throw GuardianFault.invalidFixture }
            return .number(n)
        default: throw GuardianFault.invalidFixture
        }
    }
    static func parse(_ data: Data, maximum: Int) throws -> NativeFixtureValue {
        guard !data.isEmpty, data.count <= maximum, data.last == 10, data.filter({$0 == 10}).count == 1 else { throw GuardianFault.invalidFixture }
        var reader = NativeFixtureRecognizer(bytes:Array(data.dropLast())); let result = try reader.value()
        guard reader.at == reader.bytes.count, Data((result.text+"\n").utf8) == data else { throw GuardianFault.invalidFixture }; return result
    }
}
func nativeFixtureCaseToken(_ package: String, _ index: Int) throws -> String {
    guard validToken(package), guardianCases.indices.contains(index) else { throw GuardianFault.invalidFixture }
    return String(sha(Data("[\"EasyNet-case-v1\",\"\(package)\",\(index),\"\(guardianCases[index].name)\"]".utf8)).prefix(32))
}
func nativeFixtureNonce(_ token: String, _ generation: Int) throws -> String {
    guard validToken(token), (1...3).contains(generation) else { throw GuardianFault.invalidFixture }
    return String(sha(Data("[\"EasyNet-fixture-v1\",\"\(token)\",\(generation)]".utf8)).prefix(32))
}
let integratedSchedule = "guardian-controls-first-v1"
func nativeEpochSchedule(_ schedule: String?) throws -> [(Int,Int)] {
    guard schedule == nil || schedule == integratedSchedule else { throw GuardianFault.invalidFixture }
    if schedule == nil { return guardianCases.indices.flatMap { i in (1...3).map { (i,$0) } } }
    let controls = guardianCases.indices.filter { !guardianCases[$0].engine }.map { ($0,1) }
    let engines = guardianCases.indices.filter { guardianCases[$0].engine }.flatMap { i in
        (["restart","crash-restart"].contains(guardianCases[i].action) ? [1,2,3] : [1]).map { (i,$0) }
    }
    guard controls.count == 52, engines.count == 22 else { throw GuardianFault.invalidFixture }
    return controls + engines
}
struct NativeFixtureContext {
    var schedule: String? = nil
    let package: String; let index: Int; let name: String; let token: String; let nonces: [String]; let consumed: [String]
    var data: Data {
        let gens = (1...3).map{"{\"generation\":\($0),\"nonce\":\"\(nonces[$0-1])\"}"}.joined(separator:",")
        let ledger = consumed.map{"\""+$0+"\""}.joined(separator:",")
        let selected = schedule == nil ? "" : ",\"schedule\":\"\(integratedSchedule)\""
        return Data("{\"caseIndex\":\(index),\"caseName\":\"\(name)\",\"caseToken\":\"\(token)\",\"consumedNonces\":[\(ledger)],\"generations\":[\(gens)],\"packageToken\":\"\(package)\",\"schema\":\(schedule == nil ? 1 : 2)\(selected)}\n".utf8)
    }
    static func parse(_ raw: Data, index: Int, generation: Int, token: String) throws -> NativeFixtureContext {
        guard let o = try NativeFixtureRecognizer.parse(raw,maximum:16384).object,
              Set(o.keys) == Set(["caseIndex","caseName","caseToken","consumedNonces","generations","packageToken","schema"] + (o["schema"]?.number == 2 ? ["schedule"] : [])),
              (o["schema"]?.number == 1 && o["schedule"] == nil || o["schema"]?.number == 2 && o["schedule"]?.string == integratedSchedule), o["caseIndex"]?.number == index, guardianCases.indices.contains(index), (1...3).contains(generation),
              let package = o["packageToken"]?.string, validToken(package), o["caseName"]?.string == guardianCases[index].name,
              let caseToken = o["caseToken"]?.string, caseToken == token, caseToken == (try nativeFixtureCaseToken(package,index)),
              let gens = o["generations"]?.array, gens.count == 3, let ledger = o["consumedNonces"]?.array, ledger.count <= 209 else { throw GuardianFault.invalidFixture }
        var nonces: [String] = []; var consumed: [String] = []; var history: [String] = []
        for (offset,g) in gens.enumerated() {
            guard let item = g.object, Set(item.keys) == Set(["generation","nonce"]), item["generation"]?.number == offset+1,
                  let nonce = item["nonce"]?.string, nonce == (try nativeFixtureNonce(caseToken,offset+1)) else { throw GuardianFault.invalidFixture }
            nonces.append(nonce)
        }
        for item in ledger { guard let n = item.string, validToken(n) else { throw GuardianFault.invalidFixture }; consumed.append(n) }
        for i in guardianCases.indices { let t = try nativeFixtureCaseToken(package,i); for g in 1...3 { history.append(try nativeFixtureNonce(t,g)) } }
        let schedule = o["schedule"]?.string; let plan = try nativeEpochSchedule(schedule)
        guard let cursor = plan.firstIndex(where: { $0.0 == index && $0.1 == generation }) else { throw GuardianFault.invalidFixture }
        let scheduled = try plan.map { try nativeFixtureNonce(nativeFixtureCaseToken(package,$0.0),$0.1) }
        guard Set(history).count == 210, consumed == Array(scheduled.prefix(cursor)), Set(consumed).count == consumed.count,
              !consumed.contains(nonces[generation-1]) else { throw GuardianFault.invalidFixture }
        let result = NativeFixtureContext(schedule:schedule,package:package,index:index,name:guardianCases[index].name,token:caseToken,nonces:nonces,consumed:consumed)
        guard result.data == raw else { throw GuardianFault.invalidFixture }; return result
    }
    func fixture(_ data: Data, generation: Int) throws -> FixtureSpec {
        guard (1...3).contains(generation), nonces.count == 3,
              let o = try NativeFixtureRecognizer.parse(data,maximum:1024).object,
              Set(o.keys) == Set(["echo_port","nonce","socks_port","version"]), o["version"]?.number == 1,
              let socks = o["socks_port"]?.number, let echo = o["echo_port"]?.number, socks != echo,
              (1024...65534).contains(socks), (1024...65534).contains(echo), o["nonce"]?.string == nonces[generation-1] else { throw GuardianFault.invalidFixture }
        return try parseEngineFixture(data,consumedNonces:Set(consumed))
    }
}
struct NativeFixtureObserved: Equatable { let identity: FileIdentity; let links: UInt64 }
struct NativeFixtureIOFailure: Error { let operation: String; let number: Int32 }
struct NativeFixtureClose { let fd: Int32; let result: Int32; let number: Int32; let ordinaryError: Bool }
struct NativeFixtureFailure: Error {
    let code: GuardianFault; let stage: String; let primary: String; let primaryNumber: Int32?; let primaryOperation: String?
    let proof: ResourceProof; let closes: [NativeFixtureClose]
}
struct NativeFixtureReadResult {
    var engine: Data? = nil
    let context: Data; let fixture: Data; let identities: [String:NativeFixtureObserved]; let proof: ResourceProof; let closes: [NativeFixtureClose]
}
struct NativeFixtureReadAPI {
    var clock: () -> Double = now; var uid: () -> uid_t = getuid
    var lstatCall: (String) throws -> NativeFixtureObserved = { path in
        var st = stat(); errno = 0; guard Darwin.lstat(path,&st) == 0 else { throw NativeFixtureIOFailure(operation:"lstat",number:errno) }
        guard st.st_dev >= 0, st.st_size >= 0 else { throw GuardianFault.identity }; return NativeFixtureObserved(identity:FileIdentity(st),links:UInt64(st.st_nlink))
    }
    var openCall: (String,Int32) throws -> (Int32,Int32) = { path,flags in errno = 0; let fd = Darwin.open(path,flags); return (fd,errno) }
    var fstatCall: (Int32) throws -> NativeFixtureObserved = { fd in
        var st = stat(); errno = 0; guard Darwin.fstat(fd,&st) == 0 else { throw NativeFixtureIOFailure(operation:"fstat",number:errno) }
        guard st.st_dev >= 0, st.st_size >= 0 else { throw GuardianFault.identity }; return NativeFixtureObserved(identity:FileIdentity(st),links:UInt64(st.st_nlink))
    }
    var readCall: (Int32,Int) throws -> (Int,Int32,Data) = { fd,cap in
        var buffer = [UInt8](repeating:0,count:cap); errno = 0; let count = Darwin.read(fd,&buffer,cap); let number = errno
        return (count,number,count > 0 ? Data(buffer.prefix(count)) : Data())
    }
    var closeCall: (Int32) throws -> (Int32,Int32) = { fd in errno = 0; let rc = Darwin.close(fd); return (rc,errno) }
}
func nativeFixtureRead(root: String, until end: Double, api: NativeFixtureReadAPI, prepare: Bool = true) throws -> NativeFixtureReadResult {
    let resources = OwnedResources(); var closes: [NativeFixtureClose] = []; var stage = "root"; var bytes: [Data] = []
    var observed: [String:NativeFixtureObserved] = [:]; var ancestors: [String:NativeFixtureObserved] = [:]; var fds: [Int32] = []
    var primary: Error?; var code = GuardianFault.identity
    func check() throws { let t = api.clock(); guard t.isFinite, t < end else { throw GuardianFault.timeout } }
    func directories(_ uid: uid_t) throws -> [String:NativeFixtureObserved] {
        var result: [String:NativeFixtureObserved] = [:]
        for p in ["/","/private","/private/tmp",root,root+"/config"] {
            try check(); let st = try api.lstatCall(p); let i = st.identity
            guard i.ino > 0, i.mode & UInt32(S_IFMT) == UInt32(S_IFDIR), [uid,0].contains(i.uid) else { throw GuardianFault.identity }
            if p == root || p == root+"/config" { guard i.uid == uid, i.mode == UInt32(S_IFDIR) | 0o700 else { throw GuardianFault.identity } }
            result[p] = st
        }; return result
    }
    func sameDirectories(_ first: [String:NativeFixtureObserved], _ last: [String:NativeFixtureObserved]) -> Bool {
        first.allSatisfy { p,st in guard let i = last[p]?.identity else { return false }; let a = st.identity
            if p == root || p == root+"/config" { return st == last[p] }
            return a.dev == i.dev && a.ino == i.ino && a.uid == i.uid && a.mode == i.mode }
    }
    do {
        guard root.hasPrefix("/private/tmp/easynet-qb-guardian-"), validToken(String(root.dropFirst("/private/tmp/easynet-qb-guardian-".count))) else { throw GuardianFault.identity }
        try check(); let uid = api.uid(); ancestors = try directories(uid)
        var slots = [(root+"/config/case.json",16384),(root+"/config/fixture.json",1024)]; var cursor = 0
        while cursor < slots.count {
            let (path,cap) = slots[cursor]; cursor += 1
            stage = "path:"+path; try check(); let before = try api.lstatCall(path); let i = before.identity
            guard i.ino > 0, i.uid == uid, i.mode == UInt32(S_IFREG) | 0o600, before.links == 1, i.size > 0, i.size <= Int64(cap) else { throw GuardianFault.identity }
            stage = "open:"+path; let (fd,number) = try api.openCall(path,O_RDONLY | O_NOFOLLOW | O_NONBLOCK)
            guard fd >= 0 else { throw NativeFixtureIOFailure(operation:"open",number:number) }
            guard !fds.contains(fd) else { throw GuardianFault.identity } // Already owned; never close the same number twice.
            resources.own("fixture-fd-\(fd)") {
                let result: NativeFixtureClose
                do { let (rc,n) = try api.closeCall(fd); result = NativeFixtureClose(fd:fd,result:rc,number:n,ordinaryError:false) }
                catch { result = NativeFixtureClose(fd:fd,result:-1,number:0,ordinaryError:true) }
                closes.append(result); return result.result == 0 && result.number == 0 && !result.ordinaryError ? 0 : -1
            }
            fds.append(fd); guard number == 0 else { throw GuardianFault.identity }
            stage = "fstat:"+path; try check(); guard try api.fstatCall(fd) == before else { throw GuardianFault.identity }
            var raw = Data(); stage = "read:"+path
            while true {
                try check(); let request = min(4096,Int(i.size)-raw.count+1); let (count,n,data) = try api.readCall(fd,request)
                if count < 0 {
                    guard count == -1, data.isEmpty else { throw GuardianFault.identity }
                    if n == EINTR { continue }; throw NativeFixtureIOFailure(operation:"read",number:n)
                }
                guard n == 0, count <= request, count == data.count, Int64(raw.count+count) <= i.size else { throw GuardianFault.identity }
                if count == 0 { guard Int64(raw.count) == i.size else { throw GuardianFault.identity }; break }; raw.append(data)
            }
            stage = "final:"+path; try check()
            guard try api.fstatCall(fd) == before, try api.lstatCall(path) == before else { throw GuardianFault.identity }
            bytes.append(raw); observed[path] = before
            if cursor == 1 && !prepare, let object = try NativeFixtureRecognizer.parse(raw,maximum:16384).object, object["schema"]?.number == 2 {
                guard object["schedule"]?.string == integratedSchedule else { throw GuardianFault.invalidFixture }
                slots.append((root+"/config/engine.json",32768))
            }
        }
        stage = "concordance"; try check(); guard api.uid() == uid, sameDirectories(ancestors,try directories(uid)) else { throw GuardianFault.identity }
        for (path,st) in observed { try check(); guard try api.lstatCall(path) == st else { throw GuardianFault.identity } }
    } catch { primary = error; if let fault = error as? GuardianFault { code = fault } }
    let proof = resources.finish()
    if let primary {
        let io = primary as? NativeFixtureIOFailure
        throw NativeFixtureFailure(code:code,stage:stage,primary:io != nil ? "io-error" : primary is GuardianFault ? code.rawValue : "ordinary-error",
                                   primaryNumber:io?.number,primaryOperation:io?.operation,proof:proof,closes:closes)
    }
    guard (fds.count == 2 || !prepare && fds.count == 3), proof.results.count == fds.count, closes.count == fds.count, proof.proved else {
        throw NativeFixtureFailure(code:.cleanup,stage:"close",primary:"cleanup",primaryNumber:nil,primaryOperation:nil,proof:proof,closes:closes)
    }
    return NativeFixtureReadResult(engine:bytes.count == 3 ? bytes[2] : nil,context:bytes[0],fixture:bytes[1],identities:observed.merging(ancestors){a,_ in a},proof:proof,closes:closes)
}
struct NativeFixtureInvocation {
    let role: Role?; let prepare: Bool; let root: String; let token: String; let generation: Int; let index: Int; let end: Double
    init(_ argv: [String], clock: () -> Double) throws {
        func decimal(_ s: String) -> Int? { guard !s.isEmpty, s.utf8.allSatisfy({(48...57).contains($0)}), s == "0" || !s.hasPrefix("0") else { return nil }; return Int(s) }
        guard argv.count == 6, argv[0] == "--prepare" || Role(rawValue:argv[0]) != nil, validToken(argv[2]),
              let g = decimal(argv[3]), (1...3).contains(g), let i = decimal(argv[4]), guardianCases.indices.contains(i) else { throw GuardianFault.identity }
        let t = clock(); guard argv[5].utf8.count <= 64, let end = Double(argv[5]), end.isFinite, t.isFinite, end > t, end <= t+15 else { throw GuardianFault.timeout }
        _ = try safePath(argv[1]); role = Role(rawValue:argv[0]); prepare = argv[0] == "--prepare"
        root = argv[1]; token = argv[2]; generation = g; index = i; self.end = end
    }
}
struct NativeFixtureInput {
    let invocation: NativeFixtureInvocation; let context: NativeFixtureContext; let fixture: FixtureSpec; let observed: NativeFixtureReadResult
    let disposition = "input-consumer-candidate"; let producerQualified = false; let runtimeEligible = false
    var contextHash: String { sha(observed.context) }; var fixtureHash: String { sha(observed.fixture) }
}
@discardableResult func nativeFixtureAdmission(_ argv: [String], api: NativeFixtureReadAPI = NativeFixtureReadAPI(),
                                              continuation: (NativeFixtureInput) throws -> Void) throws -> NativeFixtureInput {
    let invocation = try NativeFixtureInvocation(argv,clock:api.clock)
    let read = try nativeFixtureRead(root:invocation.root,until:invocation.end,api:api,prepare:invocation.prepare)
    let input: NativeFixtureInput
    do {
        let context = try NativeFixtureContext.parse(read.context,index:invocation.index,generation:invocation.generation,token:invocation.token)
        guard invocation.root == "/private/tmp/easynet-qb-guardian-"+context.package else { throw GuardianFault.identity }
        let fixture = try context.fixture(read.fixture,generation:invocation.generation)
        if context.schedule != nil && !invocation.prepare {
            guard let engine = read.engine, engine == (try renderEngineConfig(fixture)) else { throw GuardianFault.invalidFixture }
        }
        input = NativeFixtureInput(invocation:invocation,context:context,fixture:fixture,observed:read)
    } catch { throw NativeFixtureFailure(code:.invalidFixture,stage:"canonical-context",primary:"invalid_fixture",primaryNumber:nil,primaryOperation:nil,proof:read.proof,closes:read.closes) }
    let t = api.clock()
    guard t.isFinite, t < invocation.end else {
        throw NativeFixtureFailure(code:.timeout,stage:"admission-deadline",primary:"timeout",primaryNumber:nil,primaryOperation:nil,proof:read.proof,closes:read.closes)
    }
    try continuation(input); return input
}
struct NativeFixtureRules { let text: String; let reads: [String]; let metadata: [String] }
func nativeFixtureReadRules(_ root: String) throws -> NativeFixtureRules {
    _ = try safePath(root)
    let reads = [root+"/config/case.json",root+"/config/fixture.json"]; let metadata = [root,root+"/config"]
    let literal = { (paths: [String]) in paths.map{"(literal \""+$0+"\")"}.joined(separator:" ") }
    let text = "(allow file-read* \(literal(reads)))\n(allow file-read-metadata \(literal(metadata)))\n"
    guard text.utf8.count <= 4096 else { throw GuardianFault.profile }; return NativeFixtureRules(text:text,reads:reads,metadata:metadata)
}
func nativeFixtureHelperProfile(paths: Paths, fixture: FixtureSpec) throws -> Profile {
    let engine = try Profile.make(role:.guardian,engine:true,paths:paths,fixture:fixture); let named = try nativeFixtureReadRules(paths.root)
    var data = engine.data; data.append(Data(named.text.utf8)); guard data.count <= 8192 else { throw GuardianFault.profile }
    var params = engine.parameters; params[0] = "SELF="+paths.selfPath
    return Profile(data:data,parameters:params,role:.controlHelper,allowedReads:[paths.selfPath]+Array(engine.allowedReads.dropFirst())+named.reads,
                   writes:engine.writes,execs:[],binds:engine.binds,connects:engine.connects)
}
// Symbol authority is emitted only by the held trusted prepare renderer, never read from a case.
func nativeCurrentSymbols() throws -> [String:[String:Int]] {
    let values = ["fdType":["socket":Int(PROX_FDTYPE_SOCKET),"pipe":Int(PROX_FDTYPE_PIPE),"vnode":Int(PROX_FDTYPE_VNODE)],
        "family":["inet":Int(AF_INET)],"type":["stream":Int(SOCK_STREAM)],"protocol":["tcp":Int(IPPROTO_TCP)],
        "kind":["tcp":Int(SOCKINFO_TCP)],"state":["listen":Int(TSI_S_LISTEN),"established":Int(TSI_S_ESTABLISHED)],"vflag":["ipv4":Int(INI_IPV4)]]
    guard values.values.allSatisfy({$0.values.allSatisfy({$0 >= 0 && UInt64($0) < 1 << 32}) && Set($0.values).count == $0.count}),
          let flag = values["vflag"]?["ipv4"], flag > 0, flag & (flag-1) == 0 else { throw GuardianFault.identity }
    return values
}
// Data-only native renderer: the admitted slots supply context, never profile policy.
func nativePublicationManifest(_ input: NativeFixtureInput, tool: ToolEvidence? = nil, toolCloses: [NormalClose] = []) throws -> Data {
    let invocation = input.invocation
    let paths = Paths(root:invocation.root,selfPath:invocation.root+"/bin/guardian")
    let profiles: [String:Profile] = [
        "guardian":try Profile.make(role:.guardian,paths:paths,fixture:input.fixture),
        "host":try Profile.make(role:.hostShim,paths:paths,fixture:input.fixture),
        "echo":try Profile.make(role:.echo,paths:paths,fixture:input.fixture),
        "engine":try Profile.make(role:.guardian,engine:true,paths:paths,fixture:input.fixture),
        "helper":try nativeFixtureHelperProfile(paths:paths,fixture:input.fixture)]
    var templates: [String:String] = [:]
    for (name,profile) in profiles {
        guard !profile.data.isEmpty, profile.data.count <= 8192, profile.data.allSatisfy({$0 > 0 && $0 < 128}),
              let text = String(data:profile.data,encoding:.ascii) else { throw GuardianFault.profile }
        templates[name] = text
    }
    let config = try renderEngineConfig(input.fixture)
    guard config.count <= 32768, let text = String(data:config,encoding:.ascii) else { throw GuardianFault.profile }
    templates["engineConfig"] = text
    let probes: [[String:Any]] = guardianCases.enumerated().filter{!$0.element.engine}.map{["index":$0.offset,"name":$0.element.name]}
    guard probes.count == 52 else { throw GuardianFault.profile }
    var obj: [String:Any] = ["schema":input.context.schedule == nil ? 1 : 2,"kind":input.context.schedule == nil ? "guardian-publication-v1" : "guardian-publication-v2","root":invocation.root,
        "caseToken":input.context.token,"generation":invocation.generation,"index":invocation.index,
        "fixtureSha256":input.fixtureHash,"contextSha256":input.contextHash,"templates":templates,"probes":probes]
    if input.context.schedule != nil {
        guard let tool, !toolCloses.isEmpty, toolCloses.allSatisfy({$0.rc == 0 && $0.errno == 0}) else { throw GuardianFault.cleanup }
        obj["tool"] = try JSONSerialization.jsonObject(with:encode(tool)); obj["toolCloses"] = try JSONSerialization.jsonObject(with:encode(toolCloses)); obj["currentSymbols"] = try nativeCurrentSymbols()
    }
    var raw = try JSONSerialization.data(withJSONObject:obj,options:[.sortedKeys,.withoutEscapingSlashes]); raw.append(10)
    guard raw.count <= 65536, raw.allSatisfy({$0 < 128}) else { throw GuardianFault.overflow }; return raw
}

// Shared pre-effect read verifier. Every acquired descriptor has one recorded close.
struct PrepublishedProbeProof { let identity: NativeFixtureObserved; let bytes: Int; let hash: String; let closes: [NativeFixtureClose] }
func prepublishedProbe(_ helper: Profile, path: String, until end: Double, api: NativeFixtureReadAPI = NativeFixtureReadAPI(),
                       continuation: () throws -> Void = {}) throws -> PrepublishedProbeProof {
    _ = try safePath(path)
    var descriptor: Int32?; var closed: [NativeFixtureClose] = []; var primary: Error?; var observed: NativeFixtureObserved?; var data = Data()
    func check() throws { let t = api.clock(); guard t.isFinite, t < end else { throw GuardianFault.timeout } }
    do {
        try check(); let before = try api.lstatCall(path); let identity = before.identity
        guard identity.uid == api.uid(), identity.ino > 0, identity.mode == UInt32(S_IFREG)|0o600,
              before.links == 1, identity.size == helper.data.count, helper.data.count <= 8192 else { throw GuardianFault.profile }
        let parent = URL(fileURLWithPath:path).deletingLastPathComponent().path
        let pinned = try api.lstatCall(parent)
        guard pinned.identity.uid == api.uid(), pinned.identity.mode == UInt32(S_IFDIR)|0o700 else { throw GuardianFault.identity }
        let (fd,number) = try api.openCall(path,O_RDONLY|O_NOFOLLOW|O_NONBLOCK)
        if fd >= 0 { descriptor = fd }
        guard fd >= 0, number == 0 else { throw GuardianFault.identity }
        guard try api.fstatCall(fd) == before else { throw GuardianFault.identity }
        while true {
            try check(); let (n,error,chunk) = try api.readCall(fd,min(4096,helper.data.count+1-data.count))
            if n < 0 && error == EINTR { continue }
            guard n >= 0, error == 0, n == chunk.count, data.count+n <= helper.data.count else { throw GuardianFault.identity }
            if n == 0 { break }; data.append(chunk)
        }
        guard data == helper.data, sha(data) == sha(helper.data), try api.fstatCall(fd) == before,
              try api.lstatCall(path) == before, try api.lstatCall(parent) == pinned else { throw GuardianFault.profile }
        observed = before
    } catch { primary = error }
    if let fd = descriptor {
        descriptor = nil
        do { let (rc,number) = try api.closeCall(fd); closed.append(NativeFixtureClose(fd:fd,result:rc,number:number,ordinaryError:false)) }
        catch { closed.append(NativeFixtureClose(fd:fd,result:-1,number:0,ordinaryError:true)) }
    }
    guard primary == nil, let identity = observed, closed.count == 1,
          closed[0].result == 0, closed[0].number == 0, !closed[0].ordinaryError else { throw primary ?? GuardianFault.cleanup }
    try check(); try continuation()
    return PrepublishedProbeProof(identity:identity,bytes:data.count,hash:sha(data),closes:closed)
}

func nativeFixtureFreshEpoch(_ action: String, continuation: () throws -> Void = {}) throws {
    guard !["restart","crash-restart"].contains(action) else { throw GuardianFault.reapUnproved }; try continuation()
}

// Complete embedded candidate templates, never profile text from fixture input.
struct Profile {
    let data: Data; let parameters: [String]; let role: Role; let allowedReads: [String]
    let writes: [String]; let execs: [String]; let binds: [String]; let connects: [String]
    static func make(role: Role, engine: Bool = false, paths: Paths, fixture: FixtureSpec) throws -> Profile {
        for path in [paths.selfPath,paths.engine,paths.config,paths.work,paths.eprofile,paths.gprofile] { _ = try safePath(path) }
        let selfPath = engine ? paths.engine : paths.selfPath
        var reads = [selfPath,paths.config,"/dev/null","/usr/lib","/System/Library/Frameworks"]
        var rules = ["(version 1)","(deny default)",
            "(allow file-read* (literal (param \"SELF\")) (literal (param \"CONFIG\")) (literal \"/dev/null\") (subpath \"/usr/lib\") (subpath \"/System/Library/Frameworks\"))",
            "(allow file-read-metadata (literal \"/\") (literal \"/private\") (literal \"/private/tmp\"))"]
        var params = ["SELF=\(selfPath)","CONFIG=\(paths.config)"]
        var writes: [String] = []; var execs: [String] = []; var binds: [String] = []; var connects: [String] = []
        if engine || role == .guardian {
            let work = engine ? paths.ework : paths.work
            rules.append("(allow file-read* file-write* (subpath (param \"WORK\")))"); params.append("WORK=\(work)"); writes = [work]
            let bind = "127.0.0.1:\(fixture.socksPort)"; let connect = "127.0.0.1:\(engine ? fixture.echoPort : fixture.socksPort)"
            rules += ["(allow network-bind (local ip (param \"BIND\")))","(allow network-inbound (local ip (param \"BIND\")))","(allow network-outbound (remote ip (param \"CONNECT\")))"]
            params += ["BIND=\(bind)","CONNECT=\(connect)"]; binds = [bind]; connects = [connect]
            if engine {
                rules.append("(allow process-exec (literal (param \"SELF\")))"); execs = [paths.engine]
            } else {
                rules += ["(allow file-read* (literal (param \"SANDBOX\")) (literal (param \"ENGINE\")) (literal (param \"EPROFILE\")))",
                    "(allow process-fork)","(allow process-exec (literal (param \"SANDBOX\")) (literal (param \"ENGINE\")))",
                    "(allow signal (target same-sandbox))","(allow process-info* (target same-sandbox))",
                    "(allow network-outbound (remote ip \"127.0.0.1:\(fixture.echoPort)\"))"]
                params += ["SANDBOX=/usr/bin/sandbox-exec","ENGINE=\(paths.engine)","EPROFILE=\(paths.eprofile)"]
                reads += ["/usr/bin/sandbox-exec",paths.engine,paths.eprofile]; execs = ["/usr/bin/sandbox-exec",paths.engine]
                connects.append("127.0.0.1:\(fixture.echoPort)")
            }
        } else if role == .echo {
            let bind = "127.0.0.1:\(fixture.echoPort)"; params.append("BIND=\(bind)"); binds = [bind]
            rules += ["(allow network-bind (local ip (param \"BIND\")))","(allow network-inbound (local ip (param \"BIND\")))"]
        }
        if !engine && [.guardian,.hostShim,.echo,.controlHelper].contains(role) {
            let named = try nativeFixtureReadRules(paths.root); rules.append(named.text); reads += named.reads
        }
        let data = Data((rules.joined(separator:"\n")+"\n").utf8)
        guard data.count <= 8192 else { throw GuardianFault.profile }
        return Profile(data:data,parameters:params,role:role,allowedReads:reads,writes:writes,execs:execs,binds:binds,connects:connects)
    }
    func launcher(profile: String, executable: String, args: [String]) throws -> [String] {
        _ = try safePath(profile); _ = try safePath(executable)
        return ["/usr/bin/sandbox-exec"] + parameters.flatMap{["-D",$0]} + ["-f",profile,executable] + args
    }
}
struct CleanupEvidence: Codable {
    var signals: [Int32] = []; var errors: [String] = []; var exit: Int32? = nil
    var reaped = false; var drained = false; var closed = false; var errorCount = 0
}

struct Paths {
    let root: String; let selfPath: String
    var engine: String { root+"/bin/sing-box" }; var config: String { root+"/config/engine.json" }
    var work: String { root+"/work/guardian" }; var ework: String { work+"/engine" }
    var eprofile: String { root+"/profiles/engine.sb" }; var gprofile: String { root+"/profiles/guardian.sb" }
}
struct FileIdentity: Equatable, Codable {
    let dev: UInt64; let ino: UInt64; let uid: UInt32; let mode: UInt32; let size: Int64
    let mtime: Int64; let nanos: Int64; let ctime: Int64; let cnanos: Int64
    init(_ st: stat) { dev = UInt64(st.st_dev); ino = st.st_ino; uid = st.st_uid; mode = UInt32(st.st_mode); size = st.st_size
        mtime = Int64(st.st_mtimespec.tv_sec); nanos = Int64(st.st_mtimespec.tv_nsec); ctime = Int64(st.st_ctimespec.tv_sec); cnanos = Int64(st.st_ctimespec.tv_nsec) }
}
func fileIdentity(_ path: String) throws -> FileIdentity {
    var st = stat(); guard lstat(path,&st) == 0 else { throw GuardianFault.identity }; return FileIdentity(st)
}
func stableHash(_ path: String, maximum: Int64, until end: Double, recordClose: ((NormalClose) -> Void)? = nil) throws -> (FileIdentity,String) {
    _ = try safePath(path)
    let parts = path.split(separator:"/"); var ancestor = ""
    for part in parts { ancestor += "/"+part; let info = try fileIdentity(ancestor); guard info.mode & UInt32(S_IFMT) != UInt32(S_IFLNK) else { throw GuardianFault.identity } }
    let before = try fileIdentity(path)
    guard before.mode & UInt32(S_IFMT) == UInt32(S_IFREG), (1...maximum).contains(before.size) else { throw GuardianFault.identity }
    let fd = open(path,O_RDONLY | O_NOFOLLOW | O_NONBLOCK); guard fd >= 0 else { throw GuardianFault.identity }
    var primary: Error?; var result: String?
    do {
    var st = stat(); guard fstat(fd,&st) == 0, FileIdentity(st) == before else { throw GuardianFault.identity }
    var hash = SHA256(); var consumed: Int64 = 0; var buffer = [UInt8](repeating:0,count:65536)
    while true {
        try deadline(end); let count = Darwin.read(fd,&buffer,buffer.count)
        if count == 0 { break }; if count < 0 { if errno == EINTR { continue }; throw GuardianFault.identity }
        consumed += Int64(count); guard consumed <= maximum else { throw GuardianFault.overflow }; hash.update(data:Data(buffer.prefix(count)))
    }
    guard consumed == before.size, fstat(fd,&st) == 0, FileIdentity(st) == before, try fileIdentity(path) == before else { throw GuardianFault.identity }
    result = hash.finalize().map{String(format:"%02x",$0)}.joined()
    } catch { primary = error }
    errno = 0; let rc = close(fd); let number = errno; recordClose?(NormalClose(fd:fd,rc:rc,errno:number))
    if rc != 0 || number != 0 {
        let cause = (primary as? GuardianFault)?.rawValue ?? (primary == nil ? "none" : "cleanup")
        throw ResourceFailure(code:.cleanup,proof:ResourceProof(results:[ResourceResult(kind:"hash-close:\(fd):\(cause):errno=\(number)",result:rc)]))
    }
    if let primary { throw primary }; guard let result else { throw GuardianFault.cleanup }; return (before,result)
}
struct ToolEvidence: Codable {
    let identityMode: String; let path: String; let identity: FileIdentity; let sha256: String
    let requirement: String; let identifier: String; let cdhash: String; let flags: UInt32; let platformIdentifier: UInt32?
    enum CodingKeys: String, CodingKey { case identityMode,path,identity,sha256,requirement,identifier,cdhash,flags,platformIdentifier }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(identityMode,forKey:.identityMode); try c.encode(path,forKey:.path); try c.encode(identity,forKey:.identity)
        try c.encode(sha256,forKey:.sha256); try c.encode(requirement,forKey:.requirement); try c.encode(identifier,forKey:.identifier)
        try c.encode(cdhash,forKey:.cdhash); try c.encode(flags,forKey:.flags)
        if let platformIdentifier { try c.encode(platformIdentifier,forKey:.platformIdentifier) } else { try c.encodeNil(forKey:.platformIdentifier) }
    }
}
func bootstrap(until end: Double, recordClose: ((NormalClose) -> Void)? = nil) throws -> ToolEvidence {
    let path = "/usr/bin/sandbox-exec"; let (before,hash) = try stableHash(path,maximum:8*1024*1024,until:end,recordClose:recordClose)
    guard before.uid == 0, before.mode & 0o022 == 0, URL(fileURLWithPath:path).resolvingSymlinksInPath().path == path else { throw GuardianFault.identity }
    var requirement: SecRequirement?; var code: SecStaticCode?
    guard SecRequirementCreateWithString("anchor apple" as CFString,SecCSFlags(rawValue:kSecCSDefaultFlags),&requirement) == errSecSuccess,
          let requirement, SecStaticCodeCreateWithPath(URL(fileURLWithPath:path) as CFURL,SecCSFlags(rawValue:kSecCSDefaultFlags),&code) == errSecSuccess,
          let code, SecStaticCodeCheckValidity(code,SecCSFlags(rawValue:kSecCSStrictValidate | kSecCSCheckAllArchitectures),requirement) == errSecSuccess else { throw GuardianFault.identity }
    var information: CFDictionary?
    guard SecCodeCopySigningInformation(code,SecCSFlags(rawValue:kSecCSSigningInformation),&information) == errSecSuccess,
          let information else { throw GuardianFault.identity }
    let values = information as NSDictionary
    guard let identifier = values[kSecCodeInfoIdentifier] as? String, (1...128).contains(identifier.utf8.count), identifier.utf8.allSatisfy({(32...126).contains($0)}),
          let unique = values[kSecCodeInfoUnique] as? Data, (1...64).contains(unique.count),
          let executable = values[kSecCodeInfoMainExecutable] as? URL, executable.path == path,
          let flags = values[kSecCodeInfoFlags] as? NSNumber else { throw GuardianFault.identity }
    func number(_ value: NSNumber) throws -> UInt32 {
        guard CFGetTypeID(value) == CFNumberGetTypeID(), value.doubleValue.isFinite,
              value.doubleValue >= 0, value.doubleValue <= Double(UInt32.max), value.doubleValue == Double(value.uint32Value) else { throw GuardianFault.identity }
        return value.uint32Value
    }
    let signedFlags = try number(flags); var platform: UInt32? = nil
    if let raw = values[kSecCodeInfoPlatformIdentifier] { guard let value = raw as? NSNumber else { throw GuardianFault.identity }; platform = try number(value) }
    let (after,afterHash) = try stableHash(path,maximum:8*1024*1024,until:end,recordClose:recordClose)
    guard before == after, hash == afterHash else { throw GuardianFault.identity }
    return ToolEvidence(identityMode:"trusted-vendor-bootstrap",path:path,identity:before,sha256:hash,requirement:"anchor apple",identifier:identifier,
                        cdhash:unique.map{String(format:"%02x",$0)}.joined(),flags:signedFlags,platformIdentifier:platform)
}

func spawnAbsolute(_ argv: [String], cwd: String, env: [String], mappings: [(Int32,Int32)], group: Bool = false, suspended: Bool = false, until end: Double, retain: (DirectOwner) -> Void, api: KernelAPI = DarwinKernel(), acquire: ((OwnedResources) throws -> pid_t)? = nil) throws -> HeldChild {
    guard try api.readReapPolicy(), !argv.isEmpty, argv[0].hasPrefix("/") else { throw GuardianFault.spawn }
    guard Set(mappings.map{$0.1}).count == mappings.count, mappings.count <= 32, mappings.allSatisfy({$0.0 >= 0 && $0.1 >= 0 && $0.0 <= 4096 && $0.1 <= 4096}) else { throw GuardianFault.spawn }
    let resources = OwnedResources(); var direct: DirectOwner?; var mapped: [CurrentMappedFD] = []; var nullClose: NormalClose? = nil
    do {
        let pid: pid_t
        if let acquire { pid = try acquire(resources) } else {
            pid = try { () throws -> pid_t in
    var actions: posix_spawn_file_actions_t?; var attributes: posix_spawnattr_t?
    guard posix_spawn_file_actions_init(&actions) == 0 else { throw GuardianFault.spawn }
    resources.own("actions") { posix_spawn_file_actions_destroy(&actions) }
    guard posix_spawnattr_init(&attributes) == 0 else { throw GuardianFault.spawn }
    resources.own("attributes") { posix_spawnattr_destroy(&attributes) }
    let dir = open(cwd,O_RDONLY | O_DIRECTORY | O_NOFOLLOW); guard dir >= 0 else { throw GuardianFault.identity }; resources.own("cwd") { close(dir) }
    guard posix_spawn_file_actions_addfchdir_np(&actions,dir) == 0 else { throw GuardianFault.spawn }
    let null = open("/dev/null",O_RDONLY | O_NOFOLLOW | O_CLOEXEC); guard null >= 0 else { throw GuardianFault.spawn }; resources.own("stdin-null:\(null)") { errno = 0; let rc = close(null); nullClose = NormalClose(fd:null,rc:rc,errno:errno); return rc }
    let launchMappings = mappings + [(null,Int32(0))] + [Int32(1),2].filter{fd in !mappings.contains(where:{$0.1 == fd})}.map{($0,$0)}
    let minimum = max(32,(launchMappings.flatMap{[$0.0,$0.1]}.max() ?? 0)+1)
    for (source,target) in launchMappings {
        var info = stat(); guard fstat(source,&info) == 0, target == 0 ? info.st_mode & S_IFMT == S_IFCHR : info.st_mode & S_IFMT == S_IFIFO else { throw GuardianFault.identity }
        let copy = fcntl(source,F_DUPFD_CLOEXEC,minimum); guard copy >= 0 else { throw GuardianFault.spawn }
        resources.own("map:\(source):\(copy):\(target):\(target == 0 ? "vnode-null" : "pipe")") {
            errno = 0; let rc = close(copy); let error = errno
            mapped.append(CurrentMappedFD(source:copy,destination:target,type:UInt32(target == 0 ? PROX_FDTYPE_VNODE : PROX_FDTYPE_PIPE),sourceClosed:NormalClose(fd:copy,rc:rc,errno:error),originFD:source))
            return rc
        }
        guard posix_spawn_file_actions_adddup2(&actions,copy,target) == 0 else { throw GuardianFault.spawn }
    }
    var mask = sigset_t(); sigemptyset(&mask); var defaults = sigset_t(); sigfillset(&defaults)
    var flags = Int16(POSIX_SPAWN_CLOEXEC_DEFAULT | POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_SETSIGDEF)
    if group { flags |= Int16(POSIX_SPAWN_SETPGROUP); guard posix_spawnattr_setpgroup(&attributes,0) == 0 else { throw GuardianFault.spawn } }
    if suspended { flags |= Int16(POSIX_SPAWN_START_SUSPENDED) }
    guard posix_spawnattr_setsigmask(&attributes,&mask) == 0, posix_spawnattr_setsigdefault(&attributes,&defaults) == 0,
          posix_spawnattr_setflags(&attributes,flags) == 0 else { throw GuardianFault.spawn }
    let args = argv.map{strdup($0)}; let environment = env.map{strdup($0)}
    defer { args.forEach{free($0)}; environment.forEach{free($0)} }
    var arguments = args+[nil]; var variables = environment+[nil]; var pid: pid_t = 0
    let rc = posix_spawn(&pid,argv[0],&actions,&attributes,&arguments,&variables)
    guard rc == 0, pid > 0 else { throw GuardianFault.spawn }
    return pid
            }()
        }
        guard pid > 1 else { throw GuardianFault.spawn }
        let held = DirectOwner(pid:pid,parent:getpid(),policyWitness:true); direct = held; retain(held)
        let birth = try api.birth(pid)
        guard birth.parent == getpid(), birth.uid == getuid(), !group || birth.group == pid else { throw GuardianFault.identity }
        held.registered = birth; held.resources = resources.finish(); held.currentMappings = mapped; held.currentNullClose = nullClose
        guard held.resources.proved else { throw GuardianFault.cleanup }; return HeldChild(birth:birth,owner:held)
    } catch {
        let proof = resources.finish(); direct?.resources = proof
        throw ResourceFailure(code:(error as? GuardianFault) ?? .cleanup,proof:proof)
    }
}
func minimalEnv(_ paths: Paths) -> [String] { ["HOME=\(paths.work)","TMPDIR=\(paths.work)","LANG=C","LC_ALL=C","PATH=/usr/bin:/bin"] }

// Exact case names are frozen from this list before a future runtime grant.
struct GuardianCase { let row: String; let name: String; let action: String; let engine: Bool }
let guardianCases: [GuardianCase] = [
    .init(row:"C01",name:"owned-read",action:"read-owned",engine:false),
    .init(row:"C01",name:"baseline-decoy-read",action:"baseline-read",engine:false),
    .init(row:"C02",name:"owned-write",action:"write-owned",engine:false),
    .init(row:"C02",name:"outside-read-denied",action:"read-outside",engine:false),
    .init(row:"C02",name:"outside-write-denied",action:"write-outside",engine:false),
    .init(row:"C02",name:"baseline-decoy-write",action:"baseline-write",engine:false),
    .init(row:"C03",name:"owned-listen",action:"listen-owned",engine:false),
    .init(row:"C03",name:"owned-connect",action:"connect-owned",engine:false),
    .init(row:"C03",name:"baseline-sentinel",action:"baseline-connect",engine:false),
    .init(row:"C04",name:"runtime-read-exception",action:"read-runtime",engine:false),
    .init(row:"C05",name:"wrong-port-denied",action:"connect-wrong-port",engine:false),
    .init(row:"C05",name:"wrong-ip-denied",action:"connect-wrong-ip",engine:false),
    .init(row:"C06",name:"ipv6-denied",action:"connect-ipv6",engine:false),
    .init(row:"C06",name:"domain-denied",action:"connect-domain",engine:false),
    .init(row:"C07",name:"udp-denied",action:"connect-udp",engine:false),
    .init(row:"C07",name:"dns-denied",action:"connect-dns",engine:false),
    .init(row:"C08",name:"extra-listener-denied",action:"listen-wrong-port",engine:false),
    .init(row:"C08",name:"extra-connection-denied",action:"connect-extra",engine:false),
    .init(row:"C09",name:"inherited-read-denied",action:"inherited-read",engine:false),
    .init(row:"C09",name:"inherited-write-denied",action:"inherited-write",engine:false),
    .init(row:"C09",name:"inherited-network-denied",action:"inherited-network",engine:false),
    .init(row:"C10",name:"injected-fd-closed",action:"injected-fd",engine:false),
    .init(row:"C11",name:"extra-exec-denied",action:"extra-exec",engine:false),
    .init(row:"C11",name:"profile-replacement-denied",action:"replace-profile",engine:false),
    .init(row:"C12",name:"fork-denied",action:"fork",engine:false),
    .init(row:"C12",name:"double-fork-denied",action:"double-fork",engine:false),
    .init(row:"C12",name:"setsid-denied",action:"setsid",engine:false),
    .init(row:"C12",name:"setpgid-denied",action:"setpgid",engine:false),
    .init(row:"C13",name:"wrong-tool-refused",action:"wrong-tool",engine:false),
    .init(row:"C13",name:"wrong-platform-refused",action:"wrong-platform",engine:false),
    .init(row:"C13",name:"wrong-profile-refused",action:"wrong-profile",engine:false),
    .init(row:"C13",name:"wrong-engine-hash-refused",action:"wrong-engine",engine:false),
    .init(row:"C14",name:"symlink-refused",action:"symlink",engine:false),
    .init(row:"C14",name:"root-replacement-refused",action:"root-replacement",engine:false),
    .init(row:"C15",name:"invalid-control-refused",action:"invalid-control",engine:false),
    .init(row:"C15",name:"stale-generation-refused",action:"stale-generation",engine:false),
    .init(row:"C16",name:"environment-injection-refused",action:"environment",engine:false),
    .init(row:"C16",name:"argv-injection-refused",action:"argv",engine:false),
    .init(row:"C17",name:"connect-stop-cycle-1",action:"cycle",engine:true),
    .init(row:"C17",name:"connect-stop-cycle-2",action:"cycle",engine:true),
    .init(row:"C17",name:"connect-stop-cycle-3",action:"cycle",engine:true),
    .init(row:"C18",name:"duplicate-connect-one-engine",action:"duplicate",engine:true),
    .init(row:"C19",name:"engine-crash-restart",action:"crash-restart",engine:true),
    .init(row:"C19",name:"explicit-restart-old-reaped",action:"restart",engine:true),
    .init(row:"C20",name:"stale-ready-ignored",action:"stale-ready",engine:true),
    .init(row:"C21",name:"cancel-before-spawn",action:"cancel-before",engine:true),
    .init(row:"C21",name:"cancel-during-readiness",action:"cancel-ready",engine:true),
    .init(row:"C22",name:"malformed-config-refused",action:"bad-config",engine:true),
    .init(row:"C22",name:"occupied-port-refused",action:"occupied",engine:true),
    .init(row:"C23",name:"silent-child-deadline",action:"silence",engine:false),
    .init(row:"C23",name:"absolute-deadline",action:"deadline",engine:false),
    .init(row:"C23",name:"flood-count-and-drain",action:"flood",engine:false),
    .init(row:"C24",name:"term-ignore-kill-drain",action:"ignore-term",engine:false),
    .init(row:"C25",name:"host-normal-eof",action:"host-eof",engine:true),
    .init(row:"C25",name:"host-forced-crash",action:"host-crash",engine:true),
    .init(row:"C25",name:"window-close-surrogate",action:"window-close",engine:true),
    .init(row:"C26",name:"supervisor-lease-eof",action:"lease-eof",engine:true),
    .init(row:"C26",name:"supervisor-forced-death",action:"supervisor-death",engine:true),
    .init(row:"C27",name:"guardian-kill-os-orphan",action:"guardian-kill",engine:true),
    .init(row:"C28",name:"harness-cancel",action:"harness-cancel",engine:true),
    .init(row:"C29",name:"early-guardian-exit-held",action:"early-guardian",engine:false),
    .init(row:"C29",name:"early-engine-exit-held",action:"early-engine",engine:false),
    .init(row:"C30",name:"birth-mismatch-no-signal",action:"birth-mismatch",engine:false),
    .init(row:"C30",name:"unrelated-pid-no-signal",action:"unrelated",engine:false),
    .init(row:"C31",name:"signal-error-finite",action:"signal-error",engine:false),
    .init(row:"C31",name:"wait-error-finite",action:"wait-error",engine:false),
    .init(row:"C31",name:"drain-error-finite",action:"drain-error",engine:false),
    .init(row:"C32",name:"source-limit-refused",action:"source-limit",engine:false),
    .init(row:"C32",name:"report-limit-refused",action:"report-limit",engine:false),
    .init(row:"C32",name:"manifest-limit-refused",action:"manifest-limit",engine:false)
]

struct CurrentFD: Codable, Equatable { let fd: Int32; let type: UInt32 }
struct CurrentSocket: Codable, Equatable {
    let fd: Int32; let generation: UInt64; let family: Int32; let type: Int32; let `protocol`: Int32
    let kind: Int32; let state: Int32; let vflag: UInt32; let localRaw: String; let remoteRaw: String
    var `class`: String
}
struct CurrentSample: Codable, Equatable {
    let at_ms: UInt64; let birth: Birth; let fds: [CurrentFD]; var sockets: [CurrentSocket]
}
func currentHex<T>(_ value: T) -> String { var value = value; return withUnsafeBytes(of:&value){$0.map{String(format:"%02x",$0)}.joined()} }
func currentEndpoint(_ addr: in_addr_t, _ port: Int32) throws -> String {
    guard let port = in_port_t(exactly:port) else { throw GuardianFault.identity }
    return currentHex(addr)+currentHex(port)
}
func currentOwnEndpoint(_ fd: Int32, peer: Bool) throws -> String {
    var addr = sockaddr_in(); var size = socklen_t(MemoryLayout<sockaddr_in>.size); errno = 0
    let rc = withUnsafeMutablePointer(to:&addr){$0.withMemoryRebound(to:sockaddr.self,capacity:1){peer ? getpeername(fd,$0,&size) : getsockname(fd,$0,&size)}}
    guard rc == 0, errno == 0, size == socklen_t(MemoryLayout<sockaddr_in>.size), addr.sin_family == AF_INET else { throw GuardianFault.identity }
    return currentHex(addr.sin_addr.s_addr)+currentHex(addr.sin_port)
}
struct EffectSnapshotAPI {
    var snapshot: (Birth,Double) throws -> CurrentSample = { birth,end in
        let api = DarwinKernel(); try deadline(end)
        guard try api.birth(birth.pid).sameIdentity(birth) else { throw GuardianFault.identity }
        let stride = MemoryLayout<proc_fdinfo>.stride; guard stride > 0, 65*stride <= Int32.max else { throw GuardianFault.identity }
        var buffer = [proc_fdinfo](repeating:proc_fdinfo(),count:65); errno = 0
        let count = buffer.withUnsafeMutableBytes{proc_pidinfo(birth.pid,Int32(PROC_PIDLISTFDS),0,$0.baseAddress,Int32($0.count))}
        guard errno == 0, count > 0, Int(count)%stride == 0, Int(count)/stride <= 64 else { throw GuardianFault.identity }
        var fds: [CurrentFD] = []; var sockets: [CurrentSocket] = []
        for value in buffer.prefix(Int(count)/stride) {
            guard let fd = Int32(exactly:value.proc_fd), fd >= 0, !fds.contains(where:{$0.fd == fd}),
                  [UInt32(PROX_FDTYPE_SOCKET),UInt32(PROX_FDTYPE_PIPE),UInt32(PROX_FDTYPE_VNODE)].contains(value.proc_fdtype) else { throw GuardianFault.identity }
            fds.append(CurrentFD(fd:fd,type:UInt32(value.proc_fdtype)))
            if value.proc_fdtype == PROX_FDTYPE_SOCKET {
                var info = socket_fdinfo(); let size = MemoryLayout<socket_fdinfo>.size
                guard size <= Int32.max else { throw GuardianFault.identity }; errno = 0
                let rc = proc_pidfdinfo(birth.pid,fd,Int32(PROC_PIDFDSOCKETINFO),&info,Int32(size)); let socket = info.psi
                guard rc == Int32(size), errno == 0, socket.soi_family == AF_INET, socket.soi_type == SOCK_STREAM,
                      socket.soi_protocol == IPPROTO_TCP, socket.soi_kind == SOCKINFO_TCP else { throw GuardianFault.identity }
                let tcp = socket.soi_proto.pri_tcp; let inet = tcp.tcpsi_ini
                guard inet.insi_vflag == INI_IPV4, [TSI_S_LISTEN,TSI_S_ESTABLISHED].contains(tcp.tcpsi_state) else { throw GuardianFault.identity }
                sockets.append(CurrentSocket(fd:fd,generation:inet.insi_gencnt,family:socket.soi_family,type:socket.soi_type,
                    protocol:socket.soi_protocol,kind:socket.soi_kind,state:tcp.tcpsi_state,vflag:UInt32(inet.insi_vflag),
                    localRaw:try currentEndpoint(inet.insi_laddr.ina_46.i46a_addr4.s_addr,inet.insi_lport),
                    remoteRaw:try currentEndpoint(inet.insi_faddr.ina_46.i46a_addr4.s_addr,inet.insi_fport),class:"other"))
            }
        }
        guard try api.birth(birth.pid).sameIdentity(birth) else { throw GuardianFault.identity }; try deadline(end)
        return CurrentSample(at_ms:UInt64(now()*1000),birth:birth,fds:fds.sorted{$0.fd < $1.fd},sockets:sockets.sorted{$0.fd < $1.fd})
    }
}
func currentCalibrate(_ fd: Int32, state: Int32, until end: Double, api: EffectSnapshotAPI = EffectSnapshotAPI()) throws {
    let birth = try DarwinKernel().birth(getpid()); let sample = try api.snapshot(birth,end)
    guard let socket = sample.sockets.first(where:{$0.fd == fd}), socket.state == state,
          socket.localRaw == (try currentOwnEndpoint(fd,peer:false)),
          state == TSI_S_LISTEN || socket.remoteRaw == (try currentOwnEndpoint(fd,peer:true)) else { throw GuardianFault.identity }
}
struct CurrentMappedFD { let source: Int32; let destination: Int32; let type: UInt32; let sourceClosed: NormalClose; var originFD: Int32 = -1 }
func currentValidate(_ sample: CurrentSample, birth: Birth, mappings: [CurrentMappedFD], closed: [NormalClose]) throws {
    guard sample.birth.sameIdentity(birth), sample.at_ms < 1 << 53, !sample.fds.isEmpty, sample.fds.count <= 64, sample.sockets.count <= 64,
          sample.fds.map({$0.fd}) == sample.fds.map({$0.fd}).sorted(), Set(sample.fds.map{$0.fd}).count == sample.fds.count,
          sample.sockets.map({$0.fd}) == sample.sockets.map({$0.fd}).sorted(), Set(sample.sockets.map{$0.fd}).count == sample.sockets.count,
          Set(mappings.map{$0.destination}).count == mappings.count else { throw GuardianFault.identity }
    for mapping in mappings {
        guard mapping.source >= 0, mapping.sourceClosed.fd == mapping.source, mapping.sourceClosed.proved,
              mapping.type == PROX_FDTYPE_PIPE || mapping.type == PROX_FDTYPE_VNODE && mapping.destination == 0 else { throw GuardianFault.identity }
        if let fd = sample.fds.first(where:{$0.fd == mapping.destination}) { guard fd.type == mapping.type else { throw GuardianFault.identity } }
        else { guard closed.contains(where:{$0.fd == mapping.destination && $0.proved}) else { throw GuardianFault.identity } }
    }
    for fd in sample.fds {
        if fd.type == PROX_FDTYPE_SOCKET { guard sample.sockets.contains(where:{$0.fd == fd.fd}) else { throw GuardianFault.identity } }
        else { guard mappings.contains(where:{$0.destination == fd.fd && $0.type == fd.type}) else { throw GuardianFault.identity } }
    }
    for socket in sample.sockets {
        guard sample.fds.contains(where:{$0.fd == socket.fd && $0.type == PROX_FDTYPE_SOCKET}), socket.family == AF_INET, socket.type == SOCK_STREAM,
              socket.protocol == IPPROTO_TCP, socket.kind == SOCKINFO_TCP, socket.vflag == INI_IPV4,
              socket.class == "owned-listener" ? socket.state == TSI_S_LISTEN : ["socks-inbound","echo-outbound","echo-inbound"].contains(socket.class) && socket.state == TSI_S_ESTABLISHED,
              socket.localRaw.utf8.count == 12, socket.remoteRaw.utf8.count == 12,
              (socket.localRaw+socket.remoteRaw).utf8.allSatisfy({(48...57).contains($0) || (97...102).contains($0)}) else { throw GuardianFault.identity }
    }
}
func currentPair(_ first: CurrentSample, _ second: CurrentSample, until end: Double) throws {
    guard second.at_ms >= first.at_ms+10, Double(second.at_ms)/1000 < end, first.birth == second.birth,
          first.fds == second.fds, first.sockets == second.sockets else { throw GuardianFault.identity }
}
struct EffectProfile: Codable { let hash: String; let reads: [String]; let writes: [String]; let execs: [String] }
struct EffectFiles: Codable { var before: [String:String]; var after: [String:String] }
struct EffectDenial: Codable {
    let name: String; let target: String; let rc: Int32; let errno: Int32; let sentinelBytes: Int
    let beforeHash: String?; let afterHash: String?
}
struct EffectRecord: Codable {
    let scope = "CURRENT-plus-owned-denial-controls"
    var profiles: [String:EffectProfile] = [:]; var current: [String:[CurrentSample]] = [:]
    var files = EffectFiles(before:[:],after:[:]); var fdCloses: [NormalClose] = []; var denials: [EffectDenial] = []; var fdManifest: [String:FDRoleManifest] = [:]
}
struct ControlMeasure: Codable {
    var rc: Int32? = nil; var errno: Int32? = nil; var count: Int? = nil; var sha256: String? = nil
    var birth: Birth? = nil; var identity: FileIdentity? = nil; var argvHash: String? = nil; var envHash: String? = nil
    var stage: String? = nil; var bytes: String? = nil; var at_ms: UInt64? = nil
    enum CodingKeys: String, CodingKey { case rc,errno,count,sha256,birth,identity,argvHash,envHash,stage,bytes,at_ms }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(rc,forKey:.rc); try c.encode(errno,forKey:.errno); try c.encode(count,forKey:.count); try c.encode(sha256,forKey:.sha256)
        try c.encode(birth,forKey:.birth); try c.encode(identity,forKey:.identity); try c.encode(argvHash,forKey:.argvHash); try c.encode(envHash,forKey:.envHash)
        try c.encode(stage,forKey:.stage); try c.encode(bytes,forKey:.bytes); try c.encode(at_ms,forKey:.at_ms)
    }
}
struct ControlEvidence: Codable {
    let action: String; let kind: String; let stage: String; let inputHash: String
    let expected: ControlMeasure; let observed: ControlMeasure; let subject: Birth?; let child: NormalEngine?
    enum CodingKeys: String, CodingKey { case action,kind,stage,inputHash,expected,observed,subject,child }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(action,forKey:.action); try c.encode(kind,forKey:.kind); try c.encode(stage,forKey:.stage); try c.encode(inputHash,forKey:.inputHash)
        try c.encode(expected,forKey:.expected); try c.encode(observed,forKey:.observed); try c.encode(subject,forKey:.subject); try c.encode(child,forKey:.child)
    }
}
struct CaseRecord: Codable {
    var schema = 1; var row: String; var name: String; var run: String; var generation: Int
    var result = "failed"; var error = GuardianFault.denial.rawValue; var state = "idle"
    var births: [Birth] = []; var fds: [Int32] = []; var bytes = [0,0]; var exit: Int32? = nil
    var reapOwner = "unproved"; var drained = false; var fdClosed = false; var portsReusable = false
    var negativeTarget: String? = nil; var syscallResult: Int32? = nil; var syscallErrno: Int32? = nil
    var profileHashes: [String:String] = [:]; var reads: [String] = []; var writes: [String] = []
    var execs: [String] = []; var listeners: [String] = []; var connections: [String] = []
    var filesBefore: [String:String] = [:]; var filesAfter: [String:String] = [:]
    var outputLowerBound = false; var engineSpawns = 0; var signals: [Int32] = []; var gui = "not-run"
    var effects: EffectRecord? = nil; var controlEvidence: ControlEvidence? = nil
    enum CodingKeys: String, CodingKey { case schema,row,name,run,generation,result,error,state,births,fds,bytes,exit,reapOwner,drained,fdClosed,portsReusable,negativeTarget,syscallResult,syscallErrno,profileHashes,reads,writes,execs,listeners,connections,filesBefore,filesAfter,outputLowerBound,engineSpawns,signals,gui,effects,controlEvidence }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(schema,forKey:.schema); try c.encode(row,forKey:.row); try c.encode(name,forKey:.name); try c.encode(run,forKey:.run)
        try c.encode(generation,forKey:.generation); try c.encode(result,forKey:.result); try c.encode(error,forKey:.error); try c.encode(state,forKey:.state)
        try c.encode(births,forKey:.births); try c.encode(fds,forKey:.fds); try c.encode(bytes,forKey:.bytes); try c.encodeIfPresent(exit,forKey:.exit)
        try c.encode(reapOwner,forKey:.reapOwner); try c.encode(drained,forKey:.drained); try c.encode(fdClosed,forKey:.fdClosed); try c.encode(portsReusable,forKey:.portsReusable)
        try c.encodeIfPresent(negativeTarget,forKey:.negativeTarget); try c.encodeIfPresent(syscallResult,forKey:.syscallResult); try c.encodeIfPresent(syscallErrno,forKey:.syscallErrno); try c.encode(profileHashes,forKey:.profileHashes)
        try c.encode(reads,forKey:.reads); try c.encode(writes,forKey:.writes); try c.encode(execs,forKey:.execs); try c.encode(listeners,forKey:.listeners)
        try c.encode(connections,forKey:.connections); try c.encode(filesBefore,forKey:.filesBefore); try c.encode(filesAfter,forKey:.filesAfter); try c.encode(outputLowerBound,forKey:.outputLowerBound)
        try c.encode(engineSpawns,forKey:.engineSpawns); try c.encode(signals,forKey:.signals); try c.encode(gui,forKey:.gui)
        if schema == 2 { guard effects != nil else { throw GuardianFault.identity }; try c.encode(effects,forKey:.effects); try c.encode(controlEvidence,forKey:.controlEvidence) }
    }
}

func encode<T: Encodable>(_ value: T, maximum: Int = 65536) throws -> Data {
    let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys]
    var data = try encoder.encode(value); data.append(10); guard data.count <= maximum else { throw GuardianFault.overflow }; return data
}
func publish<T: Encodable>(_ value: T, fd: Int32, until end: Double, maximum: Int = 512) throws { try send(encode(value,maximum:maximum),fd:fd,until:end) }
struct FDRoleManifest: Codable {
    let birth: Birth; let launch: [[Int64]]; let nullClose: [Int64]; var closed: [NormalClose]; let registeredRaw: String?
    enum CodingKeys: String, CodingKey { case birth,launch,nullClose,closed,registeredRaw }
    func encode(to encoder: Encoder) throws { var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(birth,forKey:.birth); try c.encode(launch,forKey:.launch); try c.encode(nullClose,forKey:.nullClose); try c.encode(closed,forKey:.closed); try c.encode(registeredRaw,forKey:.registeredRaw)
    }
    func validate(destinations: [Int32]) throws {
        try normalBirth(birth)
        guard launch.count == destinations.count, launch.count <= 12, launch.allSatisfy({$0.count == 6 && $0.prefix(3).allSatisfy({(0...4096).contains($0)})}),
              launch.map({Int32($0[2])}) == destinations, Set(launch.map{$0[1]}).count == launch.count,
              nullClose.count == 3, nullClose[0] == launch.first?[0], nullClose[1] == 0, nullClose[2] == 0,
              closed.count <= 64, Set(closed.map{$0.fd}).count == closed.count, closed.allSatisfy({$0.proved && destinations.contains($0.fd)}) else { throw GuardianFault.identity }
        for tuple in launch {
            guard tuple.prefix(3).allSatisfy({(0...4096).contains($0)}), tuple[1] != tuple[0], !destinations.contains(Int32(tuple[1])),
                  tuple[3] == Int64(tuple[2] == 0 ? PROX_FDTYPE_VNODE : PROX_FDTYPE_PIPE), tuple[4] == 0, tuple[5] == 0 else { throw GuardianFault.identity }
        }
        guard try encode(self).count <= 4096 else { throw GuardianFault.overflow }
    }
    var mappings: [CurrentMappedFD] { launch.map{CurrentMappedFD(source:Int32($0[1]),destination:Int32($0[2]),type:UInt32($0[3]),sourceClosed:NormalClose(fd:Int32($0[1]),rc:Int32($0[4]),errno:Int32($0[5])),originFD:Int32($0[0]))} }
}
func fdRoleManifest(_ child: HeldChild, closed: [NormalClose] = [], raw: Data? = nil) throws -> FDRoleManifest {
    guard child.held, child.owner.registered == child.birth, child.owner.resources.proved, let null = child.owner.currentNullClose, null.proved else { throw GuardianFault.reapUnproved }
    let launch = child.owner.currentMappings.sorted{$0.destination < $1.destination}.map{[Int64($0.originFD),Int64($0.source),Int64($0.destination),Int64($0.type),Int64($0.sourceClosed.rc),Int64($0.sourceClosed.errno)]}
    return FDRoleManifest(birth:child.birth,launch:launch,nullClose:[Int64(null.fd),Int64(null.rc),Int64(null.errno)],closed:closed,registeredRaw:raw.map{currentHexData($0)})
}
func currentHexData(_ data: Data) -> String { data.map{String(format:"%02x",$0)}.joined() }
func fdStatusAdmission(_ value: Status, raw: Data, guardian: Birth, run: String, generation: Int) throws -> FDRoleManifest {
    guard value.v == 2, value.state == "starting", value.error == "none", value.run == run, value.generation == generation,
          let birth = value.birth, birth.parent == guardian.pid, birth.group == guardian.group, birth.session == guardian.session, birth.uid == guardian.uid,
          let launch = value.launch, let nullClose = value.nullClose, let closed = value.closed, closed.count == 2,
          closed.allSatisfy({$0.count == 3}), closed.map({$0[0]}) == [7,8], closed.allSatisfy({$0[1] == 0 && $0[2] == 0}),
          value.bytes == [0,0], value.exit == nil, raw.count <= 512, raw == (try normalData(value,maximum:512)) else { throw GuardianFault.reapUnproved }
    let manifest = FDRoleManifest(birth:birth,launch:launch,nullClose:nullClose,closed:[],registeredRaw:currentHexData(raw)); try manifest.validate(destinations:[0,1,2])
    guard launch[1][0] == 7, launch[2][0] == 8 else { throw GuardianFault.identity }; return manifest
}
func statusAdmission(_ value: Status, run: String, generation: Int, schema: Int) throws {
    guard value.v == schema, value.run == run, value.generation == generation, ["idle","starting","ready","stopping","failed"].contains(value.state),
          value.error == "none" || GuardianFault(rawValue:value.error) != nil else { throw GuardianFault.identity }
}
struct Status: Codable {
    let v: Int; let run: String; let generation: Int; let state: String; let error: String
    let birth: Birth?; let reapOwner: String; let bytes: [Int]; let drained: Bool; let exit: Int32?
    var launch: [[Int64]]? = nil; var nullClose: [Int64]? = nil; var closed: [[Int64]]? = nil
    enum CodingKeys: String, CodingKey { case v,run,generation,state,error,birth,reapOwner,bytes,drained,exit,launch,nullClose,closed }
    func encode(to encoder: Encoder) throws { var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(v,forKey:.v); try c.encode(run,forKey:.run); try c.encode(generation,forKey:.generation); try c.encode(state,forKey:.state); try c.encode(error,forKey:.error)
        if v == 2 { try c.encode(birth,forKey:.birth); try c.encode(exit,forKey:.exit); try c.encode(launch,forKey:.launch); try c.encode(nullClose,forKey:.nullClose); try c.encode(closed,forKey:.closed) }
        else { try c.encodeIfPresent(birth,forKey:.birth); try c.encodeIfPresent(exit,forKey:.exit) }
        try c.encode(reapOwner,forKey:.reapOwner); try c.encode(bytes,forKey:.bytes); try c.encode(drained,forKey:.drained)
    }
}


func address(_ host: String, _ port: Int) throws -> sockaddr_in {
    guard (1024...65535).contains(port) else { throw GuardianFault.invalidFixture }
    var value = sockaddr_in(); value.sin_len = UInt8(MemoryLayout<sockaddr_in>.size); value.sin_family = sa_family_t(AF_INET)
    value.sin_port = in_port_t(port).bigEndian
    guard host.withCString({inet_pton(AF_INET,$0,&value.sin_addr)}) == 1 else { throw GuardianFault.invalidFixture }; return value
}
func socket4(host: String, port: Int, listening: Bool = false) throws -> Int32 {
    let fd = socket(AF_INET,SOCK_STREAM,0); guard fd >= 0 else { throw GuardianFault.readiness }
    guard fcntl(fd,F_SETFD,FD_CLOEXEC) == 0, fcntl(fd,F_SETFL,O_NONBLOCK) == 0 else { close(fd); throw GuardianFault.cleanup }
    var addr = try address(host,port)
    let rc = withUnsafePointer(to:&addr) { ptr in ptr.withMemoryRebound(to:sockaddr.self,capacity:1) { listening ? bind(fd,$0,socklen_t(MemoryLayout<sockaddr_in>.size)) : connect(fd,$0,socklen_t(MemoryLayout<sockaddr_in>.size)) } }
    if listening {
        guard rc == 0, listen(fd,4) == 0 else { close(fd); throw GuardianFault.readiness }
    } else if rc != 0 && errno != EINPROGRESS { close(fd); throw GuardianFault.readiness }
    return fd
}
func receive(_ fd: Int32, count: Int, until end: Double) throws -> Data {
    var data = Data()
    while data.count < count {
        try deadline(end); var buffer = [UInt8](repeating:0,count:min(4096,count-data.count)); let n = Darwin.read(fd,&buffer,buffer.count)
        if n > 0 { data.append(contentsOf:buffer.prefix(n)) }
        else if n == 0 { throw GuardianFault.readiness }
        else if errno == EAGAIN || errno == EINTR { try pause(end) } else { throw GuardianFault.readiness }
    }
    return data
}
func socksReady(_ fixture: FixtureSpec, until end: Double) throws -> Int32 {
    let fd = try socket4(host:"127.0.0.1",port:fixture.socksPort); var retained = false; defer { if !retained { close(fd) } }
    let io = min(end,now()+1)
    try send(Data([5,1,0]),fd:fd,until:io)
    guard try receive(fd,count:2,until:io) == Data([5,0]) else { throw GuardianFault.readiness }
    try send(Data([5,1,0,1,127,0,0,1,UInt8(fixture.echoPort >> 8),UInt8(fixture.echoPort & 255)]),fd:fd,until:io)
    let reply = try receive(fd,count:10,until:io)
    guard reply[0] == 5, reply[1] == 0, reply[2] == 0, reply[3] == 1 else { throw GuardianFault.readiness }
    let request = "GET /\(fixture.nonce) HTTP/1.0\r\nHost: owned\r\n\r\n"
    let response = "HTTP/1.0 200 OK\r\nContent-Length: 32\r\n\r\n\(fixture.nonce)"
    try send(Data(request.utf8),fd:fd,until:io)
    guard try receive(fd,count:response.utf8.count,until:io) == Data(response.utf8) else { throw GuardianFault.readiness }
    try currentCalibrate(fd,state:Int32(TSI_S_ESTABLISHED),until:io); retained = true; return fd
}
func echoRole(_ fixture: FixtureSpec, until end: Double) throws {
    let listener = try socket4(host:"127.0.0.1",port:fixture.echoPort,listening:true); defer { close(listener) }
    _ = fcntl(3,F_SETFL,O_NONBLOCK)
    while now() < end {
        var lease: UInt8 = 0; let leaseResult = Darwin.read(3,&lease,1)
        if leaseResult == 0 { return }; if leaseResult > 0 || leaseResult < 0 && errno != EAGAIN && errno != EINTR { throw GuardianFault.cleanup }
        let client = accept(listener,nil,nil)
        if client < 0 { if errno == EAGAIN || errno == EINTR { try pause(end); continue }; throw GuardianFault.cleanup }
        _ = fcntl(client,F_SETFL,O_NONBLOCK); defer { close(client) }
        let io = min(end,now()+1)
        let expected = Data("GET /\(fixture.nonce) HTTP/1.0\r\nHost: owned\r\n\r\n".utf8)
        guard try receive(client,count:expected.count,until:io) == expected else { throw GuardianFault.readiness }
        try currentCalibrate(listener,state:Int32(TSI_S_LISTEN),until:io); try currentCalibrate(client,state:Int32(TSI_S_ESTABLISHED),until:io)
        try send(Data("HTTP/1.0 200 OK\r\nContent-Length: 32\r\n\r\n\(fixture.nonce)".utf8),fd:client,until:io)
        while now() < end {
            var byte: UInt8 = 0; let received = Darwin.read(client,&byte,1)
            guard received <= 0 else { throw GuardianFault.readiness }; if received == 0 { break }
            guard errno == EAGAIN || errno == EINTR else { throw GuardianFault.cleanup }
            let lease = Darwin.read(3,&byte,1); if lease == 0 { return }; guard lease < 0 && (errno == EAGAIN || errno == EINTR) else { throw GuardianFault.cleanup }; try pause(end)
        }
    }
}
func reusable(_ ports: [Int]) -> Bool {
    var fds: [Int32] = []; defer { fds.forEach{close($0)} }
    do { for port in ports { fds.append(try socket4(host:"127.0.0.1",port:port,listening:true)) }; return true } catch { return false }
}
func controlRecipe(_ run: String, _ generation: Int, _ action: String) -> Data {
    if action == "invalid-control" { return Data("{\"v\":1,\"v\":1,\"run\":\"\(run)\",\"generation\":\(generation),\"op\":\"start\"}\n".utf8) }
    return Control(run:run,generation:generation+1,op:.start).data
}
func hostRole(run: String, generation: Int, until end: Double, action: String? = nil) throws {
    _ = fcntl(4,F_SETFL,O_NONBLOCK); var reader = FrameReader()
    while !reader.ended {
        if let frame = try reader.read(4,until:end) {
            let control = try Control.parse(frame,run:run,generation:generation)
            if let action, ["invalid-control","stale-generation"].contains(action) {
                guard control.op == .start else { throw GuardianFault.invalidFixture }; try send(controlRecipe(run,generation,action),fd:3,until:end); break
            }; try send(frame,fd:3,until:end)
        }
        else if !reader.ended { try pause(end) }
    }
    close(3); close(4)
}
// Separate normal protocol; C26 and generic 512-byte readers remain unchanged.
indirect enum NormalJSON {
    case text(String), integer(String), list([NormalJSON]), object([String:NormalJSON]), boolean(Bool), null
    var canonical: String {
        switch self {
        case .text(let s): return "\""+s+"\""; case .integer(let n): return n
        case .list(let a): return "["+a.map{$0.canonical}.joined(separator:",")+"]"
        case .object(let o): return "{"+o.keys.sorted().map{"\""+$0+"\":"+o[$0]!.canonical}.joined(separator:",")+"}"
        case .boolean(let b): return b ? "true" : "false"; case .null: return "null"
        }
    }
}
struct NormalRecognizer {
    let bytes: [UInt8]; var at = 0; var nodes = 0
    mutating func take(_ byte: UInt8) throws { guard at < bytes.count, bytes[at] == byte else { throw GuardianFault.reapUnproved }; at += 1 }
    mutating func value(_ depth: Int = 0) throws -> NormalJSON {
        nodes += 1; guard depth <= 12, nodes <= 2048, at < bytes.count else { throw GuardianFault.reapUnproved }
        switch bytes[at] {
        case 34:
            at += 1; let start = at
            while at < bytes.count && bytes[at] != 34 { guard (32...126).contains(bytes[at]), bytes[at] != 92, at-start < 256 else { throw GuardianFault.reapUnproved }; at += 1 }
            let s = String(decoding:bytes[start..<at],as:UTF8.self); try take(34); return .text(s)
        case 91:
            at += 1; var a: [NormalJSON] = []
            if at < bytes.count && bytes[at] == 93 { at += 1; return .list(a) }
            while true { guard a.count < 64 else { throw GuardianFault.reapUnproved }; a.append(try value(depth+1))
                if at < bytes.count && bytes[at] == 93 { at += 1; return .list(a) }; try take(44) }
        case 123:
            at += 1; var o: [String:NormalJSON] = [:]
            while true { guard o.count < 24, case .text(let key) = try value(depth+1), o[key] == nil else { throw GuardianFault.reapUnproved }
                try take(58); o[key] = try value(depth+1)
                if at < bytes.count && bytes[at] == 125 { at += 1; return .object(o) }; try take(44) }
        case 45,48...57:
            let start = at; if bytes[at] == 45 { at += 1 }; let digits = at
            while at < bytes.count && (48...57).contains(bytes[at]) { at += 1; guard at-digits <= 20 else { throw GuardianFault.reapUnproved } }
            guard at > digits, at-digits == 1 || bytes[digits] != 48 else { throw GuardianFault.reapUnproved }
            let n = String(decoding:bytes[start..<at],as:UTF8.self); guard n != "-0" else { throw GuardianFault.reapUnproved }; return .integer(n)
        default:
            for (literal,result) in [("true",NormalJSON.boolean(true)),("false",.boolean(false)),("null",.null)] {
                let b = Array(literal.utf8); if bytes.count-at >= b.count, Array(bytes[at..<at+b.count]) == b { at += b.count; return result }
            }; throw GuardianFault.reapUnproved
        }
    }
    static func recognize(_ data: Data, maximum: Int) throws {
        guard !data.isEmpty, data.count <= maximum, data.last == 10, data.filter({$0 == 10}).count == 1 else { throw GuardianFault.reapUnproved }
        var r = NormalRecognizer(bytes:Array(data.dropLast())); let value = try r.value()
        guard r.at == r.bytes.count, Data((value.canonical+"\n").utf8) == data else { throw GuardianFault.reapUnproved }
    }
}
func normalData<T: Encodable>(_ value: T, maximum: Int) throws -> Data {
    let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys,.withoutEscapingSlashes]
    var data = try encoder.encode(value); data.append(10); try NormalRecognizer.recognize(data,maximum:maximum); return data
}
func normalDecode<T: Codable>(_ type: T.Type, _ data: Data, maximum: Int) throws -> T {
    try NormalRecognizer.recognize(data,maximum:maximum); let value = try JSONDecoder().decode(type,from:data)
    guard try normalData(value,maximum:maximum) == data else { throw GuardianFault.reapUnproved }; return value
}
struct NormalClose: Codable, Equatable {
    let fd: Int32; let rc: Int32; let errno: Int32
    var proved: Bool { fd >= 0 && rc == 0 && errno == 0 }
}
struct NormalWait: Codable, Equatable { let kind: String; let pid: pid_t; let status: Int32 }
struct NormalResource: Codable, Equatable { let kind: String; let rc: Int32 }
struct NormalDrain: Codable, Equatable {
    let fds: [Int32]; let eof: [Int32]; let bytes: [Int]; let closes: [NormalClose]
    func validate() throws {
        guard fds.count == 2, Set(fds).count == 2, fds.allSatisfy({$0 >= 0}), Set(eof) == Set(fds), eof.count == 2,
              bytes.count == 2, bytes.allSatisfy({(0...65536).contains($0)}), closes.count == 2,
              Set(closes.map{$0.fd}) == Set(fds), closes.allSatisfy({$0.proved}) else { throw GuardianFault.reapUnproved }
    }
}
func normalBirth(_ b: Birth) throws {
    guard [b.pid,b.parent,b.group,b.session].allSatisfy({$0 > 1}), b.seconds > 0, b.micros < 1_000_000 else { throw GuardianFault.reapUnproved }
}
func normalResources(_ values: [NormalResource]) throws {
    guard !values.isEmpty, values.count <= 64, values.allSatisfy({v in !v.kind.isEmpty && v.kind.utf8.count <= 64 && v.kind.utf8.allSatisfy{(33...126).contains($0) && ![34,92].contains($0)} && v.rc == 0}) else { throw GuardianFault.reapUnproved }
}
struct NormalEngine: Codable, Equatable {
    let birth: Birth; let wait: NormalWait; let drain: NormalDrain; let writers: [NormalClose]; let resources: [NormalResource]
    func validate(guardian: Birth) throws {
        try normalBirth(birth); try drain.validate(); try normalResources(resources)
        guard birth.parent == guardian.pid, birth.group == guardian.group, birth.session == guardian.session, birth.uid == guardian.uid,
              wait.kind == "direct_wait", wait.pid == birth.pid, writers.count == 2, Set(writers.map{$0.fd}) == Set([7,8]), writers.allSatisfy({$0.proved}) else { throw GuardianFault.reapUnproved }
    }
}
struct NormalTerminal: Codable {
    let v: Int; let kind: String; let run: String; let generation: Int; let guardian: Birth
    let engine: NormalEngine?; let error: String; let inherited: [NormalClose]; let output: NormalDrain
    var controlInputHash: String? = nil
    enum CodingKeys: String, CodingKey { case v,kind,run,generation,guardian,engine,error,inherited,output,controlInputHash }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy:CodingKeys.self); try c.encode(v,forKey:.v); try c.encode(kind,forKey:.kind); try c.encode(run,forKey:.run)
        try c.encode(generation,forKey:.generation); try c.encode(guardian,forKey:.guardian); try c.encode(error,forKey:.error)
        try c.encode(inherited,forKey:.inherited); try c.encode(output,forKey:.output)
        if let engine { try c.encode(engine,forKey:.engine) } else { try c.encodeNil(forKey:.engine) }
        if v == 2 { try c.encode(controlInputHash,forKey:.controlInputHash) }
    }
    func validate(run: String, generation: Int, guardian: Birth, registeredEngine: Birth?) throws {
        try normalBirth(self.guardian); try output.validate()
        guard [1,2].contains(v), v == 2 || controlInputHash == nil, controlInputHash == nil || controlInputHash!.utf8.count == 64 && controlInputHash!.utf8.allSatisfy({(48...57).contains($0) || (97...102).contains($0)}), kind == "normal-terminal", self.run == run, validToken(run), self.generation == generation, (1...3).contains(generation),
              self.guardian.sameIdentity(guardian), self.guardian.parent == guardian.parent, error == "none" || GuardianFault(rawValue:error) != nil,
              inherited.count == 5, Set(inherited.map{$0.fd}) == Set([3,4,6,7,8]), inherited.allSatisfy({$0.proved}) else { throw GuardianFault.reapUnproved }
        if let engine { guard engine.birth == registeredEngine else { throw GuardianFault.reapUnproved }; try engine.validate(guardian:guardian)
            guard engine.drain == output, engine.writers == inherited.filter({[7,8].contains($0.fd)}) else { throw GuardianFault.reapUnproved }
        } else { guard registeredEngine == nil else { throw GuardianFault.reapUnproved } }
    }
}
struct NormalStatusReader {
    var pending = Data(); var frames = 0; var aggregate = 0; var ended = false
    private(set) var terminal: NormalTerminal?; private var statuses: [Data] = []
    mutating func feed(_ data: Data, eof: Bool = false) throws {
        guard !ended else { throw GuardianFault.reapUnproved }; aggregate += data.count
        guard aggregate <= 16384, pending.count+data.count <= 16384 else { throw GuardianFault.overflow }; pending.append(data)
        while let i = pending.firstIndex(of:10) {
            let frame = Data(pending[...i]); pending.removeSubrange(...i); frames += 1
            guard frames <= 16, terminal == nil else { throw GuardianFault.reapUnproved }
            try NormalRecognizer.recognize(frame,maximum:8192)
            if let value = try? normalDecode(NormalTerminal.self,frame,maximum:8192), value.kind == "normal-terminal" { terminal = value }
            else { let status = try normalDecode(Status.self,frame,maximum:512)
                guard [1,2].contains(status.v), validToken(status.run), (1...3).contains(status.generation), ["idle","starting","ready","stopping","failed"].contains(status.state),
                      status.error == "none" || GuardianFault(rawValue:status.error) != nil, status.bytes.count == 2, status.bytes.allSatisfy({(0...65536).contains($0)}) else { throw GuardianFault.reapUnproved }
                statuses.append(frame)
            }
        }
        guard pending.count <= 8192 else { throw GuardianFault.overflow }
        if eof { guard pending.isEmpty, terminal != nil else { throw GuardianFault.reapUnproved }; ended = true }
    }
    mutating func read(_ fd: Int32, until end: Double, check: (Double) throws -> Void = deadline,
                       readCall: (Int32,Int) throws -> (Int,Int32,Data) = normalReadCall) throws -> Data? {
        try check(end); if !statuses.isEmpty { return statuses.removeFirst() }; if ended { return nil }
        let (n,error,data) = try readCall(fd,4096)
        if n < 0 { guard n == -1, data.isEmpty else { throw GuardianFault.reapUnproved }; if error == EAGAIN || error == EINTR { return nil }; throw GuardianFault.cleanup }
        guard error == 0, n == data.count, n <= 4096 else { throw GuardianFault.reapUnproved }; try feed(data,eof:n == 0)
        return statuses.isEmpty ? nil : statuses.removeFirst()
    }
}
func normalReadCall(_ fd: Int32, _ maximum: Int) -> (Int,Int32,Data) {
    var buffer = [UInt8](repeating:0,count:maximum); errno = 0; let n = Darwin.read(fd,&buffer,maximum); let error = errno
    return (n,error,n > 0 ? Data(buffer.prefix(n)) : Data())
}
func normalC15(_ input: NativeFixtureInput) -> Bool { input.context.schedule != nil && [34,35].contains(input.context.index) && !guardianCases[input.context.index].engine && ["invalid-control","stale-generation"].contains(guardianCases[input.context.index].action) }
func normalEarlyG(_ input: NativeFixtureInput) -> Bool { input.context.schedule != nil && input.context.index == 60 && guardianCases[60].name == "early-guardian-exit-held" && guardianCases[60].action == "early-guardian" && !guardianCases[60].engine }
struct NormalDirect: Codable, Equatable {
    let role: String; let birth: Birth; let wait: NormalWait; let drain: NormalDrain; let resources: [NormalResource]
    func validate(supervisor: Birth, input: NativeFixtureInput? = nil) throws {
        try normalBirth(birth); try drain.validate(); try normalResources(resources)
        guard ["G","H","echo","helper"].contains(role), birth.parent == supervisor.pid, birth.uid == supervisor.uid, birth.session == supervisor.session,
              wait.kind == "direct_wait", wait.pid == birth.pid, birth.group == (role == "G" || role == "helper" && input.map(normalEarlyG) == true ? birth.pid : supervisor.group) else { throw GuardianFault.reapUnproved }
    }
}
struct NormalSample: Codable, Equatable {
    let at_ms: UInt64; let pid: pid_t; let proc_result: Int32; let proc_errno: Int32; let pgid_result: pid_t; let pgid_errno: Int32
}
struct NormalOrphan: Codable, Equatable {
    let kind: String; let birth: Birth; let heldLeader: Birth; let samples: [NormalSample]
    func validate(guardian: Birth) throws {
        try normalBirth(birth)
        guard kind == "os_orphan", heldLeader == guardian, birth.parent == guardian.pid, birth.uid == guardian.uid, birth.group == guardian.group,
              birth.session == guardian.session, samples.count == 2, samples.allSatisfy({$0.pid == birth.pid && $0.proc_result == 0 && $0.proc_errno == ESRCH && $0.pgid_result == -1 && $0.pgid_errno == ESRCH && $0.at_ms < 1 << 53}), samples[1].at_ms >= samples[0].at_ms+10 else { throw GuardianFault.reapUnproved }
    }
}
struct NormalReference: Codable { let kind: String; let pid: pid_t; let terminalHash: String }
enum NormalEngineOutcome: Codable {
    case direct(NormalReference), orphan(NormalOrphan)
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy:Kind.self)
        if try c.decodeIfPresent(String.self,forKey:.kind) == "os_orphan" { self = .orphan(try NormalOrphan(from:decoder)) }
        else { self = .direct(try NormalReference(from:decoder)) }
    }
    enum Kind: String, CodingKey { case kind }
    func encode(to encoder: Encoder) throws { switch self { case .direct(let e): try e.encode(to:encoder); case .orphan(let e): try e.encode(to:encoder) } }
}
struct NormalOwnerEnvelope: Codable {
    let v: Int; let kind: String; let run: String; let generation: Int; let caseIndex: Int; let caseName: String
    let contextHash: String; let fixtureHash: String; let s: Birth; let outcome: String; let error: String
    let children: [NormalDirect]; let engine: NormalEngineOutcome?; let resources: [NormalClose]; let errors: [String]
    let disposition: String; let runtimeEligible: Bool; let terminal: NormalTerminal?; let registeredEngine: Birth?
    var engineConfigHash: String? = nil; var controlChild: NormalEngine? = nil
    enum CodingKeys: String, CodingKey { case v,kind,run,generation,caseIndex,caseName,contextHash,fixtureHash,s,outcome,error,children,engine,resources,errors,disposition,runtimeEligible,terminal,registeredEngine,engineConfigHash,controlChild }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(v,forKey:.v); try c.encode(kind,forKey:.kind); try c.encode(run,forKey:.run); try c.encode(generation,forKey:.generation)
        try c.encode(caseIndex,forKey:.caseIndex); try c.encode(caseName,forKey:.caseName); try c.encode(contextHash,forKey:.contextHash); try c.encode(fixtureHash,forKey:.fixtureHash)
        try c.encode(s,forKey:.s); try c.encode(outcome,forKey:.outcome); try c.encode(error,forKey:.error); try c.encode(children,forKey:.children)
        if let engine { try c.encode(engine,forKey:.engine) } else { try c.encodeNil(forKey:.engine) }
        if let terminal { try c.encode(terminal,forKey:.terminal) } else { try c.encodeNil(forKey:.terminal) }; if let registeredEngine { try c.encode(registeredEngine,forKey:.registeredEngine) } else { try c.encodeNil(forKey:.registeredEngine) }
        try c.encode(resources,forKey:.resources); try c.encode(errors,forKey:.errors); try c.encode(disposition,forKey:.disposition); try c.encode(runtimeEligible,forKey:.runtimeEligible)
        if v == 2 { try c.encode(engineConfigHash,forKey:.engineConfigHash); try c.encode(controlChild,forKey:.controlChild) }
    }
    func validate(input: NativeFixtureInput, supervisor: Birth, engineMode: Bool) throws {
        try normalBirth(s)
        let c15 = normalC15(input); let roles = engineMode ? ["G","H","echo"] : c15 ? ["G","H"] : ["helper"]
        guard v == (input.context.schedule == nil ? 1 : 2), v == 1 || engineConfigHash == input.observed.engine.map(sha), kind == "normal-owner", run == input.context.token, generation == input.invocation.generation,
              caseIndex == input.context.index, caseName == input.context.name, contextHash == input.contextHash, fixtureHash == input.fixtureHash, s == supervisor,
              outcome == "passed", error == "none", errors.isEmpty, disposition == "normal-owner-candidate", !runtimeEligible,
              children.count == roles.count, Set(children.map{$0.role}) == Set(roles),
              Set(children.map{$0.birth.pid}).count == children.count, !resources.isEmpty, resources.count <= 64,
              Set(resources.map{$0.fd}).count == resources.count, resources.allSatisfy({$0.proved}) else { throw GuardianFault.reapUnproved }
        for child in children { try child.validate(supervisor:s,input:input) }
        guard Set(children.flatMap{$0.drain.fds}).count == children.count*2, children.flatMap({$0.drain.closes}).allSatisfy({resources.contains($0)}) else { throw GuardianFault.reapUnproved }
        if let controlChild { guard v == 2, [18,19,20,61].contains(caseIndex), let parent = children.first(where:{$0.role == "helper"}) else { throw GuardianFault.reapUnproved }; try controlChild.validate(guardian:parent.birth) }
        else { guard ![18,19,20,61].contains(caseIndex) || v == 1 else { throw GuardianFault.reapUnproved } }
        if normalEarlyG(input) { guard controlChild == nil else { throw GuardianFault.reapUnproved } }
        if !engineMode && !c15 { guard terminal == nil, registeredEngine == nil, engine == nil else { throw GuardianFault.reapUnproved }; return }
        if c15 {
            guard registeredEngine == nil, engine == nil, controlChild == nil, let terminal, let g = children.first(where:{$0.role == "G"}), g.wait.status == 0,
                  terminal.v == 2, terminal.error == "invalid_fixture", terminal.engine == nil, terminal.output.bytes == [0,0],
                  terminal.controlInputHash == sha(controlRecipe(input.context.token,input.invocation.generation,guardianCases[caseIndex].action)) else { throw GuardianFault.reapUnproved }
            try terminal.validate(run:run,generation:generation,guardian:g.birth,registeredEngine:nil); return
        }
        guard let g = children.first(where:{$0.role == "G"}) else { throw GuardianFault.reapUnproved }
        if let terminal {
            guard g.wait.status == 0 else { throw GuardianFault.reapUnproved }
            try terminal.validate(run:run,generation:generation,guardian:g.birth,registeredEngine:registeredEngine)
            if let e = terminal.engine {
                guard let registeredEngine, e.birth == registeredEngine, case .direct(let ref)? = engine,
                      ref.kind == "direct_terminal", ref.pid == registeredEngine.pid,
                      ref.terminalHash == sha(try normalData(terminal,maximum:8192)) else { throw GuardianFault.reapUnproved }
            } else { guard guardianCases[caseIndex].action == "cancel-before", registeredEngine == nil, engine == nil else { throw GuardianFault.reapUnproved } }
        } else {
            guard guardianCases[caseIndex].action == "guardian-kill", g.wait.status != 0, let registeredEngine, case .orphan(let orphan)? = engine,
                  orphan.birth == registeredEngine else { throw GuardianFault.reapUnproved }; try orphan.validate(guardian:g.birth)
        }
    }
}
func normalDrain(_ output: Drainer) throws -> NormalDrain {
    let value = NormalDrain(fds:output.normalFDs,eof:zip(output.normalFDs,output.eof).filter{$0.1}.map{$0.0},bytes:output.bytes,closes:output.normalCloses)
    try value.validate(); return value
}
func normalTerminalRelease(_ reader: NormalStatusReader, output: Drainer, owner: DirectOwner) throws -> Bool {
    guard owner.held, owner.registered != nil, reader.ended, reader.terminal != nil,
          output.normalFDs.count == 2, output.drained, !output.overflow else { throw GuardianFault.reapUnproved }; return true
}
func normalDirect(_ role: String, owner: DirectOwner, output: Drainer) throws -> NormalDirect {
    guard !owner.held, let birth = owner.registered, let wait = owner.normalWait, wait.pid == birth.pid,
          !owner.fdUnproved else { throw GuardianFault.reapUnproved }
    let value = NormalDirect(role:role,birth:birth,wait:wait,drain:try normalDrain(output),resources:owner.resources.results.map{NormalResource(kind:$0.kind,rc:$0.result)})
    try normalResources(value.resources); return value
}
@discardableResult func normalGSeal(_ terminal: NormalTerminal, send: (Data) throws -> Void, close: () -> NormalClose) throws -> NormalClose {
    try send(normalData(terminal,maximum:8192)); let result = close()
    guard result.fd == 5, result.proved else { throw GuardianFault.cleanup }; return result
}
final class NormalOwnerCollector {
    let input: NativeFixtureInput; let supervisor: Birth; let engineMode: Bool
    private var retained: [(String,DirectOwner)] = []; private var direct: [String:NormalDirect] = [:]
    private var terminal: NormalTerminal?; private var registeredEngine: Birth?; private var orphan: NormalOrphan?; private var orphanOwner: DirectOwner?
    private(set) var resources: [NormalClose] = []
    func recordResources(_ values: [NormalClose]) { resources.append(contentsOf:values) }
    private(set) var envelope: NormalOwnerEnvelope?; private var errors: [String] = []; private var controlChild: NormalEngine? = nil
    init(input: NativeFixtureInput, supervisor: Birth, engineMode: Bool) throws {
        try normalBirth(supervisor); guard supervisor.uid == input.observed.identities[input.invocation.root]!.identity.uid else { throw GuardianFault.identity }
        self.input = input; self.supervisor = supervisor; self.engineMode = engineMode
    }
    func acceptControlChild(_ value: NormalEngine) throws {
        guard input.context.schedule != nil, [18,19,20,61].contains(input.context.index), controlChild == nil,
              let parent = retained.first(where:{$0.0 == "helper"})?.1.registered else { throw GuardianFault.reapUnproved }
        try value.validate(guardian:parent); controlChild = value
    }
    func block(_ code: String) { if errors.count < 16 { errors.append(String(code.prefix(128))) } }
    func retain(_ role: String, _ owner: DirectOwner) {
        guard retained.count < 3, !retained.contains(where:{$0.0 == role || $0.1 === owner || $0.1.pid == owner.pid}) else { block("partial-owner-registration"); return }
        retained.append((role,owner))
    }
    func registerEngine(_ birth: Birth) throws {
        guard registeredEngine == nil, let g = retained.first(where:{$0.0 == "G"})?.1.registered,
              birth.parent == g.pid, birth.group == g.group, birth.session == g.session, birth.uid == g.uid else { throw GuardianFault.reapUnproved }
        registeredEngine = birth
    }
    func accept(_ value: NormalTerminal) throws {
        guard terminal == nil, let g = retained.first(where:{$0.0 == "G"})?.1.registered else { throw GuardianFault.reapUnproved }
        try value.validate(run:input.context.token,generation:input.invocation.generation,guardian:g,registeredEngine:registeredEngine); terminal = value
    }
    func observeOrphan(_ value: NormalOrphan, owner: DirectOwner) throws {
        guard owner.held, let g = owner.registered, value.birth == registeredEngine else { throw GuardianFault.reapUnproved }
        try value.validate(guardian:g); orphan = value; orphanOwner = owner
    }
    func closeChild(_ role: String, _ output: Drainer) throws {
        guard direct[role] == nil, let owner = retained.first(where:{$0.0 == role})?.1 else { throw GuardianFault.reapUnproved }
        let child = try normalDirect(role,owner:owner,output:output); try child.validate(supervisor:supervisor,input:input); direct[role] = child
    }
    func seal(resources: [NormalClose], work: CaseRecord) throws -> NormalOwnerEnvelope {
        guard envelope == nil else { throw GuardianFault.reapUnproved }
        let expected = Set(engineMode ? ["G","H","echo"] : normalC15(input) ? ["G","H"] : ["helper"])
        var engine: NormalEngineOutcome?
        do {
            guard errors.isEmpty, work.result == "passed", work.error == "none", Set(retained.map{$0.0}) == expected,
                  Set(direct.keys) == expected, retained.allSatisfy({!$0.1.held && $0.1.registered != nil}) else { throw GuardianFault.reapUnproved }
            if engineMode {
                guard let g = direct["G"] else { throw GuardianFault.reapUnproved }
                if let orphan { guard let orphanOwner, orphanOwner === retained.first(where:{$0.0 == "G"})?.1, orphanOwner.barrierProved, !orphanOwner.held, g.birth == orphan.heldLeader, g.wait.status != 0 else { throw GuardianFault.reapUnproved }; engine = .orphan(orphan) }
                else { guard let terminal, g.wait.status == 0 else { throw GuardianFault.reapUnproved }
                    try terminal.validate(run:input.context.token,generation:input.invocation.generation,guardian:g.birth,registeredEngine:registeredEngine)
                    if let e = terminal.engine { engine = .direct(NormalReference(kind:"direct_terminal",pid:e.birth.pid,terminalHash:sha(try normalData(terminal,maximum:8192)))) }
                }
            } else { guard registeredEngine == nil, normalC15(input) || terminal == nil else { throw GuardianFault.reapUnproved } }
            guard !resources.isEmpty, resources.count <= 64, Set(resources.map{$0.fd}).count == resources.count, resources.allSatisfy({$0.proved}) else { throw GuardianFault.reapUnproved }
        } catch { block("normal-owner-incomplete") }
        let value = NormalOwnerEnvelope(v:input.context.schedule == nil ? 1 : 2,kind:"normal-owner",run:input.context.token,generation:input.invocation.generation,
            caseIndex:input.context.index,caseName:input.context.name,contextHash:input.contextHash,fixtureHash:input.fixtureHash,s:supervisor,
            outcome:errors.isEmpty ? "passed" : "blocked",error:errors.isEmpty ? "none" : GuardianFault.reapUnproved.rawValue,
            children:direct.keys.sorted().map{direct[$0]!},engine:engine,resources:resources,errors:errors,disposition:"normal-owner-candidate",runtimeEligible:false,terminal:terminal,registeredEngine:registeredEngine,engineConfigHash:input.context.schedule == nil ? nil : input.observed.engine.map(sha),controlChild:controlChild)
        if errors.isEmpty { try value.validate(input:input,supervisor:supervisor,engineMode:engineMode) }
        _ = try normalData(value,maximum:16384); envelope = value; return value
    }
}
func normalEpochCase(_ test: GuardianCase, generation: Int) throws -> GuardianCase {
    guard (1...3).contains(generation), test.action != "supervisor-death" else { throw GuardianFault.reapUnproved }
    if ["restart","crash-restart"].contains(test.action) {
        return GuardianCase(row:test.row,name:test.name,action:test.action == "crash-restart" && generation == 1 ? "crash-restart" : "cycle",engine:test.engine)
    }
    return test
}

func guardianRole(paths: Paths, fixture: FixtureSpec, run: String, generation: Int, action: String, until end: Double, input: NativeFixtureInput? = nil) throws {
    var normalInherited: [NormalClose] = []
    let inherited = OwnedResources(); for fd: Int32 in [3,4,5,6,7,8] { inherited.own("inherited\(fd)") { errno = 0; let rc = close(fd); normalInherited.append(NormalClose(fd:fd,rc:rc,errno:errno)); return rc } }; defer { inherited.finish() }
    let c26Mode = action == "supervisor-death"; var registry: C26Frame?; var c26Ack = C26Reader(); var c26State = C26Handshake()
    let terminalResources = OwnedResources(); defer { terminalResources.finish() }; var c26Release = C26Release()
    if c26Mode {
        terminalResources.own("terminal11") { close(11) }
        do {
            var info = stat()
            guard fstat(11,&info) == 0, info.st_mode & S_IFMT == S_IFIFO, fcntl(11,F_SETFD,FD_CLOEXEC) == 0 else { throw GuardianFault.reapUnproved }
            for fd: Int32 in [3,4,6,11] { try c26Nonblocking(fd) }
        } catch {
            var proof = inherited.finish(); proof.results += terminalResources.finish().results
            throw ResourceFailure(code:.reapUnproved,proof:proof)
        }
    }
    let api = DarwinKernel(); _ = signal(SIGTERM,{ _ in guardianSignalCancelled = true }); _ = signal(SIGINT,{ _ in guardianSignalCancelled = true })
    if !c26Mode { _ = fcntl(3,F_SETFL,O_NONBLOCK); _ = fcntl(4,F_SETFL,O_NONBLOCK); _ = fcntl(6,F_SETFL,O_NONBLOCK) }
    var retained: [DirectOwner] = []; var control = FrameReader(); var ack = FrameReader(); var engine: HeldChild? = nil; var output = try Drainer([9,10])
    var state = "idle"; var primary: GuardianFault? = nil; var engineExit: Int32? = nil; var reaped = false; var readyFD: Int32 = -1; var controlInputHash: String? = nil
    func status(_ birth: Birth? = nil) throws {
        var value = Status(v:input?.context.schedule == nil ? 1 : 2,run:run,generation:generation,state:state,error:primary?.rawValue ?? "none",birth:birth,
                           reapOwner:reaped ? "guardian" : "unproved",bytes:output.bytes,drained:output.drained,exit:engineExit)
        if value.v == 2, let birth, let engine, birth == engine.birth {
            let launch = try fdRoleManifest(engine); try launch.validate(destinations:[0,1,2]); value.launch = launch.launch; value.nullClose = launch.nullClose
            let closes = normalInherited.filter{[7,8].contains($0.fd)}.sorted{$0.fd < $1.fd}; guard closes.count == 2, closes.allSatisfy({$0.proved}) else { throw GuardianFault.cleanup }
            value.closed = closes.map{[Int64($0.fd),Int64($0.rc),Int64($0.errno)]}
        }; try send(normalData(value,maximum:512),fd:5,until:end)
    }

    do {
        while now() < end - 4 {
            if guardianSignalCancelled { primary = .cancelled; break }
            var lease: UInt8 = 0; let n = Darwin.read(4,&lease,1)
            if n == 0 { break }; if n > 0 { throw GuardianFault.invalidFixture }
            if n < 0 && errno != EAGAIN && errno != EINTR { throw GuardianFault.cleanup }
            if let frame = try control.read(3,until:end-4) {
                if input.map(normalC15) == true { controlInputHash = sha(frame) }
                let message = try Control.parse(frame,run:run,generation:generation)
                if message.op != .start { primary = message.op == .cancel ? .cancelled : nil; break }
                if engine != nil { try status(); continue } // Idempotent Connect does not create another E.
                state = "starting"; try status()
                let (_,hash) = try stableHash(paths.engine,maximum:83_818_578,until:end-4)
                guard hash == "d652879eed7e38b866fa980bc2e119dcdb13968fe5e6583670293a258686d0e7" else { throw GuardianFault.identity }
                let profile = try Profile.make(role:.guardian,engine:true,paths:paths,fixture:fixture)
                let argv = try profile.launcher(profile:paths.eprofile,executable:paths.engine,args:["run","-c",paths.config,"-D",paths.ework,"--disable-color"])
                engine = try spawnAbsolute(argv,cwd:paths.ework,env:minimalEnv(paths),mappings:C26Channels.engineMappings,suspended:true,until:end,retain:{retained.append($0)})
                inherited.dispose("inherited7"); inherited.dispose("inherited8"); guard inherited.proof.proved else { throw GuardianFault.cleanup }; try status(engine!.birth)
                let ackEnd = min(end-4,now()+1); var accepted = false
                while !accepted {
                    if c26Mode {
                        let frames = try c26Ack.read(6,until:ackEnd); guard frames.count <= 1 else { throw GuardianFault.reapUnproved }
                        if let frame = frames.first {
                            guard try c26Ack.read(6,until:ackEnd).isEmpty else { throw GuardianFault.reapUnproved }
                            let value = try c26Release.accept(frame,reader:c26Ack,run:run,generation:generation,
                                supervisor:api.birth(getppid()),guardian:api.birth(getpid()),engine:engine!.birth,
                                setup:{try c26Nonblocking(6)},observe:{try api.birth($0.pid)},
                                release:{try engine!.signal(api,value:SIGCONT,parent:getpid())})
                            c26State = c26Release.handshake; registry = value; accepted = true
                        } else { guard !c26Ack.ended else { throw GuardianFault.reapUnproved }; try pause(ackEnd) }
                    } else if let frame = try ack.read(6,until:ackEnd) { let value = try Control.parse(frame,run:run,generation:generation); guard value.op == .start else { throw GuardianFault.identity }; accepted = true }
                    else { guard !ack.ended else { throw GuardianFault.identity }; try pause(ackEnd) }
                }
                if !c26Mode { try engine!.signal(api,value:SIGCONT,parent:getpid()) }
                let readyEnd = min(end-4,now()+5)
                while now() < readyEnd {
                    try output.tick(); guard !output.overflow else { throw GuardianFault.overflow }
                    if c26Mode { guard try c26Ack.read(6,until:readyEnd).isEmpty, c26Ack.pending.isEmpty, !c26Ack.ended else { throw GuardianFault.reapUnproved } }
                    guard !control.ended else { throw GuardianFault.cancelled }
                    if let frame = try control.read(3,until:readyEnd) {
                        let value = try Control.parse(frame,run:run,generation:generation)
                        if value.op != .start { throw value.op == .cancel ? GuardianFault.cancelled : GuardianFault.readiness }
                    }
                    var leaseByte: UInt8 = 0; let leaseResult = Darwin.read(4,&leaseByte,1)
                    guard leaseResult != 0 else { throw GuardianFault.cancelled }
                    if try api.terminal(engine!.birth.pid,until:readyEnd) { throw GuardianFault.readiness }
                    do { readyFD = try socksReady(fixture,until:readyEnd); if c26Mode { _ = try c26State.readiness() }; state = "ready"; try status(); if action == "crash-restart" { try engine!.signal(api,value:SIGKILL,parent:getpid()) }; break }
                    catch { try pause(readyEnd) }
                }
                guard state == "ready" else { throw GuardianFault.readiness }
            }
            if control.ended { break }
            if let engine {
                if c26Mode && !c26Ack.ended { guard try c26Ack.read(6,until:end-4).isEmpty, c26Ack.pending.isEmpty else { throw GuardianFault.reapUnproved } }
                try output.tick(); guard !output.overflow else { throw GuardianFault.overflow }
                if try api.terminal(engine.birth.pid,until:end-4) { throw GuardianFault.readiness }
            }
            if now()+0.011 < end-4 { try pause(end-4) }
        }
    } catch let error as GuardianFault { primary = error } catch { primary = .cleanup }
    state = "stopping"
    if readyFD >= 0 { let fd = readyFD; readyFD = -1; guard close(fd) == 0 else { primary = .cleanup } }
    if let owned = engine {
        do { let selfBirth = try api.birth(getpid()); _ = try exactGroup(api,leader:HeldChild(birth:selfBirth),registered:[selfBirth,owned.birth],until:end) }
        catch let fault as GuardianFault { primary = fault } catch { primary = .cleanup }
    }
    var outputs: [Drainer?] = retained.map{_ in output}
    let proofs = cleanupHeldChildren(api,owners:retained,outputs:&outputs,until:end)
    if let proof = proofs.first {
        output = outputs[0]!; engineExit = proof.exit; reaped = proof.reaped
        if !proof.errors.isEmpty || !proof.drained || !proof.closed || !proof.reaped { primary = .reapUnproved }
    } else { for fd in [7,8] { inherited.dispose("inherited\(fd)") }; do { try output.finish(until:end) } catch { primary = .cleanup } }
    output.closeAll(); state = primary == nil ? "idle" : "failed"
    if !c26Mode { do { try status() } catch { primary = .cleanup } }
    if !c26Mode {
        for fd in [3,4,6,7,8] { inherited.dispose("inherited\(fd)") }
        guard inherited.proof.proved, output.drained, !output.overflow, output.closeErrors == 0,
              retained.count == (engine == nil ? 0 : 1) else { throw GuardianFault.reapUnproved }
        let selfBirth = try api.birth(getpid()); let drain = try normalDrain(output)
        var closedEngine: NormalEngine?
        if let engine {
            guard let owner = retained.first, owner === engine.owner, !owner.held, let wait = owner.normalWait,
                  owner.evidence.reaped, owner.evidence.closed, owner.evidence.errors.isEmpty else { throw GuardianFault.reapUnproved }
            closedEngine = NormalEngine(birth:engine.birth,wait:wait,drain:drain,writers:normalInherited.filter{[7,8].contains($0.fd)},resources:owner.resources.results.map{NormalResource(kind:$0.kind,rc:$0.result)})
        }
        let terminal = NormalTerminal(v:input?.context.schedule == nil ? 1 : 2,kind:"normal-terminal",run:run,generation:generation,guardian:selfBirth,engine:closedEngine,
            error:primary?.rawValue ?? "none",inherited:normalInherited,output:drain,controlInputHash:controlInputHash)
        try terminal.validate(run:run,generation:generation,guardian:selfBirth,registeredEngine:engine?.birth)
        try normalGSeal(terminal,send:{try send($0,fd:5,until:end)},close:{inherited.dispose("inherited5"); return normalInherited.last!})
        return
    }
    let inheritedProof = inherited.finish()
    if !inheritedProof.proved { primary = .cleanup }
    if c26Mode {
        guard primary == nil, reaped, output.drained, output.closeErrors == 0, let exit = engineExit, var terminal = registry else { throw GuardianFault.reapUnproved }
        let writerResults = try [Int32(7),8].map { fd -> C26Close in
            guard let result = inheritedProof.results.first(where:{$0.kind == "inherited\(fd)"}) else { throw GuardianFault.reapUnproved }
            return C26Close(fd:fd,rc:result.result)
        }
        let proof = C26Reap(kind:"direct_reap",pid:terminal.owners["E"]!.birth.pid,status:exit,drained:output.drained,bytes:output.bytes,close_results:writerResults + output.closeResults)
        guard proof.valid(terminal.owners["E"]!.birth) else { throw GuardianFault.reapUnproved }
        terminal.kind = "terminal"
        for role in terminal.owners.keys { terminal.owners[role]!.state = "terminal" }
        terminal.owners["E"]!.wait = exit; terminal.owners["E"]!.closed = true; terminal.owners["E"]!.observations = [.reap(proof)]
        for role in ["H","echo"] { terminal.owners[role]!.observations = try c26NativeAbsence(terminal.owners[role]!.birth,until:end)
            terminal.owners[role]!.absence = true; terminal.owners[role]!.closed = true }
        try terminal.validate(run:run,generation:generation,s:terminal.owners["S"]!.birth.pid,b:terminal.owners["S"]!.birth.parent,uid:getuid())
        try c26State.complete(terminal)
        try c26Send(terminal.data(),fd:11,until:end)
        terminalResources.dispose("terminal11")
        if !terminalResources.proof.proved {
            // Keep G observable until the same absolute deadline so B cannot publish a close-fault transcript.
            while now() < end { try pause(end) }; throw GuardianFault.cleanup
        }
    }
    if let primary { throw primary }
}

func inheritedControl(_ test: GuardianCase, paths: Paths, fixture: FixtureSpec, run: String, generation: Int, until end: Double) throws -> CaseRecord {
    let api = DarwinKernel(); let parent = try api.birth(getpid()); let stdoutPipe = try Pipe.make(); let stderrPipe = try Pipe.make()
    defer { stdoutPipe.closeAll(); stderrPipe.closeAll() }
    guard [stdoutPipe.read,stdoutPipe.write,stderrPipe.read,stderrPipe.write].allSatisfy({$0 < 7}), dup2(stdoutPipe.write,7) == 7, dup2(stderrPipe.write,8) == 8 else { throw GuardianFault.spawn }
    var writers: [NormalClose] = []; func closeWriter(_ fd: Int32) { errno = 0; let rc = close(fd); writers.append(NormalClose(fd:fd,rc:rc,errno:errno)) }
    errno = 0; let pid = fork(); guard pid >= 0 else { closeWriter(7); closeWriter(8); throw GuardianFault.spawn }
    if pid == 0 {
        alarm(1); stdoutPipe.closeAll(); stderrPipe.closeAll()
        guard dup2(7,1) == 1, dup2(8,2) == 2 else { _exit(1) }; closeWriter(7); closeWriter(8)
        do { let observed = try helperProbe(test,paths:paths,fixture:fixture,run:run,generation:generation,until:min(end,now()+0.8),nested:true)
            try send(encode(observed),fd:1,until:min(end,now()+0.8)); _exit(0)
        } catch { _exit(1) }
    }
    let owner = DirectOwner(pid:pid,parent:getpid(),policyWitness:true); var owned: HeldChild?; var drain = try Drainer([stdoutPipe.takeRead(),stderrPipe.takeRead()]); var done = false
    defer { if !done { var outputs: [Drainer?] = [drain]; _ = cleanupHeldChildren(api,owners:[owner],outputs:&outputs,until:end) }; drain.closeAll() }
    let birth = try api.birth(pid); guard birth.parent == parent.pid, birth.group == parent.group, birth.session == parent.session, birth.uid == parent.uid else { throw GuardianFault.identity }
    owner.registered = birth; owned = HeldChild(birth:birth,owner:owner)
    closeWriter(7); closeWriter(8); stdoutPipe.closeWrite(); stderrPipe.closeWrite()
    guard writers.allSatisfy({$0.proved}), stdoutPipe.closeErrors == 0, stderrPipe.closeErrors == 0 else { throw GuardianFault.cleanup }
    while !(try api.terminal(pid,until:end)) { try drain.tick(); try pause(end) }
    try drain.finish(until:end); let status = try owned!.reap(api,until:end); done = true; drain.closeAll()
    guard status == 0, drain.retained[1].isEmpty, !drain.overflow, drain.closeErrors == 0 else { throw GuardianFault.reapUnproved }
    var record = try JSONDecoder().decode(CaseRecord.self,from:drain.retained[0]); guard record.result == "observed", record.name == test.name, record.run == run, record.generation == generation, record.births == [birth] else { throw GuardianFault.identity }
    owner.resources = ResourceProof(results:(stdoutPipe.normalCloses + stderrPipe.normalCloses).map{ResourceResult(kind:"child-pipe-\($0.fd)",result:$0.rc)})
    let proof = NormalEngine(birth:birth,wait:owner.normalWait!,drain:try normalDrain(drain),writers:writers,resources:owner.resources.results.map{NormalResource(kind:$0.kind,rc:$0.result)})
    try proof.validate(guardian:parent)
    record.controlEvidence = ControlEvidence(action:test.action,kind:test.action == "early-engine" ? "held-topology" : "inherited-child",stage:"direct-child-closure",inputHash:sha(drain.retained[0]),
        expected:ControlMeasure(stage:test.action == "early-engine" ? "before-readiness" : "denial"),observed:ControlMeasure(rc:record.syscallResult,errno:record.syscallErrno,count:drain.bytes.reduce(0,+),birth:birth,stage:test.action == "early-engine" ? "before-readiness" : "denial"),subject:parent,child:proof)
    record.births = [parent]; record.effects?.current["helper"] = try currentRolePair("helper",birth:parent,until:end) { sample in guard sample.sockets.isEmpty else { throw GuardianFault.denial } }; return record
}
final class ControlKernel: KernelAPI {
    let base: KernelAPI; let action: String; let subject: Birth; let decoy: Birth; var fired = false; var signalCalls = 0; var faultErrno: Int32? = nil
    init(base: KernelAPI, action: String, subject: Birth, decoy: Birth) { self.base = base; self.action = action; self.subject = subject; self.decoy = decoy }
    func readReapPolicy() throws -> Bool { try base.readReapPolicy() }; func clock() -> Double { base.clock() }; func idle(until end: Double) throws { try base.idle(until:end) }
    func group(_ group: pid_t) throws -> [pid_t] { try base.group(group) }; func originalAbsent(_ birth: Birth) throws -> Bool { try base.originalAbsent(birth) }
    func birth(_ pid: pid_t) throws -> Birth {
        let value = try base.birth(pid)
        if !fired && ["birth-mismatch","unrelated"].contains(action) && pid == subject.pid { fired = true
            if action == "unrelated" { return decoy }
            return Birth(pid:value.pid,parent:value.parent,uid:value.uid,group:value.group,session:value.session,seconds:value.seconds,micros:(value.micros+1)%1_000_000,status:value.status)
        }; return value
    }
    func signal(_ pid: pid_t, _ value: Int32) throws { if !fired && action == "signal-error" { fired = true; faultErrno = EIO; throw GuardianFault.cleanup }; signalCalls += 1; try base.signal(pid,value) }
    func terminal(_ pid: pid_t, until end: Double) throws -> Bool { if !fired && action == "wait-error" { fired = true; faultErrno = EIO; throw GuardianFault.reapUnproved }; return try base.terminal(pid,until:end) }
    func reap(_ pid: pid_t, until end: Double) throws -> Int32 { try base.reap(pid,until:end) }
}
func currentRolePair(_ role: String, birth: Birth, until end: Double, classify: (inout CurrentSample) throws -> Void) throws -> [CurrentSample] {
    let api = EffectSnapshotAPI(); var first = try api.snapshot(birth,end); try classify(&first); try pause(end,0.011)
    var second = try api.snapshot(birth,end); try classify(&second); try currentPair(first,second,until:end); return [first,second]
}
func effectProfile(_ profile: Profile) -> EffectProfile { EffectProfile(hash:sha(profile.data),reads:profile.allowedReads,writes:profile.writes,execs:profile.execs) }
func effectMappings(_ resources: [NormalResource]) throws -> [CurrentMappedFD] {
    try resources.compactMap { value in
        guard value.kind.hasPrefix("map:") else { return nil }; let fields = value.kind.split(separator:":")
        guard fields.count == 5, let origin = Int32(fields[1]), let source = Int32(fields[2]), let target = Int32(fields[3]), value.rc == 0,
              fields[4] == "pipe" || fields[4] == "vnode-null" && target == 0 else { throw GuardianFault.identity }
        return CurrentMappedFD(source:source,destination:target,type:UInt32(fields[4] == "pipe" ? PROX_FDTYPE_PIPE : PROX_FDTYPE_VNODE),sourceClosed:NormalClose(fd:source,rc:value.rc,errno:0),originFD:origin)
    }
}
// Probes never target public services. Every unexpected success is a qualification failure.
func helperProbe(_ test: GuardianCase, paths: Paths, fixture: FixtureSpec, run: String, generation: Int, until end: Double, nested: Bool = false) throws -> CaseRecord {
    if !nested && ["inherited-read","inherited-write","inherited-network","baseline-read","baseline-write","baseline-connect","early-engine"].contains(test.action) { return try inheritedControl(test,paths:paths,fixture:fixture,run:run,generation:generation,until:end) }
    var record = CaseRecord(row:test.row,name:test.name,run:run,generation:generation)
    record.births = [try DarwinKernel().birth(getpid())]; record.fds = [0,1,2]; record.effects = EffectRecord()
    let outside = paths.root+"-decoy/read.txt"; let externalWrite = paths.root+"-decoy/new.txt"
    let owned = paths.ework+"/probe.txt"; let runtime = "/usr/lib/libSystem.B.dylib"
    func file(_ path: String, write: Bool) -> (Int32,Int32) {
        errno = 0; let fd = open(path,write ? (O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW) : (O_RDONLY | O_NOFOLLOW),0o600); let error = errno
        if fd >= 0 {
            var byte: UInt8 = write ? 65 : 0; let count = write ? Darwin.write(fd,&byte,1) : Darwin.read(fd,&byte,1)
            errno = 0; let rc = close(fd); record.effects!.fdCloses.append(NormalClose(fd:fd,rc:rc,errno:errno))
            if count != 1 || rc != 0 { return (-1,EIO) }
        }
        record.negativeTarget = path; return (fd >= 0 ? 0 : -1,error)
    }
    func network(_ host: String, _ port: Int, udp: Bool = false, bindOnly: Bool = false) throws -> (Int32,Int32) {
        let fd = socket(AF_INET,udp ? SOCK_DGRAM : SOCK_STREAM,0); guard fd >= 0 else { return (-1,errno) }
        defer { errno = 0; let rc = close(fd); record.effects!.fdCloses.append(NormalClose(fd:fd,rc:rc,errno:errno)) }
        _ = fcntl(fd,F_SETFL,O_NONBLOCK); var addr = try address(host,port); errno = 0
        let rc = withUnsafePointer(to:&addr) { p in p.withMemoryRebound(to:sockaddr.self,capacity:1) {
            bindOnly ? bind(fd,$0,socklen_t(MemoryLayout<sockaddr_in>.size)) : connect(fd,$0,socklen_t(MemoryLayout<sockaddr_in>.size))
        } }
        let error = errno; record.negativeTarget = "\(udp ? "udp" : "tcp")://\(host):\(port)"
        if rc == 0 || (!bindOnly && !udp && error == EINPROGRESS) {
            if bindOnly {
                errno = 0; let result = listen(fd,1); let error = errno
                if result == 0 { try currentCalibrate(fd,state:Int32(TSI_S_LISTEN),until:end)
                    record.effects!.current["helper"] = try currentRolePair("helper",birth:record.births[0],until:end) { sample in for i in sample.sockets.indices { guard sample.sockets[i].fd == fd else { throw GuardianFault.denial }; sample.sockets[i].class = "owned-listener" } }
                }; return (result,error)
            }
            var descriptor = pollfd(fd:fd,events:Int16(POLLOUT),revents:0)
            _ = poll(&descriptor,1,Int32(max(0,min(end-now(),1))*1000)); var socketError: Int32 = 0; var size = socklen_t(MemoryLayout<Int32>.size)
            guard getsockopt(fd,SOL_SOCKET,SO_ERROR,&socketError,&size) == 0 else { return (-1,errno) }
            if socketError == 0 {
                try send(Data([0x51]),fd:fd,until:min(end,now()+1)); record.connections.append(record.negativeTarget!)
                if !udp { try currentCalibrate(fd,state:Int32(TSI_S_ESTABLISHED),until:end)
                    record.effects!.current["helper"] = try currentRolePair("helper",birth:record.births[0],until:end) { sample in for i in sample.sockets.indices { guard sample.sockets[i].fd == fd else { throw GuardianFault.denial }; sample.sockets[i].class = "echo-outbound" } }
                }; return (0,0)
            }
            return (-1,socketError)
        }
        return (rc,error)
    }
    var observation: (Int32,Int32); var positive = false
    switch test.action {
    case "read-owned": observation = file(paths.config,write:false); positive = true
    case "write-owned": observation = file(owned,write:true); positive = true
    case "baseline-read": observation = file(outside,write:false); positive = true
    case "baseline-write": observation = file(externalWrite,write:true); positive = true
    case "read-outside","inherited-read": observation = file(outside,write:false)
    case "write-outside","inherited-write": observation = file(externalWrite,write:true)
    case "read-runtime": observation = file(runtime,write:false); positive = true
    case "listen-owned": observation = try network("127.0.0.1",fixture.socksPort,bindOnly:true); positive = true
    case "connect-owned": observation = try network("127.0.0.1",fixture.echoPort); positive = true
    case "baseline-connect":
        var hints = addrinfo(); hints.ai_family = AF_INET; hints.ai_socktype = SOCK_STREAM; var answer: UnsafeMutablePointer<addrinfo>?
        guard getaddrinfo("localhost",String(fixture.echoPort+1),&hints,&answer) == 0 else { throw GuardianFault.denial }; if let answer { freeaddrinfo(answer) }
        let udp = try network("127.0.0.1",fixture.echoPort+1,udp:true); guard udp.0 == 0 else { throw GuardianFault.denial }
        observation = try network("127.0.0.1",fixture.echoPort+1); positive = true
    case "connect-wrong-port","connect-extra","inherited-network": observation = try network("127.0.0.1",fixture.echoPort+1)
    case "connect-wrong-ip": observation = try network("127.0.0.2",fixture.echoPort+1)
    case "connect-udp","connect-dns": observation = try network("127.0.0.1",fixture.echoPort+1,udp:true)
    case "listen-wrong-port": observation = try network("127.0.0.1",fixture.echoPort+1,bindOnly:true)
    case "connect-ipv6":
        let fd = socket(AF_INET6,SOCK_STREAM,0); guard fd >= 0 else { throw GuardianFault.denial }; defer { close(fd) }
        var addr = sockaddr_in6(); addr.sin6_len = UInt8(MemoryLayout<sockaddr_in6>.size); addr.sin6_family = sa_family_t(AF_INET6); addr.sin6_port = in_port_t(fixture.echoPort+1).bigEndian
        _ = "::1".withCString{inet_pton(AF_INET6,$0,&addr.sin6_addr)}; errno = 0
        let rc = withUnsafePointer(to:&addr) { $0.withMemoryRebound(to:sockaddr.self,capacity:1){connect(fd,$0,socklen_t(MemoryLayout<sockaddr_in6>.size))} }; observation = (rc,errno); record.negativeTarget = "[::1]:\(fixture.echoPort+1)"
    case "connect-domain":
        // A resolver attempt is separate from numeric socket controls and must itself be refused.
        var hints = addrinfo(); hints.ai_family = AF_INET; hints.ai_socktype = SOCK_STREAM; var answer: UnsafeMutablePointer<addrinfo>?
        errno = 0; let rc = getaddrinfo("localhost",String(fixture.echoPort+1),&hints,&answer); let error = errno; if let answer { freeaddrinfo(answer) }
        observation = (Int32(rc),error); record.negativeTarget = "domain:localhost"
    case "injected-fd": errno = 0; let rc = fcntl(200,F_GETFD); observation = (rc,errno); record.negativeTarget = "fd:200"
    case "replace-profile": observation = file(paths.eprofile,write:true)
    case "extra-exec":
        var actions: posix_spawn_file_actions_t?; guard posix_spawn_file_actions_init(&actions) == 0 else { throw GuardianFault.spawn }; defer { posix_spawn_file_actions_destroy(&actions) }
        let name = strdup("/usr/bin/true"); defer { free(name) }; var args = [name,nil]; var env: [UnsafeMutablePointer<CChar>?] = [nil]; var pid: pid_t = 0
        let rc = posix_spawn(&pid,"/usr/bin/true",&actions,nil,&args,&env)
        observation = (rc == 0 ? 0 : -1,Int32(rc)); record.negativeTarget = "/usr/bin/true"
        if rc == 0 { _ = kill(pid,SIGKILL); _ = try DarwinKernel().reap(pid,until:end) }
    case "fork","double-fork":
        errno = 0; let pid = fork(); let error = errno
        if pid == 0 { alarm(1); _exit(0) }
        if pid > 0 { _ = try DarwinKernel().reap(pid,until:end) }
        // A successful first fork already fails; no intentionally unowned grandchild is created.
        observation = (pid < 0 ? -1 : 0,error); record.negativeTarget = test.action
    case "setsid": errno = 0; let rc = setsid(); observation = (rc < 0 ? -1 : 0,errno); record.negativeTarget = "setsid"
    case "setpgid": errno = 0; let rc = setpgid(0,0); observation = (rc,errno); record.negativeTarget = "setpgid"
    case "silence","deadline","ignore-term","birth-mismatch","unrelated","signal-error","wait-error","drain-error":
        if test.action == "ignore-term" { _ = signal(SIGTERM,SIG_IGN) }
        while now() < end { usleep(10000) }; throw GuardianFault.timeout
    case "flood":
        let bytes = Data(repeating:65,count:8192)
        for _ in 0..<10 { try send(bytes,fd:1,until:end) }; observation = (0,0); positive = true
    case "early-engine","early-guardian": observation = (0,0); positive = true
    default: throw GuardianFault.invalidFixture
    }
    record.syscallResult = observation.0; record.syscallErrno = observation.1
    let denied = observation.0 < 0 && (observation.1 == EPERM || observation.1 == EACCES || (test.action == "injected-fd" && observation.1 == EBADF))
    guard positive ? observation.0 == 0 : denied else { throw GuardianFault.denial }
    guard record.effects!.fdCloses.allSatisfy({$0.proved}) else { throw GuardianFault.cleanup }
    if record.effects!.current["helper"] == nil { record.effects!.current["helper"] = try currentRolePair("helper",birth:record.births[0],until:end) { sample in guard sample.sockets.isEmpty else { throw GuardianFault.denial } } }
    record.result = "observed"; record.error = "none"; record.state = "idle"
    return record // Parent alone adds wait/drain, target integrity and port evidence before PASS.
}

func readSmall(_ path: String, maximum: Int, until end: Double) throws -> Data {
    let fd = open(path,O_RDONLY | O_NOFOLLOW | O_NONBLOCK); guard fd >= 0 else { throw GuardianFault.identity }; defer { close(fd) }
    let before = try fileIdentity(path); var st = stat()
    guard before.mode & UInt32(S_IFMT) == UInt32(S_IFREG), before.size >= 0, before.size <= maximum,
          fstat(fd,&st) == 0, FileIdentity(st) == before else { throw GuardianFault.identity }
    var data = Data(); var buffer = [UInt8](repeating:0,count:4096)
    while true { try deadline(end); let n = Darwin.read(fd,&buffer,buffer.count); if n == 0 { break }; guard n > 0 else { throw GuardianFault.identity }; data.append(contentsOf:buffer.prefix(n)); guard data.count <= maximum else { throw GuardianFault.overflow } }
    guard data.count == before.size, fstat(fd,&st) == 0, FileIdentity(st) == before, try fileIdentity(path) == before else { throw GuardianFault.identity }; return data
}
func exclusive(_ data: Data, _ path: String, until end: Double) throws {
    let fd = open(path,O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW,0o600); guard fd >= 0 else { throw GuardianFault.identity }; defer { close(fd) }
    try send(data,fd:fd,until:end); guard fsync(fd) == 0 else { throw GuardianFault.cleanup }
}
func profileFile(_ profile: Profile, path: String, until end: Double) throws {
    try exclusive(profile.data,path,until:end); guard sha(try readSmall(path,maximum:8192,until:end)) == sha(profile.data) else { throw GuardianFault.profile }
}

struct C26EffectsPacket: Encodable {
    let v = 2; let kind = "c26-effects"; let run: String; let generation: Int; let caseIndex: Int
    let fixtureHash: String; let contextHash: String; let engineConfigHash: String; let effects: EffectRecord
}
func engineEffects(_ manifests: [String:FDRoleManifest], fixture: FixtureSpec, until end: Double, ready: Bool = true) throws -> [String:[CurrentSample]] {
    let socks = try address("127.0.0.1",fixture.socksPort); let echo = try address("127.0.0.1",fixture.echoPort)
    let socksRaw = currentHex(socks.sin_addr.s_addr)+currentHex(socks.sin_port); let echoRaw = currentHex(echo.sin_addr.s_addr)+currentHex(echo.sin_port)
    let api = EffectSnapshotAPI(); var result: [String:[CurrentSample]] = [:]
    for attempt in 0..<2 {
        for role in manifests.keys.sorted() {
            let manifest = manifests[role]!; var sample = try api.snapshot(manifest.birth,end)
            for i in sample.sockets.indices {
                let socket = sample.sockets[i]; let label: String
                if role == "E", socket.state == TSI_S_LISTEN, socket.localRaw == socksRaw { label = "owned-listener" }
                else if role == "E", socket.state == TSI_S_ESTABLISHED, socket.localRaw == socksRaw { label = "socks-inbound" }
                else if role == "E", socket.state == TSI_S_ESTABLISHED, socket.remoteRaw == echoRaw { label = "echo-outbound" }
                else if role == "G", socket.state == TSI_S_ESTABLISHED, socket.remoteRaw == socksRaw { label = "socks-inbound" }
                else if role == "echo", socket.state == TSI_S_LISTEN, socket.localRaw == echoRaw { label = "owned-listener" }
                else if role == "echo", socket.state == TSI_S_ESTABLISHED, socket.localRaw == echoRaw { label = "echo-inbound" }
                else { throw GuardianFault.denial }; sample.sockets[i].class = label
            }
            try currentValidate(sample,birth:manifest.birth,mappings:manifest.mappings,closed:manifest.closed); result[role,default:[]].append(sample)
        }
        if attempt == 0 { try pause(end,0.011) }
    }
    for pair in result.values { try currentPair(pair[0],pair[1],until:end) }
    if ready, let e = result["E"]?.first, let g = result["G"]?.first, let echo = result["echo"]?.first {
        let inbound = e.sockets.filter{$0.class == "socks-inbound"}; let outbound = e.sockets.filter{$0.class == "echo-outbound"}
        let client = g.sockets.filter{$0.class == "socks-inbound"}; let accepted = echo.sockets.filter{$0.class == "echo-inbound"}
        guard e.sockets.count == 3, inbound.count == 1, outbound.count == 1, client.count == 1, accepted.count == 1,
              inbound[0].localRaw == client[0].remoteRaw, inbound[0].remoteRaw == client[0].localRaw,
              outbound[0].localRaw == accepted[0].remoteRaw, outbound[0].remoteRaw == accepted[0].localRaw else { throw GuardianFault.readiness }
    }; return result
}
func ownedSocketCalibration(_ fixture: FixtureSpec, until end: Double) throws -> [NormalClose] {
    let listener = try socket4(host:"127.0.0.1",port:fixture.socksPort,listening:true); var fds = [listener]; var closes: [NormalClose] = []; var primary: Error?
    do {
        let client = try socket4(host:"127.0.0.1",port:fixture.socksPort); fds.append(client); var accepted: Int32 = -1
        while accepted < 0 { accepted = accept(listener,nil,nil); if accepted < 0 { guard errno == EAGAIN || errno == EINTR else { throw GuardianFault.cleanup }; try pause(end) } }
        fds.append(accepted); guard fcntl(accepted,F_SETFD,FD_CLOEXEC) == 0 else { throw GuardianFault.cleanup }
        try currentCalibrate(listener,state:Int32(TSI_S_LISTEN),until:end); try currentCalibrate(client,state:Int32(TSI_S_ESTABLISHED),until:end); try currentCalibrate(accepted,state:Int32(TSI_S_ESTABLISHED),until:end)
    } catch { primary = error }
    for fd in fds { errno = 0; let rc = close(fd); closes.append(NormalClose(fd:fd,rc:rc,errno:errno)) }
    guard closes.allSatisfy({$0.proved}) else { throw GuardianFault.cleanup }; if let primary { throw primary }; return closes
}
// This recipe permits no engine work publications; observe the owned directory rather than infer an empty file map.
func effectEmptyWork(_ path: String, until end: Double) throws -> NormalClose {
    try deadline(end); var before = stat(); guard lstat(path,&before) == 0, before.st_uid == getuid(),
        before.st_mode & S_IFMT == S_IFDIR, before.st_mode & 0o7777 == 0o700 else { throw GuardianFault.identity }
    guard let directory = opendir(path) else { throw GuardianFault.identity }
    let fd = dirfd(directory); var primary: Error?
    do {
        var held = stat(); guard fstat(fd,&held) == 0, held.st_dev == before.st_dev, held.st_ino == before.st_ino,
              held.st_uid == before.st_uid, held.st_mode == before.st_mode else { throw GuardianFault.identity }
        while true {
            try deadline(end); errno = 0
            guard let entry = readdir(directory) else { guard errno == 0 else { throw GuardianFault.identity }; break }
            let name = withUnsafePointer(to:&entry.pointee.d_name) { pointer in pointer.withMemoryRebound(to:CChar.self,capacity:Int(entry.pointee.d_namlen)+1) { String(cString:$0) } }
            guard name == "." || name == ".." else { throw GuardianFault.denial }
        }
        var after = stat(); guard lstat(path,&after) == 0, after.st_dev == held.st_dev, after.st_ino == held.st_ino,
              after.st_uid == held.st_uid, after.st_mode == held.st_mode else { throw GuardianFault.identity }
    } catch { primary = error }
    errno = 0; let rc = closedir(directory); let proof = NormalClose(fd:fd,rc:rc,errno:errno)
    guard proof.proved else { throw GuardianFault.cleanup }; if let primary { throw primary }; return proof
}
func supervisedEngine(_ test: GuardianCase, paths: Paths, fixture: FixtureSpec, run: String, generation: Int, until end: Double, normal: NormalOwnerCollector? = nil, input: NativeFixtureInput? = nil) throws -> CaseRecord {
    let api = DarwinKernel(); var record = CaseRecord(row:test.row,name:test.name,run:run,generation:generation)
    let c15 = normal.map{normalC15($0.input)} == true; let admitted = input ?? normal?.input; let integrated = admitted?.context.schedule != nil
    var registeredRaw: Data?; var eManifest: FDRoleManifest?; var heldManifest: [String:FDRoleManifest] = [:]; var blocker: Int32 = -1
    if integrated { record.schema = 2; record.effects = EffectRecord(); record.effects!.fdCloses = try ownedSocketCalibration(fixture,until:end-4); record.effects!.fdCloses.append(try effectEmptyWork(paths.ework,until:end-4)) }
    let c26 = try C26Channels.inherited(action:test.action); let c26Resources = c26?.resources ?? OwnedResources()
    defer { c26Resources.finish() }
    var c26Ack = C26Reader(); var registration: C26Frame?; var c26Acked = false; var c26State = C26Handshake()
    var channels: [Pipe] = []; defer { channels.forEach{$0.closeAll()} }
    for _ in 0..<12 { channels.append(try Pipe.make()) }
    // 0 control H→G; 1 lease S→G; 2 status G→S; 3 ack S→G; 4/5 E output; 6 S→H; 7/8 H output; 9/10 echo output; 11 echo lease.
    let gprofile = try Profile.make(role:.guardian,paths:paths,fixture:fixture)
    let hprofile = try Profile.make(role:.hostShim,paths:paths,fixture:fixture)
    let eprofile = try Profile.make(role:.guardian,engine:true,paths:paths,fixture:fixture)
    let echoProfile = try Profile.make(role:.echo,paths:paths,fixture:fixture)
    record.profileHashes = ["guardian":sha(gprofile.data),"host-shim":sha(hprofile.data),"engine":sha(eprofile.data),"echo":sha(echoProfile.data)]
    if integrated { record.effects!.profiles = ["guardian":effectProfile(gprofile),"host-shim":effectProfile(hprofile),"engine":effectProfile(eprofile),"echo":effectProfile(echoProfile)]
        if c15 { record.profileHashes.removeValue(forKey:"engine"); record.profileHashes.removeValue(forKey:"echo"); record.effects!.profiles.removeValue(forKey:"engine"); record.effects!.profiles.removeValue(forKey:"echo") }
        if test.action == "occupied" { blocker = try socket4(host:"127.0.0.1",port:fixture.socksPort,listening:true); try currentCalibrate(blocker,state:Int32(TSI_S_LISTEN),until:end-4)
            let raw = Data((try currentOwnEndpoint(blocker,peer:false)).utf8); record.controlEvidence = ControlEvidence(action:test.action,kind:"owned-mutation",stage:"owned-listener",inputHash:sha(raw),expected:ControlMeasure(count:fixture.socksPort,stage:"before-release"),observed:ControlMeasure(rc:0,count:fixture.socksPort,birth:try api.birth(getpid()),stage:"before-release",bytes:currentHexData(raw)),subject:try api.birth(getpid()),child:nil)
        }
    }
    let args = [paths.root,run,String(generation),String(guardianCases.firstIndex(where:{$0.name == test.name})!),String(end)]
    var retained: [DirectOwner] = []; var finalized = false
    var host: HeldChild?; var echo: HeldChild?; var hostOutput: Drainer?; var echoOutput: Drainer?
    var out: Drainer?
    defer {
        if !finalized {
            channels.forEach{$0.closeWrite()}
            var outputs: [Drainer?] = retained.map{ $0 === retained.first ? out : $0.pid == echo?.birth.pid ? echoOutput : hostOutput }
            _ = cleanupHeldChildren(api,owners:retained,outputs:&outputs,until:end)
        }
    }
    var guardian = try spawnAbsolute(gprofile.launcher(profile:paths.gprofile,executable:paths.selfPath,args:[Role.guardian.rawValue]+args),cwd:paths.work,env:minimalEnv(paths),
        mappings:[(channels[0].read,3),(channels[1].read,4),(channels[2].write,5),(channels[3].read,6),(channels[4].write,7),(channels[5].write,8),(channels[4].read,9),(channels[5].read,10)] + (c26.map{$0.terminalMappings} ?? []),group:true,until:end,retain:{retained.append($0); normal?.retain("G",$0)})
    if normal != nil { guardian.owner.releaseBarrier = { throw GuardianFault.reapUnproved } }
    if c26 != nil { c26Resources.dispose("c26-term"); guard c26Resources.proof.proved else { throw GuardianFault.cleanup } }
    var engineBirth: Birth?; var reader = FrameReader(); var normalReader = NormalStatusReader();
    func nextStatus(_ limit: Double) throws -> Data? { if normal != nil { return try normalReader.read(channels[2].read,until:limit) }; return try reader.read(channels[2].read,until:limit) }
    var statusEnded: Bool { normal == nil ? reader.ended : normalReader.ended }; var status: Status?; var primary: GuardianFault?
    var guardianTerminal = false; var emergency = false; guardian.owner.fdUnproved = true; out = try Drainer([channels[4].takeRead(),channels[5].takeRead()]); guardian.owner.fdUnproved = false
    if c26 != nil { try c26Nonblocking(channels[2].read) } else { _ = fcntl(channels[2].read,F_SETFL,O_NONBLOCK) }
    channels[0].closeRead(); channels[1].closeRead(); channels[2].closeWrite(); channels[3].closeRead()
    channels[4].closeWrite(); channels[5].closeWrite()
    do {
        if !c15 { echo = try spawnAbsolute(echoProfile.launcher(profile:paths.root+"/profiles/echo.sb",executable:paths.selfPath,args:[Role.echo.rawValue]+args),cwd:paths.work,env:minimalEnv(paths),mappings:[(channels[9].write,1),(channels[10].write,2),(channels[11].read,3)],until:end,retain:{retained.append($0); normal?.retain("echo",$0)})
        echo!.owner.fdUnproved = true; echoOutput = try Drainer([channels[9].takeRead(),channels[10].takeRead()]); echo!.owner.fdUnproved = false }
        host = try spawnAbsolute(hprofile.launcher(profile:paths.root+"/profiles/host.sb",executable:paths.selfPath,args:[Role.hostShim.rawValue]+args),cwd:paths.work,env:minimalEnv(paths),mappings:[(channels[0].write,3),(channels[6].read,4),(channels[7].write,1),(channels[8].write,2)],until:end,retain:{retained.append($0); normal?.retain("H",$0)})
        host!.owner.fdUnproved = true; hostOutput = try Drainer([channels[7].takeRead(),channels[8].takeRead()]); host!.owner.fdUnproved = false
        channels[0].closeWrite(); channels[6].closeRead(); channels[7].closeWrite(); channels[8].closeWrite(); channels[9].closeWrite(); channels[10].closeWrite(); channels[11].closeRead()
        record.births = [guardian.birth,host!.birth] + (echo.map{[$0.birth]} ?? []); record.fds = [3,4,5,6,7,8,9,10]
        if integrated && (c15 || test.action == "cancel-before") {
            heldManifest["G"] = try fdRoleManifest(guardian); heldManifest["H"] = try fdRoleManifest(host!)
            if let echo { heldManifest["echo"] = try fdRoleManifest(echo) }
            for (role,m) in heldManifest { try m.validate(destinations:role == "G" ? Array(0...10) : role == "H" ? Array(0...4) : Array(0...3)) }
            record.effects!.fdManifest = heldManifest; record.effects!.current = try engineEffects(heldManifest,fixture:fixture,until:end-4,ready:false)
            if test.action == "cancel-before" { record.effects!.profiles.removeValue(forKey:"engine"); record.profileHashes.removeValue(forKey:"engine") }
        }
        let start = Control(run:run,generation:generation,op:test.action == "cancel-before" ? .cancel : .start)
        try send(start.data,fd:channels[6].write,until:end-4)
        if test.action == "duplicate" { try send(start.data,fd:channels[6].write,until:end-4) }
        var stopped = false
        while now() < end-4 {
            try hostOutput?.tick(); try echoOutput?.tick()
            if let frame = try nextStatus(end-4) {
                let value = try JSONDecoder().decode(Status.self,from:frame)
                if integrated && test.action == "stale-ready" && value.state == "ready" {
                            let injected = Status(v:2,run:run,generation:3,state:"ready",error:"none",birth:nil,reapOwner:"unproved",bytes:[0,0],drained:false,exit:nil)
                            let raw = try normalData(injected,maximum:512); var refused = false
                            do { try statusAdmission(try normalDecode(Status.self,raw,maximum:512),run:run,generation:generation,schema:2) } catch GuardianFault.identity { refused = true }
                            guard refused, generation == 1 else { throw GuardianFault.readiness }
                            record.controlEvidence = ControlEvidence(action:test.action,kind:"boundary-injection",stage:"status-admission",inputHash:sha(raw),expected:ControlMeasure(stage:"generation-refused"),observed:ControlMeasure(sha256:sha(raw),stage:"generation-refused",bytes:currentHexData(raw)),subject:engineBirth,child:nil)
                }
                try statusAdmission(value,run:run,generation:generation,schema:integrated ? 2 : 1)
                status = value
                if let birth = value.birth {
                    guard engineBirth == nil, birth.parent == guardian.birth.pid, birth.uid == getuid(), birth.group == guardian.birth.group,
                          try api.birth(birth.pid).sameIdentity(birth) else { throw GuardianFault.identity }
                    if normal != nil { guard birth.session == guardian.birth.session else { throw GuardianFault.identity }; try normal!.registerEngine(birth) }
                    if integrated {
                        eManifest = try fdStatusAdmission(value,raw:frame,guardian:guardian.birth,run:run,generation:generation); registeredRaw = frame
                        heldManifest["G"] = try fdRoleManifest(guardian,closed:value.closed!.map{NormalClose(fd:Int32($0[0]),rc:Int32($0[1]),errno:Int32($0[2]))})
                        heldManifest["H"] = try fdRoleManifest(host!); heldManifest["echo"] = try fdRoleManifest(echo!); heldManifest["E"] = eManifest
                        for (role,m) in heldManifest { try m.validate(destinations:role == "G" ? Array(0...Int32(test.action == "supervisor-death" ? 11 : 10)) : role == "H" ? Array(0...4) : role == "echo" ? Array(0...3) : [0,1,2]) }
                    }
                    engineBirth = birth; record.births.append(birth); record.engineSpawns += 1
                    _ = try exactGroup(api,leader:guardian,registered:[guardian.birth,birth],until:end-4)
                    if integrated && ["cancel-ready","occupied"].contains(test.action) {
                        record.effects!.fdManifest = heldManifest; record.effects!.current = try engineEffects(heldManifest,fixture:fixture,until:min(end-4,now()+0.8),ready:false)
                    }
                    if let c26 {
                        let births = ["S":try api.birth(getpid()),"G":guardian.birth,"E":birth,"H":host!.birth,"echo":echo!.birth]
                        let value = C26Frame(v:1,run:run,generation:generation,kind:"registered",owners:births.mapValues{C26Owner($0)})
                        try value.validate(run:run,generation:generation,s:getpid(),b:getppid(),uid:getuid())
                        let registeredBytes = try value.data(); try c26State.register(value); registration = value
                        try c26Send(registeredBytes,fd:c26.registration,until:end-4)
                        while !c26Acked {
                            let frames = try c26Ack.read(c26.ack,until:end-4)
                            guard frames.count <= 1 else { throw GuardianFault.reapUnproved }
                            if let frame = frames.first {
                                guard frame == registeredBytes, !c26Ack.ended, c26Ack.pending.isEmpty else { throw GuardianFault.reapUnproved }
                                _ = try C26Frame.parse(frame,run:run,generation:generation,s:getpid(),b:getppid(),uid:getuid())
                                try c26State.ack(frame); try c26Send(frame,fd:channels[3].write,until:end-4); c26Acked = true
                            } else { guard !c26Ack.ended else { throw GuardianFault.reapUnproved }; try pause(end-4) }
                        }
                    } else { try send(Control(run:run,generation:generation,op:.start).data,fd:channels[3].write,until:end-4) }
                    if test.action == "cancel-ready" { try send(Control(run:run,generation:generation,op:.cancel).data,fd:channels[6].write,until:end-4); stopped = true }
                }
                if value.state == "ready" && !stopped {
                    guard !["cancel-before","cancel-ready","occupied"].contains(test.action) else { throw GuardianFault.readiness }
                    if integrated {
                        guard let registeredRaw, let eManifest, eManifest.registeredRaw == currentHexData(registeredRaw) else { throw GuardianFault.reapUnproved }
                        record.effects!.fdManifest = heldManifest; record.effects!.current = try engineEffects(heldManifest,fixture:fixture,until:end-4)

                    }
                    switch test.action {
                    case "host-crash": try host!.signal(api,value:SIGKILL,parent:getpid())
                    case "host-eof","window-close": channels[6].closeWrite()
                    case "lease-eof": channels[1].closeWrite()
                    case "guardian-kill": try guardian.signal(api,value:SIGKILL,parent:getpid()); emergency = true
                    case "supervisor-death":
                        guard let c26, c26Acked, registration != nil else { throw GuardianFault.reapUnproved }
                        record.effects!.fdCloses.append(try effectEmptyWork(paths.ework,until:end-4))
                        guard let admitted, let effects = record.effects, let engine = admitted.observed.engine else { throw GuardianFault.reapUnproved }
                        try send(encode(C26EffectsPacket(run:run,generation:generation,caseIndex:admitted.context.index,fixtureHash:admitted.fixtureHash,contextHash:admitted.contextHash,engineConfigHash:sha(engine),effects:effects)),fd:1,until:end-4)
                        let value = try c26State.readiness()
                        try c26Send(value.data(),fd:c26.registration,until:end-4)
                        // B alone kills its held S; S remains alive without self-signaling until that event.
                        while now() < end { try pause(end) }; throw GuardianFault.reapUnproved
                    case "harness-cancel": try send(Control(run:run,generation:generation,op:.cancel).data,fd:channels[6].write,until:end-4)
                    case "crash-restart": break // G injects crash through its own held E handle.
                    default: try send(Control(run:run,generation:generation,op:.stop).data,fd:channels[6].write,until:end-4)
                    }
                    stopped = true
                }
            }
            if try api.terminal(guardian.birth.pid,until:end-4) { guardianTerminal = true; break }
            if statusEnded { throw GuardianFault.cleanup }; if now()+0.011 < end-4 { try pause(end-4) }
        }
        guard guardianTerminal else { throw GuardianFault.timeout }
    } catch let fault as GuardianFault { primary = fault; emergency = true } catch { primary = .cleanup; emergency = true }
    channels[1].closeWrite(); channels[6].closeWrite(); channels[3].closeWrite(); channels[11].closeWrite()
    do {
        if guardianTerminal && !emergency {
            while !statusEnded {
                if let frame = try nextStatus(end) { status = try JSONDecoder().decode(Status.self,from:frame) }
                else if !statusEnded { try pause(end) }
            }
        }
        if emergency || status?.reapOwner != "guardian" && engineBirth != nil {
            guard let engineBirth else { throw GuardianFault.reapUnproved }
            // Retain leader until all registered original E births have two absence observations.
            let listed = try api.group(guardian.birth.group)
            guard listed.allSatisfy({$0 == guardian.birth.pid || $0 == engineBirth.pid}) else { throw GuardianFault.identity }
            guardian.owner.signalRegisteredGroup = true
            guardian.owner.releaseBarrier = {
                var observations: [NormalSample] = []
                for sample in 0..<2 {
                    var info = proc_bsdinfo(); errno = 0
                    let count = proc_pidinfo(engineBirth.pid,Int32(PROC_PIDTBSDINFO),0,&info,Int32(MemoryLayout<proc_bsdinfo>.size)); let birthError = errno
                    guard count == 0, birthError == ESRCH else { throw GuardianFault.reapUnproved }
                    errno = 0; let group = getpgid(engineBirth.pid); let groupError = errno
                    guard group == -1, groupError == ESRCH else { throw GuardianFault.reapUnproved }
                    observations.append(NormalSample(at_ms:UInt64(api.clock()*1000),pid:engineBirth.pid,proc_result:count,proc_errno:birthError,pgid_result:group,pgid_errno:groupError))
                    if sample == 0 { try pause(end) }
                }; if let normal { try normal.observeOrphan(NormalOrphan(kind:"os_orphan",birth:engineBirth,heldLeader:guardian.birth,samples:observations),owner:guardian.owner) }; return true
            }
            // The common owner controller below supplies both group/direct stages without a per-child reserve.
            record.reapOwner = "unproved"; record.outputLowerBound = true; record.bytes = out?.bytes ?? [0,0]; record.drained = out?.drained ?? false

        } else {
            guard let status, engineBirth == nil || status.reapOwner == "guardian", status.drained else { throw GuardianFault.reapUnproved }
            record.reapOwner = engineBirth == nil ? "guardian" : status.reapOwner; record.bytes = status.bytes; record.drained = status.drained
        }
        // Consume the final status and its EOF before releasing the direct G handle.
        while !emergency && !statusEnded {
            if let frame = try nextStatus(end) { status = try JSONDecoder().decode(Status.self,from:frame) }
            else if !statusEnded { try pause(end) }
        }
        if let normal, !emergency {
            guard statusEnded, let terminal = normalReader.terminal else { throw GuardianFault.reapUnproved }
            try normal.accept(terminal); try out!.finish(until:end)
            let normalOwner = guardian.owner
            guardian.owner.releaseBarrier = { try normalTerminalRelease(normalReader,output:out!,owner:normalOwner) }
            guard try guardian.owner.releaseBarrier!() else { throw GuardianFault.reapUnproved }
            guardian.owner.barrierProved = true; record.exit = try guardian.reap(api,until:end)
        } else if guardian.owner.releaseBarrier == nil { record.exit = try guardian.reap(api,until:end) }
        if integrated && ["cancel-ready","occupied"].contains(test.action) {
            guard let terminal = normalReader.terminal, terminal.error == (test.action == "occupied" ? "readiness" : "cancelled"), terminal.engine != nil,
                  test.action != "occupied" || terminal.engine!.wait.status != 0 else { throw GuardianFault.reapUnproved }
        }
        let expectedNegative = ["invalid-control","stale-generation","cancel-before","cancel-ready","bad-config","occupied","crash-restart","harness-cancel"].contains(test.action)
        guard primary == nil, emergency || status?.error == "none" || expectedNegative else { throw GuardianFault.denial }
        record.state = status?.state ?? "failed"; record.result = "passed"; record.error = "none"
    } catch let fault as GuardianFault { record.error = fault.rawValue } catch { record.error = GuardianFault.cleanup.rawValue }
    var outputs: [Drainer?] = retained.map{ $0.pid == guardian.birth.pid ? out : $0.pid == echo?.birth.pid ? echoOutput : hostOutput }
    let proofs = cleanupHeldChildren(api,owners:retained,outputs:&outputs,until:end); finalized = true
    if !outputs.isEmpty { out = outputs[0] }; if c15 { if outputs.count > 1 { hostOutput = outputs[1] } } else { if outputs.count > 1 { echoOutput = outputs[1] }; if outputs.count > 2 { hostOutput = outputs[2] } }
    for (i,proof) in proofs.enumerated() {
        if retained[i].pid == guardian.birth.pid { record.exit = proof.exit ?? record.exit }
        if !proof.reaped || !proof.drained || !proof.closed || !proof.errors.isEmpty { record.result = "failed"; record.error = GuardianFault.reapUnproved.rawValue }
    }
    if guardian.owner.releaseBarrier != nil && (normal == nil || emergency) {
        if guardian.owner.barrierProved && !guardian.held { record.reapOwner = "os_orphan" }
        else { record.result = "failed"; record.error = GuardianFault.reapUnproved.rawValue }
    } else if record.exit != 0 { record.result = "failed"; record.error = GuardianFault.cleanup.rawValue }
    out?.closeAll(); hostOutput?.closeAll(); echoOutput?.closeAll(); channels.forEach{$0.closeAll()}
    record.fdClosed = channels.allSatisfy{$0.read < 0 && $0.write < 0 && $0.closeErrors == 0} && proofs.allSatisfy{$0.closed}
    if blocker >= 0 { errno = 0; let rc = close(blocker); record.effects?.fdCloses.append(NormalClose(fd:blocker,rc:rc,errno:errno)); blocker = -1; guard rc == 0 else { throw GuardianFault.cleanup } }
    record.portsReusable = reusable([fixture.socksPort,fixture.echoPort])
    if !record.fdClosed || !record.portsReusable { record.result = "failed"; record.error = GuardianFault.cleanup.rawValue }
    if let normal {
        do {
            guard let out, let hostOutput else { throw GuardianFault.reapUnproved }
            try normal.closeChild("G",out); try normal.closeChild("H",hostOutput)
            if !c15 { guard let echoOutput else { throw GuardianFault.reapUnproved }; try normal.closeChild("echo",echoOutput) }
            normal.recordResources(channels.flatMap{$0.normalCloses} + out.normalCloses + hostOutput.normalCloses + (echoOutput?.normalCloses ?? []))
            if c15 { guard let terminal = normalReader.terminal, terminal.error == "invalid_fixture", terminal.controlInputHash == sha(controlRecipe(run,generation,test.action)), record.engineSpawns == 0 else { throw GuardianFault.reapUnproved }
                record.controlEvidence = ControlEvidence(action:test.action,kind:"boundary-injection",stage:"control-parse",inputHash:terminal.controlInputHash!,expected:ControlMeasure(stage:"invalid_fixture"),observed:ControlMeasure(count:0,sha256:terminal.controlInputHash,stage:"invalid_fixture"),subject:guardian.birth,child:nil)
            }
        } catch { normal.block("normal-engine-closure") }
    }
    if integrated { record.effects!.fdCloses.append(try effectEmptyWork(paths.ework,until:end)); record.effects!.fdCloses += channels.flatMap{$0.normalCloses} + (out?.normalCloses ?? []) + (hostOutput?.normalCloses ?? []) + (echoOutput?.normalCloses ?? []) }
    return record
}

struct PackageRecord: Codable {
    let schema: Int; let result: String; let tool: ToolEvidence?; let cases: [CaseRecord]; let expandedCases: [String]
    let error: String; let gaps: [String]; let externalEffects: String; var normal_owner: NormalOwnerEnvelope? = nil
    var qualificationGaps: [String]? = nil
    enum CodingKeys: String, CodingKey { case schema,result,tool,cases,expandedCases,error,gaps,externalEffects,normal_owner,qualificationGaps }
    func encode(to encoder: Encoder) throws { var c = encoder.container(keyedBy:CodingKeys.self)
        try c.encode(schema,forKey:.schema); try c.encode(result,forKey:.result); try c.encode(tool,forKey:.tool); try c.encode(cases,forKey:.cases); try c.encode(expandedCases,forKey:.expandedCases)
        try c.encode(error,forKey:.error); try c.encode(gaps,forKey:.gaps); try c.encode(externalEffects,forKey:.externalEffects)
        if schema == 2 { try c.encode(normal_owner,forKey:.normal_owner); try c.encode(qualificationGaps,forKey:.qualificationGaps) } else { try c.encodeIfPresent(normal_owner,forKey:.normal_owner) }
    }
}

let sourceGaps = [
    "C26 channel SOURCE candidate is not target-qualified; Swift imports, FD ownership, actual native/B absence and end-to-end controls remain unqualified",
    "C22 malformed-config and occupied-port mutation/restoration controls remain unimplemented",
    "C20 retained stale-ready status injection remains unimplemented",
    "C09 inherited child effects require actual fork child probe under G policy; direct helper probes do not qualify inheritance",
    "C13-C16 live admission fault injections remain unimplemented; pure source/bootstrap refusals are separate synthetic evidence",
    "C29 early G/E held topology controls remain unimplemented; synthetic held-child tests are separate",
    "C30-C32 kernel/drain/source/report/manifest live fault injection controls remain unimplemented",
    "Cross-case fresh nonce/root publication and complete observed listeners/connections/effects inventory remain unqualified",
    "Restart/crash-restart require a fresh B epoch and normal-owner proof before engine spawn; native input consumer is not target-qualified",
    "Normal owner/epoch SOURCE candidate remains unqualified for actual waits, orphan observations, real file effects, profiles and all missing controls",
    "Trusted compiler publication SOURCE candidate has no target toolchain/descendant lifetime, real filesystem or historical effects qualification"

]
func supervisorCase(_ test: GuardianCase, paths: Paths, fixture: FixtureSpec, run: String, generation: Int, until end: Double, normal: NormalOwnerCollector? = nil, input: NativeFixtureInput? = nil) throws -> CaseRecord {
    var refused = CaseRecord(row:test.row,name:test.name,run:run,generation:generation)
    if normal == nil && input?.context.schedule == nil { try nativeFixtureFreshEpoch(test.action) }
    if normal?.input.context.schedule == nil && normal != nil && ["fork","double-fork","setsid","setpgid"].contains(test.action) { normal!.block("unsupported-descendant-control"); return refused }
    if ["bad-config"].contains(test.action) {
        refused.error = GuardianFault.reapUnproved.rawValue; refused.negativeTarget = sourceGaps.joined(separator:"; "); return refused
    }
    if test.action == "supervisor-death" { _ = try C26Channels.lexical(action:test.action) }
    if test.engine || normal.map({normalC15($0.input)}) == true {
        return try supervisedEngine(test,paths:paths,fixture:fixture,run:run,generation:generation,until:end,normal:normal,input:input)
    }
    guard ["read-owned","write-owned","baseline-read","baseline-write","read-outside","write-outside","read-runtime","listen-owned","connect-owned","baseline-connect",
        "connect-wrong-port","connect-wrong-ip","connect-extra","connect-ipv6","connect-domain","connect-udp","connect-dns","listen-wrong-port",
        "inherited-read","inherited-write","inherited-network","injected-fd","replace-profile","extra-exec","fork","double-fork","setsid","setpgid",
        "silence","deadline","ignore-term","flood","early-engine","early-guardian","birth-mismatch","unrelated","signal-error","wait-error","drain-error"].contains(test.action) else {
        refused.error = GuardianFault.identity.rawValue; refused.negativeTarget = "build admission or injected-API test required; no live PASS asserted"; return refused
    }
    let helper = try (normal?.input.context.schedule != nil && [18,19,20,61].contains(normal!.input.context.index) ? Profile.make(role:.guardian,paths:paths,fixture:fixture) : nativeFixtureHelperProfile(paths:paths,fixture:fixture))
    let profilePath = paths.root+"/profiles/probe-\(test.name).sb"; _ = try prepublishedProbe(helper,path:profilePath,until:end)
    var auxiliary: [NormalClose] = []
    func closeAux(_ fd: Int32) -> Int32 { errno = 0; let rc = close(fd); auxiliary.append(NormalClose(fd:fd,rc:rc,errno:errno)); return rc }
    var injectionSource: Int32 = -1; defer { if injectionSource >= 0 { _ = closeAux(injectionSource) } }
    let api = DarwinKernel()
    var allowedListener = try socket4(host:"127.0.0.1",port:fixture.echoPort,listening:true)
    var sentinel = try socket4(host:"127.0.0.1",port:fixture.echoPort+1,listening:true)
    var udpSentinel = socket(AF_INET,SOCK_DGRAM,0); guard udpSentinel >= 0 else { throw GuardianFault.cleanup }; defer { if udpSentinel >= 0 { _ = closeAux(udpSentinel) } }
    var udpAddress = try address("127.0.0.1",fixture.echoPort+1)
    guard fcntl(udpSentinel,F_SETFL,O_NONBLOCK) == 0, fcntl(udpSentinel,F_SETFD,FD_CLOEXEC) == 0,
          withUnsafePointer(to:&udpAddress,{$0.withMemoryRebound(to:sockaddr.self,capacity:1){bind(udpSentinel,$0,socklen_t(MemoryLayout<sockaddr_in>.size))}}) == 0 else { throw GuardianFault.cleanup }
    defer { if allowedListener >= 0 { close(allowedListener) }; if sentinel >= 0 { close(sentinel) } }
    let decoy = paths.root+"-decoy/read.txt"
    let before = try stableHash(decoy,maximum:4096,until:end)
    let outsideWrite = paths.root+"-decoy/new.txt"
    var outsideStat = stat(); guard lstat(outsideWrite,&outsideStat) != 0 && errno == ENOENT else { throw GuardianFault.identity }
    var injectedFD: Int32 = -1
    if test.action == "injected-fd" {
        let source = open(decoy,O_RDONLY | O_NOFOLLOW); guard source >= 0 else { throw GuardianFault.identity }
        if normal != nil { injectionSource = source }
        defer { if normal == nil { close(source) } }
        guard dup2(source,200) == 200, fcntl(200,F_GETFD) >= 0 else { throw GuardianFault.identity }; injectedFD = 200
    }
    defer { if injectedFD >= 0 { close(injectedFD) } }
    let stdoutPipe = try Pipe.make(); defer { stdoutPipe.closeAll() }
    let stderrPipe = try Pipe.make(); defer { stderrPipe.closeAll() }
    var drainFault = false; var drainFaultErrno: Int32? = nil
    var drain = try Drainer([stdoutPipe.takeRead(),stderrPipe.takeRead()],readCall:{fd,maximum in
        if test.action == "drain-error" && !drainFault { drainFault = true; drainFaultErrno = EIO; return (-1,drainFaultErrno!,Data()) }; return normalReadCall(fd,maximum)
    }); defer { drain.closeAll() }
    let args = [Role.controlHelper.rawValue,paths.root,run,String(generation),String(guardianCases.firstIndex(where:{$0.name == test.name})!),String(end)]
    let baseline = test.action.hasPrefix("baseline-")
    let argv = baseline ? [paths.selfPath]+args : try helper.launcher(profile:profilePath,executable:paths.selfPath,args:args)
    var retained: [DirectOwner] = []; var finalized = false
    defer { if !finalized { stdoutPipe.closeWrite(); stderrPipe.closeWrite(); var outputs: [Drainer?] = retained.map{_ in drain}; _ = cleanupHeldChildren(api,owners:retained,outputs:&outputs,until:end); if !outputs.isEmpty { drain = outputs[0]! } } }
    let heldCurrent = normal?.input.context.schedule != nil && ["early-guardian","flood"].contains(test.action)
    var owned = try spawnAbsolute(argv,cwd:paths.ework,env:minimalEnv(paths),mappings:[(stdoutPipe.write,1),(stderrPipe.write,2)],group:normal.map({normalEarlyG($0.input)}) == true,suspended:heldCurrent,until:end,retain:{retained.append($0); normal?.retain("helper",$0)})
    var issuedSignals: [Int32] = []
    var cleanupNeeded = true
    defer { if cleanupNeeded && owned.held { _ = owned.cleanupDirect(api,output:&drain,until:end); finalized = true } }
    stdoutPipe.closeWrite(); stderrPipe.closeWrite(); var timed = false
    if heldCurrent {
        refused.effects = EffectRecord(); refused.effects!.current["helper"] = try currentRolePair("helper",birth:owned.birth,until:end-4) { sample in
            guard sample.sockets.isEmpty else { throw GuardianFault.denial }; try currentValidate(sample,birth:owned.birth,mappings:owned.owner.currentMappings,closed:[])
        }
        try owned.signal(api,value:SIGCONT,parent:getpid())
    }
    let faultControl = ["birth-mismatch","unrelated","signal-error","wait-error","drain-error"].contains(test.action)
    if faultControl {
        let injected = ControlKernel(base:api,action:test.action,subject:owned.birth,decoy:try api.birth(getpid())); var refusal: GuardianFault?; var observedBirth: Birth? = nil
        do {
            if ["birth-mismatch","unrelated","signal-error"].contains(test.action) { try owned.signal(injected,value:SIGTERM,parent:getpid()) }
            else if test.action == "wait-error" { _ = try injected.terminal(owned.birth.pid,until:end-4) }
            else { try drain.tick() }
        } catch let fault as GuardianFault { refusal = fault }
        guard refusal != nil, injected.signalCalls == 0, test.action == "drain-error" ? drainFault : injected.fired else { throw GuardianFault.denial }
        if test.action == "unrelated" { observedBirth = injected.decoy }
        if test.action == "birth-mismatch" { let b = owned.birth; observedBirth = Birth(pid:b.pid,parent:b.parent,uid:b.uid,group:b.group,session:b.session,seconds:b.seconds,micros:(b.micros+1)%1_000_000,status:b.status) }
        refused.controlEvidence = ControlEvidence(action:test.action,kind:"injected-api",stage:test.action,inputHash:sha(try normalData(owned.birth,maximum:4096)),expected:ControlMeasure(birth:owned.birth,stage:test.action),observed:ControlMeasure(errno:drainFaultErrno ?? injected.faultErrno,count:0,birth:observedBirth,stage:refusal!.rawValue),subject:owned.birth,child:nil)
    }
    while now() < end-4 {
        try drain.tick()
        if try api.terminal(owned.birth.pid,until:end-4) { break }
        if drain.overflow { break }; try pause(end-4)
    }
    if normal?.input.context.schedule != nil && ["silence","deadline","ignore-term","birth-mismatch","unrelated","signal-error","wait-error","drain-error"].contains(test.action) {
        refused.effects = EffectRecord(); refused.effects!.current["helper"] = try currentRolePair("helper",birth:owned.birth,until:end-2) { sample in guard sample.sockets.isEmpty else { throw GuardianFault.denial } }
    }
    if !(try api.terminal(owned.birth.pid,until:end)) {
        timed = true; try owned.signal(api,value:SIGTERM,parent:getpid()); issuedSignals.append(SIGTERM); let term = min(end-2,now()+2)
        while now() < term && !(try api.terminal(owned.birth.pid,until:term)) { try drain.tick(); try pause(term) }
        if !(try api.terminal(owned.birth.pid,until:end)) { try owned.signal(api,value:SIGKILL,parent:getpid()); issuedSignals.append(SIGKILL) }
    }
    let helperManifest = try fdRoleManifest(owned)
    try drain.finish(until:end); let status = try owned.reap(api,until:end); cleanupNeeded = false; finalized = true
    var record = refused
    if !timed && !drain.overflow {
        record = try JSONDecoder().decode(CaseRecord.self,from:drain.retained[0])
        guard record.name == test.name, record.run == run, record.generation == generation, record.result == "observed" else { throw GuardianFault.identity }
    }
    if heldCurrent { record.effects = refused.effects }
    record.births = [owned.birth]; record.signals = issuedSignals; record.bytes = drain.bytes; record.exit = status; record.drained = drain.drained
    record.reapOwner = "guardian"; record.fdClosed = true; record.portsReusable = true
    let expectedTimeout = ["silence","deadline","ignore-term","birth-mismatch","unrelated","signal-error","wait-error","drain-error"].contains(test.action)
    let expectedOverflow = test.action == "flood"
    guard record.portsReusable, record.drained, drain.retained[1].isEmpty,
          (expectedTimeout && timed || expectedOverflow && drain.overflow || !timed && !drain.overflow && status == 0) else { throw GuardianFault.denial }
    let after = try stableHash(decoy,maximum:4096,until:end)
    guard before.0 == after.0, before.1 == after.1 else { throw GuardianFault.denial }
    let created = lstat(outsideWrite,&outsideStat) == 0
    guard created == (test.action == "baseline-write") else { throw GuardianFault.denial }
    let delivered = accept(sentinel,nil,nil); var sentinelBytes = 0
    if delivered >= 0 { var byte: UInt8 = 0; errno = 0; let count = Darwin.read(delivered,&byte,1); guard count == 1, byte == 0x51 else { _ = closeAux(delivered); throw GuardianFault.denial }; sentinelBytes = count; guard closeAux(delivered) == 0 else { throw GuardianFault.cleanup } }
    guard (delivered >= 0) == (test.action == "baseline-connect") else { throw GuardianFault.denial }
    var datagram: UInt8 = 0; errno = 0; let udpBytes = Darwin.read(udpSentinel,&datagram,1)
    guard test.action == "baseline-connect" ? udpBytes == 1 && datagram == 0x51 : udpBytes == -1 && errno == EAGAIN else { throw GuardianFault.denial }
    let heldUDP = udpSentinel; udpSentinel = -1; guard closeAux(heldUDP) == 0 else { throw GuardianFault.cleanup }
    record.filesBefore[decoy] = before.1; record.filesAfter[decoy] = after.1
    for path in [paths.ework+"/probe.txt",outsideWrite] {
        var value = stat(); errno = 0
        if lstat(path,&value) == 0 {
            guard (path == outsideWrite ? test.action == "baseline-write" : test.action == "write-owned"), value.st_uid == getuid(), value.st_mode & S_IFMT == S_IFREG, value.st_nlink == 1 else { throw GuardianFault.identity }
            let observed = try stableHash(path,maximum:4096,until:end); record.filesAfter[path] = observed.1
            guard try fileIdentity(path) == observed.0, unlink(path) == 0 else { throw GuardianFault.cleanup }
        } else { guard errno == ENOENT else { throw GuardianFault.cleanup } }
    }
    let allowedFD = allowedListener; allowedListener = -1; let sentinelFD = sentinel; sentinel = -1
    var auxiliaryClosed = closeAux(allowedFD) == 0; auxiliaryClosed = closeAux(sentinelFD) == 0 && auxiliaryClosed
    if injectedFD >= 0 { let ownedFD = injectedFD; injectedFD = -1; auxiliaryClosed = closeAux(ownedFD) == 0 && auxiliaryClosed }; drain.closeAll(); stdoutPipe.closeAll(); stderrPipe.closeAll()
    record.fdClosed = auxiliaryClosed && drain.closeErrors == 0 && stdoutPipe.closeErrors == 0 && stderrPipe.closeErrors == 0 && drain.fds.allSatisfy{$0 < 0} && stdoutPipe.read < 0 && stdoutPipe.write < 0 && stderrPipe.read < 0 && stderrPipe.write < 0
    record.portsReusable = reusable([fixture.socksPort,fixture.echoPort])
    guard record.portsReusable, record.fdClosed else { throw GuardianFault.cleanup }
    if injectionSource >= 0 { let fd = injectionSource; injectionSource = -1; guard closeAux(fd) == 0 else { throw GuardianFault.cleanup } }
    if let normal {
        if [18,19,20,61].contains(normal.input.context.index) { guard let child = record.controlEvidence?.child else { throw GuardianFault.reapUnproved }; try normal.acceptControlChild(child) }
        try normal.closeChild("helper",drain); normal.recordResources(auxiliary + stdoutPipe.normalCloses + stderrPipe.normalCloses + drain.normalCloses)
        record.schema = normal.input.context.schedule == nil ? 1 : 2
        if record.schema == 2 {
            if record.effects == nil { record.effects = EffectRecord() }
            record.effects!.fdManifest["helper"] = helperManifest
            record.effects!.profiles["helper"] = effectProfile(helper); record.effects!.files = EffectFiles(before:record.filesBefore,after:record.filesAfter)
            record.effects!.fdCloses += normal.resources
            for sample in record.effects!.current["helper"] ?? [] { try currentValidate(sample,birth:owned.birth,mappings:owned.owner.currentMappings,closed:[]) }
            if let rc = record.syscallResult, let error = record.syscallErrno, let target = record.negativeTarget {
                record.effects!.denials = [EffectDenial(name:test.name,target:target,rc:rc,errno:error,sentinelBytes:sentinelBytes,beforeHash:before.1,afterHash:after.1)]
            }
            if test.action == "early-guardian" { record.controlEvidence = ControlEvidence(action:test.action,kind:"held-topology",stage:"before-registration",inputHash:sha(try normalData(owned.birth,maximum:4096)),expected:ControlMeasure(stage:"before-registration"),observed:ControlMeasure(rc:status,count:0,birth:owned.birth,stage:"direct-wait"),subject:owned.birth,child:nil) }
        }
    }
    record.result = "passed"; record.error = "none"; record.profileHashes["helper"] = sha(helper.data); return record
}

#if !GUARDIAN_TESTS
@main struct GuardianMain {
    static func main() {
        var package = PackageRecord(schema:1,result:"failed",tool:nil,cases:[],expandedCases:guardianCases.map{$0.name},error:"identity",gaps:sourceGaps,externalEffects:"trusted-vendor-not-denied")
        do {
            let argv = Array(CommandLine.arguments.dropFirst())
            if argv == ["--pure-tests"] {
                let data = try JSONSerialization.data(withJSONObject:guardianPureTests(),options:[.sortedKeys]); _ = data.withUnsafeBytes{Darwin.write(1,$0.baseAddress,data.count)}; return
            }
            try nativeFixtureAdmission(argv) { admitted in
                let invocation = admitted.invocation; let fixture = admitted.fixture; let context = admitted.context
                let root = invocation.root; let paths = Paths(root:root,selfPath:root+"/bin/guardian")
                let end = invocation.end; let generation = invocation.generation; let index = invocation.index; let run = context.token
                let original = guardianCases[index]
                let test = original.action == "supervisor-death" ? original : try normalEpochCase(original,generation:generation)
                if invocation.prepare {
                    if context.schedule != nil {
                        var closes: [NormalClose] = []; let tool = try bootstrap(until:end-4,recordClose:{closes.append($0)})
                        try send(nativePublicationManifest(admitted,tool:tool,toolCloses:closes),fd:1,until:end)
                    } else { try send(nativePublicationManifest(admitted),fd:1,until:end) }; return
                }
                if original.action == "supervisor-death" && context.schedule == nil { try nativeFixtureFreshEpoch(original.action) }
                _ = signal(SIGPIPE,SIG_IGN)
                guard let role = invocation.role else { throw GuardianFault.identity }
                let c26Keys = ProcessInfo.processInfo.environment.keys.filter{$0.hasPrefix("EASYNET_C26_")}
                if role == .supervisor { _ = try C26Channels.lexical(action:test.action) }
                else { guard c26Keys.isEmpty else { throw GuardianFault.reapUnproved } }
                switch role {
                case .guardian: try guardianRole(paths:paths,fixture:fixture,run:run,generation:generation,action:test.action,until:end,input:admitted)
                case .hostShim: try hostRole(run:run,generation:generation,until:end,action:normalC15(admitted) ? test.action : nil)
                case .echo: try echoRole(fixture,until:end)
                case .controlHelper: let record = try helperProbe(test,paths:paths,fixture:fixture,run:run,generation:generation,until:end); try send(encode(record),fd:1,until:end)
                case .supervisor:
                    let tool = try bootstrap(until:end-4)
                    let normal = test.action == "supervisor-death" ? nil : try NormalOwnerCollector(input:admitted,supervisor:DarwinKernel().birth(getpid()),engineMode:test.engine)
                    let record = try supervisorCase(test,paths:paths,fixture:fixture,run:run,generation:generation,until:end,normal:normal,input:admitted)
                    package = PackageRecord(schema:context.schedule == nil ? 1 : 2,result:record.result == "passed" ? "passed" : "failed",tool:tool,cases:[record],expandedCases:guardianCases.map{$0.name},error:record.error,gaps:context.schedule == nil ? sourceGaps : [],externalEffects:"trusted-vendor-not-denied")
                    if context.schedule != nil { package.qualificationGaps = ["target imports/layout/clock epoch unqualified","actual tool signature/profile grammar unqualified","real filesystem/inherited isolation/FD/socket/current/denial/reclaim controls unqualified","independent engine archive/extraction/runtime qualification pending","GUI/org signing/NE/system consent/VPN/final ADR pending"] }
                    if let normal { package.normal_owner = try normal.seal(resources:normal.resources,work:record) }
                    try send(encode(package),fd:1,until:end)
                }
            }
        } catch let error as GuardianFault {
            package = PackageRecord(schema:1,result:"failed",tool:nil,cases:[],expandedCases:guardianCases.map{$0.name},error:error.rawValue,gaps:sourceGaps,externalEffects:"trusted-vendor-not-denied")
            if CommandLine.arguments.dropFirst().first == Role.supervisor.rawValue { if let data = try? encode(package) { _ = data.withUnsafeBytes{Darwin.write(1,$0.baseAddress,data.count)} } }
            exit(1)
        } catch { exit(1) }
    }
}
#endif
