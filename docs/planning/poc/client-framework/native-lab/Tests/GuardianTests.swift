// Synthetic tests only; no sandbox, process, SDK or engine execution is performed here.
import Foundation
import Darwin

final class InjectedKernel: KernelAPI {
    var births: [pid_t:Birth] = [:]; var members: [pid_t] = []; var observations: [[pid_t]] = []
    var absent = false; var birthFault = false; var groupFault = false; var signalFault = false
    var waitFault = false; var term = false; var signals: [(pid_t,Int32)] = []; var waits: [pid_t] = []
    var currentTime: Double = 10; var policy = true; var ignored = false; var policyFlags: Int32 = 0; var policyFault = false; var changedPolicyAt: Double? = nil
    var events: [String] = []; var exitAt: Double = 10; var idleCalls = 0
    func readReapPolicy() throws -> Bool { if policyFault { throw GuardianFault.reapUnproved }; return policy && !ignored && policyFlags & (SA_NOCLDWAIT | SA_SIGINFO) == 0 && !(changedPolicyAt.map{currentTime >= $0} ?? false) }
    func clock() -> Double { currentTime }
    func idle(until end: Double) throws { guard currentTime < end else { throw GuardianFault.timeout }; currentTime = min(end,currentTime+0.01); idleCalls += 1 }
    var absenceCalls = 0; var faultAfterAbsence: Int? = nil
    func birth(_ pid: pid_t) throws -> Birth { guard !birthFault, let value = births[pid] else { throw GuardianFault.identity }; return value }
    func group(_ group: pid_t) throws -> [pid_t] {
        guard !groupFault else { throw GuardianFault.identity }
        let value = observations.isEmpty ? members : observations.removeFirst()
        guard value.count <= 8, value.allSatisfy({$0 > 0}), Set(value).count == value.count else { throw GuardianFault.identity }; return value.sorted()
    }
    func originalAbsent(_ birth: Birth) throws -> Bool {
        absenceCalls += 1
        if let faultAfterAbsence, absenceCalls >= faultAfterAbsence { throw GuardianFault.reapUnproved }; return absent
    }
    func terminal(_ pid: pid_t, until end: Double) throws -> Bool { if waitFault { throw GuardianFault.reapUnproved }; return term && currentTime >= exitAt }
    func signal(_ pid: pid_t, _ value: Int32) throws { if signalFault { throw GuardianFault.cleanup }; signals.append((pid,value)); events.append("signal:\(pid):\(value)") }
    func reap(_ pid: pid_t, until end: Double) throws -> Int32 { if waitFault { throw GuardianFault.reapUnproved }; guard term && currentTime >= exitAt else { throw GuardianFault.reapUnproved }; waits.append(pid); events.append("wait:\(pid)"); return 0 }
}

func guardianPureTests() -> [String:Any] {
    var failed: [String] = []; var count = 0
    func check(_ name: String, _ body: () throws -> Bool) { count += 1; do { if try !body() { failed.append(name) } } catch { failed.append(name) } }
    func refuses(_ code: GuardianFault, _ body: () throws -> Void) -> Bool {
        do { try body(); return false } catch let fault as GuardianFault { return fault == code } catch { return false }
    }
    let token = String(repeating:"a",count:32); let end = now()+10
    let fixture = try! FixtureSpec.validated(socksPort:31080,echoPort:31081,nonce:token,consumedNonces:[])
    let paths = Paths(root:"/private/tmp/easynet-qb-guardian-"+token,selfPath:"/private/tmp/easynet-qb-guardian-"+token+"/bin/guardian")
    check("control-round-trip") { try Control.parse(Control(run:token,generation:1,op:.start).data,run:token,generation:1).op == .start }
    let invalid: [(String,String)] = [
        ("duplicate-v","{\"v\":1,\"v\":1,\"run\":\"\(token)\",\"generation\":1,\"op\":\"start\"}\n"),
        ("bool-v","{\"v\":true,\"run\":\"\(token)\",\"generation\":1,\"op\":\"start\"}\n"),
        ("fraction","{\"v\":1,\"run\":\"\(token)\",\"generation\":1.0,\"op\":\"start\"}\n"),
        ("stale-generation","{\"v\":1,\"run\":\"\(token)\",\"generation\":2,\"op\":\"start\"}\n"),
        ("foreign-run","{\"v\":1,\"run\":\"\(String(repeating:"b",count:32))\",\"generation\":1,\"op\":\"start\"}\n"),
        ("leading-zero","{\"v\":01,\"run\":\"\(token)\",\"generation\":1,\"op\":\"start\"}\n"),
        ("extra-key","{\"v\":1,\"run\":\"\(token)\",\"generation\":1,\"op\":\"start\",\"x\":1}\n"),
        ("missing-op","{\"v\":1,\"run\":\"\(token)\",\"generation\":1}\n"),
        ("bad-op","{\"v\":1,\"run\":\"\(token)\",\"generation\":1,\"op\":\"reload\"}\n"),
        ("no-newline","{\"v\":1,\"run\":\"\(token)\",\"generation\":1,\"op\":\"start\"}"),
        ("overflow",String(repeating:"a",count:513)+"\n"), ("escape","{\"v\":1,\"run\":\"\\u0061\",\"generation\":1,\"op\":\"start\"}\n")]
    for (name,text) in invalid { check("control-"+name) { refuses(.invalidFixture) { _ = try Control.parse(Data(text.utf8),run:token,generation:1) } } }
    for role in Role.allCases {
        check("profile-"+role.rawValue) {
            let profile = try Profile.make(role:role,paths:paths,fixture:fixture)
            let text = String(decoding:profile.data,as:UTF8.self)
            return profile.data.count <= 8192 && text.contains("(deny default)") && !text.contains("(allow network*)") && !text.contains("(subpath \"/private/tmp\")")
        }
    }
    check("profile-engine-intersection") { let p = try Profile.make(role:.guardian,engine:true,paths:paths,fixture:fixture); return p.writes == [paths.ework] && p.connects == ["127.0.0.1:31081"] && !String(decoding:p.data,as:UTF8.self).contains("process-fork") }
    for path in ["relative","/private/tmp/../decoy","/private/tmp/a\"b","/private/tmp/a\\b","/private/tmp/a\nb"] {
        check("profile-path-"+String(count)) { refuses(.identity) { _ = try safePath(path) } }
    }
    let leader = Birth(pid:100,parent:getpid(),uid:getuid(),group:100,session:100,seconds:10,micros:1,status:1)
    let child = Birth(pid:101,parent:100,uid:getuid(),group:100,session:100,seconds:11,micros:2,status:1)
    func kernel() -> InjectedKernel { let k = InjectedKernel(); k.births = [100:leader,101:child]; k.members = [100,101]; return k }
    check("held-group-two-snapshots") { try exactGroup(kernel(),leader:HeldChild(birth:leader),registered:[leader,child],until:end).count == 2 }
    check("group-count-not-bytes") { let k = kernel(); k.members = [100]; return try exactGroup(k,leader:HeldChild(birth:leader),registered:[leader],until:end).count == 1 }
    for (name,members) in [("full-nine",(100...108).map{pid_t($0)}),("duplicate",[100,100]),("negative",[100,-1]),("zero",[100,0]),("missing-leader",[101])] {
        check("inventory-"+name) { let k = kernel(); k.members = members; return refuses(.identity) { _ = try exactGroup(k,leader:HeldChild(birth:leader),registered:[leader,child],until:end) } }
    }
    check("inventory-error-zero") { let k = kernel(); k.groupFault = true; return refuses(.identity) { _ = try exactGroup(k,leader:HeldChild(birth:leader),registered:[leader,child],until:end) } }
    check("inventory-drift") { let k = kernel(); k.observations = [[100,101],[100]]; return refuses(.identity) { _ = try exactGroup(k,leader:HeldChild(birth:leader),registered:[leader,child],until:end) } }
    check("birth-mismatch-no-signal") {
        let k = kernel(); k.births[100] = Birth(pid:100,parent:getpid(),uid:getuid(),group:100,session:100,seconds:99,micros:1,status:1)
        return refuses(.identity) { try HeldChild(birth:leader).signal(k,value:SIGKILL,parent:getpid()) } && k.signals.isEmpty
    }
    check("birth-short-no-signal") { let k = kernel(); k.birthFault = true; return refuses(.identity) { try HeldChild(birth:leader).signal(k,value:SIGKILL,parent:getpid()) } && k.signals.isEmpty }
    check("unrelated-parent-no-signal") { let k = kernel(); return refuses(.identity) { try HeldChild(birth:child).signal(k,value:SIGKILL,parent:getpid()) } && k.signals.isEmpty }
    check("held-signal-error") { let k = kernel(); k.signalFault = true; return refuses(.cleanup) { try HeldChild(birth:leader).signal(k,value:SIGTERM,parent:getpid()) } }
    check("direct-wait-ECHILD") { let k = kernel(); k.waitFault = true; var held = HeldChild(birth:leader); return refuses(.reapUnproved) { _ = try held.reap(k,until:end) } && held.held }
    check("early-exit-held-until-reap") { let k = kernel(); k.term = true; var held = HeldChild(birth:leader); guard try k.terminal(100,until:end), held.held else { return false }; _ = try held.reap(k,until:end); return !held.held && k.waits == [100] }
    check("second-direct-wait-refused") { let k = kernel(); k.term = true; var held = HeldChild(birth:leader); _ = try held.reap(k,until:end); return refuses(.reapUnproved) { _ = try held.reap(k,until:end) } }
    check("orphan-present-unproved") { let k = kernel(); return refuses(.reapUnproved) { try orphanReap(k,registered:[child],until:end) } && k.waits.isEmpty }
    check("orphan-two-concordant") { let k = kernel(); k.absent = true; try orphanReap(k,registered:[child],until:end); return k.absenceCalls == 2 && k.waits.isEmpty }
    check("orphan-second-ambiguous") { let k = kernel(); k.absent = true; k.faultAfterAbsence = 2; return refuses(.reapUnproved) { try orphanReap(k,registered:[child],until:end) } }
    check("orphan-unregistered") { refuses(.reapUnproved) { try orphanReap(kernel(),registered:[],until:end) } }
    check("absolute-deadline") { refuses(.timeout) { try deadline(now()-1) } }
    check("cleanup-birth-drift-still-direct-reaps") {
        let k = kernel(); k.birthFault = true; k.term = true
        var held = HeldChild(birth:leader); var output = Drainer(syntheticEOF:true)
        let proof = held.cleanupDirect(k,output:&output,until:14)
        return proof.reaped && proof.drained && proof.closed && k.waits == [100] && k.signals.map{$0.0} == [100]
    }
    check("cleanup-signal-fault-still-direct-reaps") {
        let k = kernel(); k.signalFault = true; k.term = true
        var held = HeldChild(birth:leader); var output = Drainer(syntheticEOF:true)
        let proof = held.cleanupDirect(k,output:&output,until:14)
        return proof.reaped && proof.closed && !proof.errors.isEmpty && k.waits == [100]
    }
    check("cleanup-expired-budget-still-attempts-owned-cleanup") {
        let k = kernel(); var held = HeldChild(birth:leader); var output = Drainer(syntheticEOF:true)
        let proof = held.cleanupDirect(k,output:&output,until:9)
        return !proof.reaped && held.held && proof.closed && k.signals.map{$0.1} == [SIGTERM,SIGKILL] && k.waits.isEmpty && k.idleCalls == 0
    }
    check("cleanup-wait-fault-retains-held-child") {
        let k = kernel(); k.waitFault = true
        var held = HeldChild(birth:leader); var output = Drainer(syntheticEOF:true)
        let proof = held.cleanupDirect(k,output:&output,until:now()-1)
        return held.held && !proof.reaped && proof.closed && !proof.errors.isEmpty
    }
    check("cleanup-unrelated-child-never-signals-or-waits") {
        let k = kernel(); var held = HeldChild(birth:child); var output = Drainer(syntheticEOF:true)
        let proof = held.cleanupDirect(k,output:&output,until:end)
        return !proof.reaped && proof.closed && k.signals.isEmpty && k.waits.isEmpty
    }
    check("cleanup-three-owners-common-clock") {
        let k = kernel(); k.term = true; k.exitAt = 12.1
        let owners = (100...102).map{DirectOwner(pid:pid_t($0),parent:getpid(),policyWitness:true)}
        var outputs: [Drainer?] = owners.map{_ in Drainer(syntheticEOF:true)}
        let proofs = cleanupHeldChildren(k,owners:owners,outputs:&outputs,until:14)
        return proofs.allSatisfy{$0.reaped && $0.closed} && k.currentTime <= 14 && k.signals.prefix(3).map{$0.1} == [SIGTERM,SIGTERM,SIGTERM] && k.signals.dropFirst(3).map{$0.1} == [SIGKILL,SIGKILL,SIGKILL]
    }
    check("cleanup-owner-without-drainer") {
        let k = kernel(); k.term = true; let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true)
        var outputs: [Drainer?] = [nil]; let proof = cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0]
        return proof.reaped && proof.closed && !proof.drained && owner.registered == nil
    }
    for mode in ["ignored","no-cld-wait","siginfo","query-error","changed"] {
        check("cleanup-policy-"+mode) {
            let k = kernel(); k.ignored = mode == "ignored"; k.policyFlags = mode == "no-cld-wait" ? SA_NOCLDWAIT : mode == "siginfo" ? SA_SIGINFO : 0; k.policyFault = mode == "query-error"; k.policy = mode != "changed"
            let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true); var outputs: [Drainer?] = [nil]
            let proof = cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0]
            return !proof.reaped && owner.held && k.signals.isEmpty && k.waits.isEmpty && !proof.errors.isEmpty
        }
    }
    check("cleanup-policy-changes-before-kill") {
        let k = kernel(); k.changedPolicyAt = 11
        let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true); var outputs: [Drainer?] = [nil]
        let proof = cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0]
        return !proof.reaped && k.signals.map{$0.1} == [SIGTERM] && !proof.errors.isEmpty
    }
    check("cleanup-partial-drainer-unproved-close") {
        let k = kernel(); k.term = true; let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true); owner.fdUnproved = true
        var outputs: [Drainer?] = [nil]; let proof = cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0]
        return proof.reaped && !proof.closed && !proof.drained
    }
    check("cleanup-close-error-is-not-proof") {
        let k = kernel(); k.term = true; let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true)
        var output = Drainer(syntheticEOF:true); output.closeErrors = 1; var outputs: [Drainer?] = [output]
        return !cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0].closed
    }
    check("spawn-duplicate-target-refuses-before-acquisition") {
        let k = kernel(); var retained: [DirectOwner] = []
        return refuses(.spawn) { _ = try spawnAbsolute(["/owned"],cwd:"/",env:[],mappings:[(7,1),(8,1)],until:14,retain:{retained.append($0)},api:k) } && retained.isEmpty
    }
    check("spawn-invalid-source-refuses-before-acquisition") {
        let k = kernel(); var retained: [DirectOwner] = []
        return refuses(.spawn) { _ = try spawnAbsolute(["/owned"],cwd:"/",env:[],mappings:[(-1,1)],until:14,retain:{retained.append($0)},api:k) } && retained.isEmpty
    }
    check("spawn-nondefault-policy-before-acquisition") {
        let k = kernel(); k.ignored = true; var retained: [DirectOwner] = []
        return refuses(.spawn) { _ = try spawnAbsolute(["/owned"],cwd:"/",env:[],mappings:[],until:14,retain:{retained.append($0)},api:k) } && retained.isEmpty
    }
    check("report-limit") { refuses(.overflow) { _ = try encode(["value":String(repeating:"x",count:65536)]) } }
    check("pipe-close-once-records-error") {
        var calls: [Int32] = []; let pipe = Pipe(read:10,write:11,closeFD:{fd in calls.append(fd); return fd == 10 ? -1 : 0})
        pipe.closeAll(); pipe.closeAll()
        return calls == [10,11] && pipe.closedFDs == 1 && pipe.closeErrors == 1 && pipe.read == -1 && pipe.write == -1
    }
    check("pipe-transfer-does-not-close-transferred-read") {
        var calls: [Int32] = []; let pipe = Pipe(read:10,write:11,closeFD:{fd in calls.append(fd); return 0})
        let transferred = pipe.takeRead(); pipe.closeAll()
        return transferred == 10 && calls == [11] && pipe.closedFDs == 1 && pipe.closeErrors == 0
    }
    for kind in ["actions","attributes","cwd","dup"] {
        check("spawn-resource-post-success-"+kind) {
            let k = kernel(); var retained: [DirectOwner] = []; var closes = 0
            do { _ = try spawnAbsolute(["/owned"],cwd:"/",env:[],mappings:[],until:14,retain:{retained.append($0)},api:k,acquire:{r in r.own(kind) { closes += 1; return -1 }; return 100 }); return false }
            catch let fault as ResourceFailure { return retained.count == 1 && retained[0].held && !retained[0].resources.proved && !fault.proof.proved && closes == 1 }
        }
        check("spawn-resource-partial-"+kind) {
            let k = kernel(); var retained: [DirectOwner] = []; var closes = 0
            do { _ = try spawnAbsolute(["/owned"],cwd:"/",env:[],mappings:[],until:14,retain:{retained.append($0)},api:k,acquire:{r in r.own(kind) { closes += 1; return -1 }; throw GuardianFault.spawn }); return false }
            catch let fault as ResourceFailure { return retained.isEmpty && !fault.proof.proved && closes == 1 }
        }
    }
    check("inherited-seven-eight-close-once-failure") {
        let resources = OwnedResources(); var calls: [Int] = []
        for fd in [7,8] { resources.own("inherited\(fd)") { calls.append(fd); return fd == 7 ? -1 : 0 } }
        resources.dispose("inherited7"); resources.dispose("inherited8"); resources.dispose("inherited7"); resources.finish()
        return calls == [7,8] && !resources.proof.proved
    }
    check("pipe-partial-close-fault-proof") {
        var calls: [Int32] = []
        do { _ = try Pipe.make(acquire:{_ in [10,11]},mark:{$0 == 10 ? 0 : -1},closeFD:{fd in calls.append(fd); return fd == 11 ? -1 : 0}); return false }
        catch let fault as ResourceFailure { return Set(calls) == Set([10,11]) && calls.count == 2 && !fault.proof.proved }
    }
    check("drainer-partial-close-fault-proof") {
        var calls: [Int32] = []
        do { _ = try Drainer([10,11],prepare:{$0 == 10},closeFD:{fd in calls.append(fd); return fd == 11 ? -1 : 0}); return false }
        catch let fault as ResourceFailure { return Set(calls) == Set([10,11]) && calls.count == 2 && !fault.proof.proved }
    }
    check("terminal-wait-independent-of-failed-drainer") {
        let k = kernel(); k.term = true; let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true)
        var outputs: [Drainer?] = [Drainer(syntheticEOF:false)]; let proof = cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0]
        return proof.reaped && k.waits == [100] && !proof.drained && !proof.errors.isEmpty
    }
    for state in ["present","ambiguous","absent"] {
        check("held-leader-release-barrier-"+state) {
            let k = kernel(); k.term = true; let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true)
            owner.releaseBarrier = { if state == "ambiguous" { throw GuardianFault.reapUnproved }; return state == "absent" }
            var outputs: [Drainer?] = [Drainer(syntheticEOF:true)]; let proof = cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0]
            return state == "absent" ? proof.reaped && k.waits == [100] : !proof.reaped && owner.held && k.waits.isEmpty
        }
    }
    check("held-leader-drain-fault-retains-owner") {
        let k = kernel(); k.term = true; let owner = DirectOwner(pid:100,parent:getpid(),policyWitness:true); owner.releaseBarrier = { true }
        var outputs: [Drainer?] = [nil]; let proof = cleanupHeldChildren(k,owners:[owner],outputs:&outputs,until:14)[0]
        return !proof.reaped && owner.held && k.waits.isEmpty && !proof.drained
    }
    check("matrix-all-rows") { Set(guardianCases.map{$0.row}) == Set((1...32).map{String(format:"C%02d",$0)}) && Set(guardianCases.map{$0.name}).count == guardianCases.count }
    return ["schema":1,"result":failed.isEmpty ? "passed" : "failed","tests":count,"failed_cases":failed]
}

// Separate C26 injected suite: prior guardianPureTests/check count and bodies remain unchanged.
func c26InjectedTests() -> [String:Any] {
    var failed: [String] = []; var count = 0
    func check(_ name: String, _ body: () throws -> Bool) { count += 1; do { if try !body() { failed.append(name) } } catch { failed.append(name) } }
    func refuses(_ body: () throws -> Void) -> Bool { do { try body(); return false } catch { return true } }
    let run = String(repeating:"a",count:32)
    let roles: [(String,pid_t,pid_t,pid_t)] = [("S",111,101,111),("G",112,111,112),("E",113,112,112),("H",114,111,111),("echo",115,111,111)]
    let owners = Dictionary(uniqueKeysWithValues:roles.map{role,pid,parent,group in
        (role,C26Owner(Birth(pid:pid,parent:parent,uid:7,group:group,session:111,seconds:2,micros:0,status:0)))
    })
    let registration = C26Frame(v:1,run:run,generation:1,kind:"registered",owners:owners)
    func parse(_ data: Data) throws -> C26Frame { try C26Frame.parse(data,run:run,generation:1,s:111,b:101,uid:7) }
    func terminal() -> C26Frame {
        var value = registration; value.kind = "terminal"
        for role in value.owners.keys { value.owners[role]!.state = "terminal" }
        let reap = C26Reap(kind:"direct_reap",pid:113,status:0,drained:true,bytes:[1,2],close_results:[7,8,9,10].map{C26Close(fd:$0,rc:0)})
        value.owners["E"]!.wait = 0; value.owners["E"]!.closed = true; value.owners["E"]!.observations = [.reap(reap)]
        for role in ["H","echo"] { value.owners[role]!.closed = true; value.owners[role]!.absence = true
            value.owners[role]!.observations = [100,110].map{.absence(C26Absence(kind:"absence",at_ms:$0,pid:value.owners[role]!.birth.pid,pidinfo_rc:0,pidinfo_errno:ESRCH,pgid_rc:-1,pgid_errno:ESRCH))} }
        return value
    }
    check("c26-canonical-shared-registration-fixture") {
        let data = try registration.data()
        return sha(data) == "c0708677502d067ae852d5f38f412da7480bfa75c2404bea378201d69a88834e" && (try parse(data)) == registration && data.count == 1043
    }
    check("c26-terminal-full-typed-proofs") { let value = terminal(); return try parse(value.data()) == value }
    let alternates = ["true","1.0","1e0","1,\"v\":1","1,\"extra\":0"]
    for alternate in alternates {
        check("c26-noncanonical-v-\(alternate)") {
            let text = String(data:try registration.data(),encoding:.utf8)!.replacingOccurrences(of:"\"v\":1",with:"\"v\":\(alternate)")
            return refuses{_ = try parse(Data(text.utf8))}
        }
    }
    check("c26-escaped-key-missing-LF-extra-LF-oversize") {
        let data = try registration.data(); let text = String(data:data,encoding:.utf8)!.replacingOccurrences(of:"\"S\":",with:"\"\\u0053\":")
        return refuses{_ = try parse(Data(text.utf8))} && refuses{_ = try parse(Data(data.dropLast()))} &&
            refuses{_ = try parse(data+Data([10]))} && refuses{_ = try parse(Data(repeating:32,count:4097))}
    }
    check("c26-stage-order-and-single-ack-ready-terminal") {
        var state = C26Handshake(); var events: [String] = []
        guard refuses{_ = try state.readiness()}, refuses{try state.ack(registration.data())} else { return false }
        try state.register(registration); events.append("registry")
        guard refuses{_ = try state.readiness()}, refuses{try state.complete(terminal())} else { return false }
        let bytes = try registration.data(); guard refuses{try state.ack(bytes+Data([10]))} else { return false }
        try state.ack(bytes); events.append("ack")
        guard refuses{try state.ack(bytes)}, refuses{try state.register(registration)} else { return false }
        let ready = try state.readiness(); events.append("ready")
        guard ready.owners["E"]!.state == "ready", refuses{_ = try state.readiness()} else { return false }
        try state.complete(terminal()); events.append("terminal")
        return state.terminal && refuses{try state.complete(terminal())} && events == ["registry","ack","ready","terminal"]
    }
    check("c26-wrong-birth-and-wait-drain-close-refusals") {
        var wrong = registration; wrong.owners["H"] = wrong.owners["echo"]
        guard refuses{_ = try parse(wrong.data())} else { return false }
        for variation in 0..<5 {
            var value = terminal()
            switch variation {
            case 0: value.owners["E"]!.wait = 1
            case 1: value.owners["E"]!.observations = []
            case 2: value.owners["E"]!.observations = [.reap(C26Reap(kind:"direct_reap",pid:113,status:0,drained:false,bytes:[1,2],close_results:[7,8,9,10].map{C26Close(fd:$0,rc:0)}))]
            case 3: value.owners["E"]!.observations = [.reap(C26Reap(kind:"direct_reap",pid:113,status:0,drained:true,bytes:[1,2],close_results:[7,8,9,10].map{C26Close(fd:$0,rc:$0 == 9 ? -1 : 0)}))]
            default: value.owners["G"]!.closed = true
            }
            guard refuses{_ = try parse(value.data())} else { return false }
        }
        return true
    }
    check("c26-fragmented-read-EINTR-EAGAIN-and-partial-EOF") {
        let bytes = try registration.data(); var reader = C26Reader()
        let calls: [(Int,Int32,Data)] = [(-1,EINTR,Data()),(-1,EAGAIN,Data()),(3,0,Data(bytes.prefix(3))),(bytes.count-3,0,Data(bytes.dropFirst(3)))]
        var frames: [Data] = []
        for call in calls { frames += try reader.read(6,until:1,check:{_ in},readCall:{_ in call}) }
        guard frames == [bytes] else { return false }
        var partial = C26Reader(); _ = try partial.feed(Data(bytes.prefix(10)))
        return refuses{_ = try partial.feed(Data(),eof:true)} && refuses{_ = try reader.read(6,until:1,check:{_ in},readCall:{_ in (1,0,Data())})}
    }
    check("c26-writer-short-EINTR-EAGAIN-zero-error") {
        let data = try registration.data(); var writer = try C26Writer(data)
        try writer.advance(1,errno:0); let rest = writer.remaining
        try writer.advance(-1,errno:EINTR); try writer.advance(-1,errno:EAGAIN)
        guard writer.remaining == rest, !writer.complete, refuses{try writer.advance(0,errno:0)}, refuses{try writer.advance(-1,errno:EIO)} else { return false }
        try writer.advance(rest.count,errno:0); return writer.complete && refuses{try writer.advance(1,errno:0)}
    }
    check("c26-buffer-frame-total-and-empty-proof-limits") {
        var reader = C26Reader(); let data = try registration.data()
        for _ in 0..<8 { _ = try reader.feed(data) }
        var oversized = C26Reader(); var empty = registration; empty.owners = [:]; var state = C26Handshake()
        return refuses{_ = try reader.feed(data)} && refuses{_ = try oversized.feed(Data(repeating:32,count:8193))} && refuses{try state.register(empty)}
    }
    check("c26-inherited-endpoints-exact-and-sole-terminal11-disposal") {
        let env = ["EASYNET_C26_REG":"20","EASYNET_C26_TERMINAL":"21","EASYNET_C26_ACK":"22"]
        var inspected: [Int32] = []; let endpoints = try C26Channels.inherited(action:"supervisor-death",environment:env,inspect:{inspected.append($0); return true},nonblocking:{_ in},closeFD:{_ in 0})
        let resource = OwnedResources(); var closes: [Int32] = []; resource.own("terminal11") {closes.append(11); return 0}
        resource.dispose("terminal11"); resource.dispose("terminal11"); _ = resource.finish(); _ = endpoints?.resources.finish()
        return endpoints?.terminal == 21 && endpoints?.terminalMappings.first?.1 == 11 && C26Channels.engineMappings.map{$0.1} == [1,2] &&
            !C26Channels.engineMappings.contains(where:{$0.0 == 11 || $0.1 == 11}) && inspected == [20,21,22] && closes == [11] && resource.proof.proved &&
            refuses{_ = try C26Channels.inherited(action:"other",environment:env,inspect:{_ in true},nonblocking:{_ in},closeFD:{_ in 0})} &&
            refuses{_ = try C26Channels.inherited(action:"supervisor-death",environment:[:],inspect:{_ in true},nonblocking:{_ in},closeFD:{_ in 0})} &&
            refuses{_ = try C26Channels.inherited(action:"supervisor-death",environment:env,inspect:{_ in false},nonblocking:{_ in},closeFD:{_ in 0})}
    }
    check("c26-native-absence-exact-ESRCH-clock-separation") {
        var clock = 0.1; let birth = registration.owners["H"]!.birth
        let observations = try c26NativeAbsence(birth,until:1,clock:{clock},idle:{_ in clock += 0.011},observe:{_ in (0,ESRCH,-1,ESRCH)})
        return observations.count == 2 && refuses{_ = try c26NativeAbsence(birth,until:1,clock:{0.1},idle:{_ in},observe:{_ in (0,ESRCH,-1,ESRCH)})}
    }
    let badSamples: [(Int32,Int32,Int32,Int32)] = [(1,0,-1,ESRCH),(Int32(MemoryLayout<proc_bsdinfo>.size),0,-1,ESRCH),(0,EPERM,-1,ESRCH),(0,ESRCH,114,0),(0,ESRCH,-1,EIO)]
    for bad in badSamples {
        check("c26-native-present-changed-short-error-\(bad.0)-\(bad.1)-\(bad.2)-\(bad.3)") {
            var clock = 0.1; return refuses{_ = try c26NativeAbsence(registration.owners["H"]!.birth,until:1,clock:{clock},idle:{_ in clock += 0.011},observe:{_ in bad})}
        }
    }
    check("c26-reader-deadline-and-partial-owner-resource-fault") {
        var reader = C26Reader(); let resource = OwnedResources(); var closes = 0
        resource.own("terminal11") {closes += 1; return -1}; resource.dispose("terminal11"); resource.dispose("terminal11")
        return refuses{_ = try reader.read(6,until:1,check:{_ in throw GuardianFault.timeout},readCall:{_ in (0,0,Data())})} && closes == 1 && !resource.proof.proved
    }
    check("c26-acquired-endpoint-partial-setup-close-once-proof") {
        let env = ["EASYNET_C26_REG":"20","EASYNET_C26_TERMINAL":"21","EASYNET_C26_ACK":"22"]
        for fail in [Int32(20),21,22] {
            var closes: [Int32] = []
            do {
                _ = try C26Channels.inherited(action:"supervisor-death",environment:env,inspect:{_ in true},
                    nonblocking:{fd in if fd == fail { throw GuardianFault.reapUnproved }},closeFD:{closes.append($0); return $0 == 21 ? -1 : 0})
                return false
            } catch let failure as ResourceFailure {
                guard closes.sorted() == [20,21,22], failure.proof.results.count == 3, !failure.proof.proved else { return false }
            } catch { return false }
        }
        var sets = 0
        return refuses{try c26Nonblocking(6,get:{_ in -1},set:{_,_ in sets += 1; return 0})} && sets == 0 &&
            refuses{try c26Nonblocking(6,get:{_ in 0},set:{_,_ in sets += 1; return -1})} && sets == 1
    }
    check("c26-production-release-seam-exact-ack-native-check-SIGCONT") {
        let bytes = try registration.data(); let s = owners["S"]!.birth; let g = owners["G"]!.birth; let e = owners["E"]!.birth
        for fault in 0..<9 {
            var gate = C26Release(); var reader = C26Reader(); var signals = 0; var observations = 0
            if fault == 1 { _ = try reader.feed(Data(bytes.prefix(10))) }
            if fault == 2 { _ = try reader.feed(Data(),eof:true) }
            var changed = registration; if fault == 3 { changed.owners["E"] = owners["H"] }
            if fault == 7 { changed = C26Frame(v:1,run:run,generation:2,kind:"registered",owners:owners) }
            let ack = fault == 8 ? Data() : (fault == 3 || fault == 7 ? try changed.data() : bytes)
            let attempt = {
                _ = try gate.accept(ack,reader:reader,run:run,generation:1,supervisor:s,guardian:g,engine:e,
                    setup:{if fault == 4 { throw GuardianFault.reapUnproved }},
                    observe:{birth in observations += 1
                        if fault == 5 && birth.pid == 114 { return e }
                        if fault == 6 { throw GuardianFault.identity }; return birth},
                    release:{signals += 1})
            }
            if fault == 0 {
                try attempt(); guard signals == 1, observations == 5, gate.released, gate.handshake.acknowledged else { return false }
                guard refuses(attempt), signals == 1 else { return false }
            } else { guard refuses(attempt), signals == 0, !gate.released else { return false } }
        }
        return true
    }
    return ["schema":1,"result":failed.isEmpty ? "passed" : "failed","tests":count,"failed_cases":failed,"runtimeEligible":false]
}
