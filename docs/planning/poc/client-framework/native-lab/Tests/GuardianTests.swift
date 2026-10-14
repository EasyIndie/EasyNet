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

// Read-only injected model. Every adapter call is replaced; no nominal kernel proof.
private enum NativeFixtureInjectedError: Error { case close, read }
private final class NativeFixtureInjectedIO {
    let root: String; let context: NativeFixtureContext; let generation: Int
    var bytes: [String:Data] = [:]; var metadata: [String:NativeFixtureObserved] = [:]
    var handles: [Int32:String] = [:]; var offsets: [Int32:Int] = [:]; var opened: [Int32] = []; var closed: [Int32] = []
    var effects = 0; var time = 100.0; var owner: uid_t = 7; var faults: Set<String> = []; var stats: [String:Int] = [:]
    var reads = 0; var lastFailure: NativeFixtureFailure?; var events: [String] = []
    static func observed(inode: UInt64, uid: uid_t, mode: UInt32, size: Int, links: UInt64 = 1) -> NativeFixtureObserved {
        var st = stat(); st.st_dev = 1; st.st_ino = inode; st.st_uid = uid; st.st_mode = mode_t(mode); st.st_size = Int64(size)
        st.st_mtimespec.tv_sec = 10; st.st_mtimespec.tv_nsec = 1; st.st_ctimespec.tv_sec = 11; st.st_ctimespec.tv_nsec = 2
        return NativeFixtureObserved(identity:FileIdentity(st),links:links)
    }
    init(index: Int = 0, generation: Int = 1, rootPackage: String? = nil) throws {
        let package = String(repeating:"a",count:32); let token = try nativeFixtureCaseToken(package,index)
        self.generation = generation; root = "/private/tmp/easynet-qb-guardian-"+(rootPackage ?? package)
        var history: [String] = []
        for i in guardianCases.indices { let t = try nativeFixtureCaseToken(package,i); for g in 1...3 { history.append(try nativeFixtureNonce(t,g)) } }
        context = NativeFixtureContext(package:package,index:index,name:guardianCases[index].name,token:token,
            nonces:try (1...3).map{try nativeFixtureNonce(token,$0)},consumed:Array(history.prefix(index*3+generation-1)))
        for (i,path) in ["/","/private","/private/tmp",root,root+"/config"].enumerated() {
            metadata[path] = Self.observed(inode:UInt64(i+1),uid:i < 3 ? 0 : 7,mode:UInt32(S_IFDIR) | (i < 3 ? 0o755 : 0o700),size:0,links:2)
        }
        set("case.json",context.data)
        set("fixture.json",Data("{\"echo_port\":18081,\"nonce\":\"\(context.nonces[generation-1])\",\"socks_port\":18080,\"version\":1}\n".utf8))
    }
    var argv: [String] { ["supervisor",root,context.token,String(generation),String(context.index),"115"] }
    func set(_ slot: String, _ data: Data) {
        let path = root+"/config/"+slot; bytes[path] = data
        metadata[path] = Self.observed(inode:slot == "case.json" ? 10 : 11,uid:7,mode:UInt32(S_IFREG) | 0o600,size:data.count)
    }
    func change(_ slot: String, _ transform: (String) -> String) {
        set(slot,Data(transform(String(decoding:bytes[root+"/config/"+slot]!,as:UTF8.self)).utf8))
    }
    func api() -> NativeFixtureReadAPI {
        var api = NativeFixtureReadAPI()
        api.clock = { self.events.append("clock"); return self.time }
        api.uid = { self.events.append("uid"); return self.owner }
        api.lstatCall = { path in
            self.events.append("lstat"); self.stats[path,default:0] += 1
            guard !self.faults.contains("missing") || !path.hasSuffix("case.json"), let value = self.metadata[path] else {
                throw NativeFixtureIOFailure(operation:"lstat",number:ENOENT)
            }
            let drift = self.faults.contains("ancestor") && path == self.root && self.stats[path]! >= 2 ||
                        self.faults.contains("mixed") && path.hasSuffix("case.json") && self.stats[path]! >= 3
            if drift { let i = value.identity; return Self.observed(inode:i.ino+1,uid:i.uid,mode:i.mode,size:Int(i.size),links:value.links) }; return value
        }
        api.openCall = { path,flags in
            self.events.append("open")
            guard flags == O_RDONLY | O_NOFOLLOW | O_NONBLOCK else { throw GuardianFault.identity }
            if self.faults.contains("open") && path.hasSuffix("fixture.json") { return (-1,EACCES) }
            let fd = Int32(30+self.opened.count); self.handles[fd] = path; self.offsets[fd] = 0; self.opened.append(fd); return (fd,0)
        }
        api.fstatCall = { fd in
            self.events.append("fstat")
            if self.faults.contains("fstat") && fd == 31 { throw NativeFixtureIOFailure(operation:"fstat",number:EIO) }
            guard let path = self.handles[fd], let value = self.metadata[path] else { throw GuardianFault.identity }; return value
        }
        api.readCall = { fd,cap in
            self.events.append("read"); self.reads += 1
            if self.faults.contains("timeout") { self.time += 1; return (-1,EINTR,Data()) }
            if self.faults.contains("eintr") && self.reads == 1 { return (-1,EINTR,Data()) }
            if self.faults.contains("read") && fd == 31 { throw NativeFixtureInjectedError.read }
            if self.faults.contains("early-eof") { return (0,0,Data()) }
            if self.faults.contains("overflow") { let data = Data(repeating:65,count:cap+1); return (data.count,0,data) }
            guard let path = self.handles[fd], let data = self.bytes[path] else { throw GuardianFault.identity }
            let at = self.offsets[fd]!; let count = min(self.faults.contains("short") ? 3 : cap,data.count-at)
            self.offsets[fd] = at+count; return (count,0,Data(data[at..<at+count]))
        }
        api.closeCall = { fd in
            self.events.append("close"); self.closed.append(fd)
            guard self.handles.removeValue(forKey:fd) != nil else { return (-1,EBADF) }
            if self.faults.contains("ordinary-close") { throw NativeFixtureInjectedError.close }
            if self.faults.contains("close") { return (-1,EBADF) }
            if self.faults.contains("late-close") { self.time = 116 }; return (0,0)
        }
        return api
    }
    func admit(_ args: [String]? = nil) throws -> NativeFixtureInput {
        try nativeFixtureAdmission(args ?? argv,api:api()) { input in
            guard self.handles.isEmpty, self.closed.count == 2, input.observed.proof.proved,
                  !input.runtimeEligible, !input.producerQualified else { throw GuardianFault.cleanup }
            self.events.append("effect"); self.effects += 1
        }
    }
    func refuses(_ args: [String]? = nil) -> Bool {
        do { _ = try admit(args); return false }
        catch let error as NativeFixtureFailure { lastFailure = error }
        catch {}
        return effects == 0 && handles.isEmpty && Set(closed).count == closed.count && closed.sorted() == opened.sorted()
    }
}
func nativeFixtureInjectedTests() -> [String:Any] {
    var failed: [String] = []; var count = 0
    func check(_ name: String, _ body: () throws -> Bool) { count += 1; do { if try !body() { failed.append(name) } } catch { failed.append(name) } }
    let package = String(repeating:"a",count:32)
    check("canonical-g1") { let m = try NativeFixtureInjectedIO(); let input = try m.admit(); return m.effects == 1 && input.context.data == m.context.data && input.contextHash == sha(m.context.data) }
    check("canonical-g2") { let m = try NativeFixtureInjectedIO(generation:2); let input = try m.admit(); return input.fixture.nonce == "4983a4bd52f2871389806b3d3eb1bdf0" && input.context.consumed.count == 1 }
    check("canonical-last-g3") { let m = try NativeFixtureInjectedIO(index:69,generation:3); let input = try m.admit(); return input.context.consumed.count == 209 && input.fixture.nonce == "42d517fe1b5da409b0dc958991e26346" }
    check("token-vectors") {
        guard try nativeFixtureCaseToken(package,0) == "fe201e50146099c0bcf8467ee0e6a3be", try nativeFixtureCaseToken(package,69) == "9c27222e260380bf21fabb42cd513293",
              try nativeFixtureNonce("fe201e50146099c0bcf8467ee0e6a3be",1) == "6ac9034eb9da502420e2664da34912fb" else { return false }
        var tokens: Set<String> = []; var nonces: Set<String> = []
        for i in guardianCases.indices { let t = try nativeFixtureCaseToken(package,i); tokens.insert(t)
            for g in 1...3 { let m = try NativeFixtureInjectedIO(index:i,generation:g); let parsed = try NativeFixtureContext.parse(m.context.data,index:i,generation:g,token:t)
                guard parsed.consumed.count == i*3+g-1 else { return false }; nonces.insert(try nativeFixtureNonce(t,g)) }
        }; return tokens.count == 70 && nonces.count == 210
    }
    check("wrong-package-root") { let m = try NativeFixtureInjectedIO(rootPackage:String(repeating:"b",count:32)); return m.refuses() && m.closed.count == 2 }
    check("wrong-case-token") { let m = try NativeFixtureInjectedIO(); var args = m.argv; args[2] = String(repeating:"b",count:32); return m.refuses(args) && m.closed.count == 2 }
    check("wrong-index-name") { let m = try NativeFixtureInjectedIO(); m.change("case.json"){$0.replacingOccurrences(of:"owned-read",with:"owned-write")}; return m.refuses() }
    check("wrong-active-generation") { let m = try NativeFixtureInjectedIO(); var args = m.argv; args[3] = "2"; return m.refuses(args) }
    check("wrong-active-nonce") { let m = try NativeFixtureInjectedIO(generation:2); m.change("fixture.json"){$0.replacingOccurrences(of:m.context.nonces[1],with:m.context.nonces[0])}; return m.refuses() }
    check("wrong-ledger-prefix") { let m = try NativeFixtureInjectedIO(generation:2); m.change("case.json"){$0.replacingOccurrences(of:m.context.consumed[0],with:String(repeating:"b",count:32))}; return m.refuses() }
    check("duplicate-ledger") { let m = try NativeFixtureInjectedIO(generation:3); m.change("case.json"){$0.replacingOccurrences(of:m.context.consumed[1],with:m.context.consumed[0])}; return m.refuses() }
    check("active-already-consumed") { let m = try NativeFixtureInjectedIO(); m.change("case.json"){$0.replacingOccurrences(of:"\"consumedNonces\":[]",with:"\"consumedNonces\":[\"\(m.context.nonces[0])\"]")}; return m.refuses() }
    check("context-numeric-types") {
        for value in ["true","false","null","1.0","1e0","+1","01","-1"] {
            let m = try NativeFixtureInjectedIO(); m.change("case.json"){$0.replacingOccurrences(of:"\"schema\":1",with:"\"schema\":\(value)")}; if !m.refuses() { return false }
        }; return true
    }
    check("context-duplicate-unknown-fields") {
        for extra in ["\"schema\":1,","\"unknown\":1,"] { let m = try NativeFixtureInjectedIO(); m.change("case.json"){"{"+extra+String($0.dropFirst())}; if !m.refuses() { return false } }; return true
    }
    check("noncanonical-context") {
        for fault in 0..<6 { let m = try NativeFixtureInjectedIO(); m.change("case.json") { text in
            switch fault { case 0: return text.replacingOccurrences(of:":",with:": "); case 1: return text+"\n"
            case 2: return text.replacingOccurrences(of:"owned-read",with:"owned\\u002dread"); case 3: return text.replacingOccurrences(of:"owned-read",with:"é")
            case 4: return String(text.dropLast()); default: return " "+text }
        }; if !m.refuses() { return false } }; return true
    }
    check("fixture-schema-ports") {
        for pair in [("\"version\":1","\"version\":true"),("18081","18080"),("18081","65535"),("18080","1023"),("18080","18080.0")] {
            let m = try NativeFixtureInjectedIO(); m.change("fixture.json"){$0.replacingOccurrences(of:pair.0,with:pair.1)}; if !m.refuses() { return false }
        }; return true
    }
    check("fixture-noncanonical-nonce") {
        for fault in 0..<4 { let m = try NativeFixtureInjectedIO(); m.change("fixture.json") { text in
            if fault == 0 { return text.replacingOccurrences(of:m.context.nonces[0],with:String(repeating:"b",count:32)) }
            if fault == 1 { return text.replacingOccurrences(of:":",with:": ") }
            if fault == 2 { return text.replacingOccurrences(of:"\"version\":1",with:"\"version\":1,\"version\":1") }; return text+"x"
        }; if !m.refuses() { return false } }; return true
    }
    check("missing-slot") { let m = try NativeFixtureInjectedIO(); m.faults = ["missing"]; return m.refuses() && m.opened.isEmpty }
    check("file-mode-owner-link") {
        for fault in 0..<4 { let m = try NativeFixtureInjectedIO(); let path = m.root+"/config/case.json"; let old = m.metadata[path]!.identity
            m.metadata[path] = NativeFixtureInjectedIO.observed(inode:old.ino,uid:fault == 1 ? 8 : 7,
                mode:UInt32(fault == 2 ? S_IFLNK : S_IFREG) | (fault == 0 ? 0o644 : 0o600),size:Int(old.size),links:fault == 3 ? 2 : 1)
            if !m.refuses() || !m.opened.isEmpty { return false }
        }; return true
    }
    check("ancestor-identity-drift") { let m = try NativeFixtureInjectedIO(); m.faults = ["ancestor"]; return m.refuses() && m.closed.count == 2 }
    check("partial-read-and-EINTR") { let m = try NativeFixtureInjectedIO(); m.faults = ["short","eintr"]; let input = try m.admit(); return input.observed.context == m.context.data && m.reads > 10 && m.closed.count == 2 }
    check("open-fstat-read-failures-close-once") {
        for fault in ["open","fstat","read","early-eof","overflow","timeout","late-close"] {
            let m = try NativeFixtureInjectedIO(); m.faults = [fault]; guard m.refuses(), let e = m.lastFailure, e.proof.results.count == m.opened.count, e.closes.count == m.closed.count else { return false }
        }; return true
    }
    check("close-failure-refuses-continuation") {
        for fault in ["close","ordinary-close"] { let m = try NativeFixtureInjectedIO(); m.faults = [fault]
            guard m.refuses(), m.closed.count == 2, let error = m.lastFailure, !error.proof.proved, error.closes.count == 2 else { return false }
        }
        let m = try NativeFixtureInjectedIO(); m.faults = ["read","ordinary-close"]
        return m.refuses() && m.lastFailure?.stage.hasPrefix("read:") == true && m.lastFailure?.proof.proved == false && m.closed.count == 2
    }
    check("mixed-epoch-drift") { let m = try NativeFixtureInjectedIO(); m.faults = ["mixed"]; return m.refuses() && m.closed.count == 2 }
    check("production-admission-effect-order") { let m = try NativeFixtureInjectedIO(); _ = try m.admit(); return Array(m.events.suffix(2)) == ["clock","effect"] && m.events.filter{$0 == "close"}.count == 2 && m.effects == 1 }
    check("exact-native-read-rules") {
        let m = try NativeFixtureInjectedIO(); let named = try nativeFixtureReadRules(m.root)
        return named.reads == [m.root+"/config/case.json",m.root+"/config/fixture.json"] && named.metadata == [m.root,m.root+"/config"] &&
            named.text == "(allow file-read* (literal \"\(m.root)/config/case.json\") (literal \"\(m.root)/config/fixture.json\"))\n(allow file-read-metadata (literal \"\(m.root)\") (literal \"\(m.root)/config\"))\n"
    }
    check("engine-profile-unchanged") {
        let m = try NativeFixtureInjectedIO(); let fixture = try m.context.fixture(m.bytes[m.root+"/config/fixture.json"]!,generation:1)
        let paths = Paths(root:m.root,selfPath:m.root+"/bin/guardian"); let engine = try Profile.make(role:.guardian,engine:true,paths:paths,fixture:fixture)
        let expected = "(version 1)\n(deny default)\n(allow file-read* (literal (param \"SELF\")) (literal (param \"CONFIG\")) (literal \"/dev/null\") (subpath \"/usr/lib\") (subpath \"/System/Library/Frameworks\"))\n(allow file-read-metadata (literal \"/\") (literal \"/private\") (literal \"/private/tmp\"))\n(allow file-read* file-write* (subpath (param \"WORK\")))\n(allow network-bind (local ip (param \"BIND\")))\n(allow network-inbound (local ip (param \"BIND\")))\n(allow network-outbound (remote ip (param \"CONNECT\")))\n(allow process-exec (literal (param \"SELF\")))\n"
        return engine.data == Data(expected.utf8) && engine.allowedReads == [paths.engine,paths.config,"/dev/null","/usr/lib","/System/Library/Frameworks"] && engine.parameters == ["SELF="+paths.engine,"CONFIG="+paths.config,"WORK="+paths.ework,"BIND=127.0.0.1:18080","CONNECT=127.0.0.1:18081"]
    }
    check("helper-profile-literals") {
        let m = try NativeFixtureInjectedIO(); let fixture = try m.context.fixture(m.bytes[m.root+"/config/fixture.json"]!,generation:1)
        let paths = Paths(root:m.root,selfPath:m.root+"/bin/guardian"); let helper = try nativeFixtureHelperProfile(paths:paths,fixture:fixture)
        let named = try nativeFixtureReadRules(m.root); let engine = try Profile.make(role:.guardian,engine:true,paths:paths,fixture:fixture)
        guard helper.data == engine.data+Data(named.text.utf8), helper.allowedReads == [paths.selfPath]+Array(engine.allowedReads.dropFirst())+named.reads else { return false }
        for role in [Role.guardian,.hostShim,.echo,.controlHelper] {
            let profile = try Profile.make(role:role,paths:paths,fixture:fixture)
            guard named.reads.allSatisfy({profile.allowedReads.contains($0)}), String(decoding:profile.data,as:UTF8.self).contains(named.text) else { return false }
        }; return true
    }
    check("fresh-epoch-restart-refusal") {
        var effects = 0
        for action in ["restart","crash-restart"] { do { try nativeFixtureFreshEpoch(action){effects += 1}; return false } catch GuardianFault.reapUnproved {} catch { return false } }
        try nativeFixtureFreshEpoch("cycle"){effects += 1}; return effects == 1
    }
    check("invocation-uid-clock-bounds") {
        for (field,value) in [(0,"unknown"),(3,"01"),(3,"+1"),(3," 1"),(4,"00"),(4,"70"),(5,"nan"),(5,"116"),(5,"100")] {
            let m = try NativeFixtureInjectedIO(); var args = m.argv; args[field] = value; if !m.refuses(args) || !m.opened.isEmpty { return false }
        }
        let uid = try NativeFixtureInjectedIO(); uid.owner = 8; guard uid.refuses(), uid.opened.isEmpty else { return false }
        let clock = try NativeFixtureInjectedIO(); clock.time = .nan; return clock.refuses() && clock.opened.isEmpty
    }
    check("old-prepare-refused") {
        let m = try NativeFixtureInjectedIO(); guard m.refuses(["--prepare",m.root,package]), m.events.isEmpty else { return false }
        let valid = try NativeFixtureInjectedIO(); var args = valid.argv; args[0] = "--prepare"; let input = try valid.admit(args)
        return input.invocation.prepare && valid.effects == 1
    }
    return ["schema":1,"result":failed.isEmpty ? "passed" : "failed","tests":count,"failed_cases":failed,"runtimeEligible":false,"producerQualified":false]
}

// Normal SOURCE fault suite. No kernel/process behavior is qualified by these injected calls.
final class NormalInjectedWaitKernel: KernelAPI {
    let base = InjectedKernel(); let status: Int32
    init(status: Int32) { self.status = status; base.term = true }
    func readReapPolicy() throws -> Bool { try base.readReapPolicy() }
    func clock() -> Double { base.clock() }
    func idle(until end: Double) throws { try base.idle(until:end) }
    func birth(_ pid: pid_t) throws -> Birth { try base.birth(pid) }
    func group(_ group: pid_t) throws -> [pid_t] { try base.group(group) }
    func originalAbsent(_ birth: Birth) throws -> Bool { try base.originalAbsent(birth) }
    func terminal(_ pid: pid_t, until end: Double) throws -> Bool { try base.terminal(pid,until:end) }
    func signal(_ pid: pid_t, _ value: Int32) throws { try base.signal(pid,value) }
    func reap(_ pid: pid_t, until end: Double) throws -> Int32 { _ = try base.reap(pid,until:end); return status }
}
struct NormalInjectedOwnerFixture {
    let input: NativeFixtureInput; let s: Birth; let g: Birth; let e: Birth; let terminal: NormalTerminal
    init(action: String = "cycle", generation: Int = 1) throws {
        let index = guardianCases.firstIndex(where:{$0.action == action})!
        let io = try NativeFixtureInjectedIO(index:index,generation:generation); input = try io.admit()
        s = Birth(pid:111,parent:101,uid:7,group:111,session:111,seconds:10,micros:1,status:1)
        g = Birth(pid:121,parent:111,uid:7,group:121,session:111,seconds:11,micros:1,status:1)
        e = Birth(pid:131,parent:121,uid:7,group:121,session:111,seconds:12,micros:1,status:1)
        let later = Birth(pid:g.pid,parent:g.parent,uid:g.uid,group:g.group,session:g.session,seconds:g.seconds,micros:g.micros,status:9)
        let output = NormalDrain(fds:[9,10],eof:[9,10],bytes:[0,0],closes:[NormalClose(fd:9,rc:0,errno:0),NormalClose(fd:10,rc:0,errno:0)])
        let inherited: [NormalClose] = [7,8,3,4,6].map{NormalClose(fd:Int32($0),rc:0,errno:0)}
        let engine = action == "cancel-before" ? nil : NormalEngine(birth:e,wait:NormalWait(kind:"direct_wait",pid:e.pid,status:0),drain:output,writers:Array(inherited.prefix(2)),resources:[NormalResource(kind:"spawn-actions",rc:0)])
        terminal = NormalTerminal(v:1,kind:"normal-terminal",run:input.context.token,generation:generation,guardian:later,engine:engine,error:"none",inherited:inherited,output:output)
    }
    func changedG(_ field: String) -> Birth {
        Birth(pid:g.pid+(field == "pid" ? 1 : 0),parent:g.parent+(field == "parent" ? 1 : 0),uid:g.uid+(field == "uid" ? 1 : 0),
            group:g.group+(field == "group" ? 1 : 0),session:g.session+(field == "session" ? 1 : 0),seconds:g.seconds+(field == "seconds" ? 1 : 0),micros:g.micros+(field == "micros" ? 1 : 0),status:g.status)
    }
    func closed(_ role: String, _ birth: Birth, fds: [Int32], eof: Bool = true, closeFault: Bool = false) throws -> (DirectOwner,Drainer) {
        let owner = DirectOwner(pid:birth.pid,parent:birth.parent,policyWitness:true); owner.registered = birth
        owner.resources.results = [ResourceResult(kind:"spawn-actions",result:0)]
        var output = try Drainer(fds,prepare:{_ in true},closeFD:{_ in closeFault ? -1 : 0},readCall:{_,_ in eof ? (0,0,Data()) : (-1,EAGAIN,Data())})
        try output.tick(); output.closeAll()
        let api = InjectedKernel(); api.term = true; var held = HeldChild(birth:birth,owner:owner); _ = try held.reap(api,until:115)
        return (owner,output)
    }
    func collector(action: String? = nil, missing: String? = nil, fdFault: Bool = false, rawWait: Bool = false) throws -> (NormalOwnerCollector,[NormalClose]) {
        let c = try NormalOwnerCollector(input:input,supervisor:s,engineMode:guardianCases[input.context.index].engine)
        let modes: [(String,Birth,[Int32])] = guardianCases[input.context.index].engine ?
            [("G",g,[20,21]),("H",Birth(pid:122,parent:111,uid:7,group:111,session:111,seconds:11,micros:2,status:1),[22,23]),("echo",Birth(pid:123,parent:111,uid:7,group:111,session:111,seconds:11,micros:3,status:1),[24,25])] : [("helper",Birth(pid:121,parent:111,uid:7,group:111,session:111,seconds:11,micros:1,status:1),[20,21])]
        var resources: [NormalClose] = []
        for (role,birth,fds) in modes where role != missing {
            let (owner,output) = try closed(role,birth,fds:fds,closeFault:fdFault)
            c.retain(role,owner); if rawWait { owner.normalWait = nil }
            do { try c.closeChild(role,output) } catch { c.block("injected-child-closure") }; resources += output.normalCloses
        }
        if guardianCases[input.context.index].engine && missing != "G" {
            if terminal.engine != nil { try c.registerEngine(e) }
            if action != "guardian-kill" { try c.accept(terminal) }
        }
        return (c,resources)
    }
    var work: CaseRecord { var value = CaseRecord(row:guardianCases[input.context.index].row,name:input.context.name,run:input.context.token,generation:input.invocation.generation); value.result = "passed"; value.error = "none"; return value }
}
func normalOwnerInjectedTests() -> [String:Any] {
    var count = 0; var failed: [String] = []
    func check(_ name: String, _ body: () throws -> Bool) { count += 1; do { if try !body() { failed.append(name) } } catch { failed.append(name) } }
    func refuses(_ body: () throws -> Void) -> Bool { do { try body(); return false } catch { return true } }
    check("direct-shared-assembler") {
        let f = try NormalInjectedOwnerFixture(); let (c,r) = try f.collector(); let value = try c.seal(resources:r,work:f.work)
        try value.validate(input:f.input,supervisor:f.s,engineMode:true)
        guard let g = value.children.first(where:{$0.role == "G"}), let terminal = value.terminal else { return false }
        return value.outcome == "passed" && g.birth == f.g && g.wait.pid == f.g.pid && terminal.guardian.status != g.birth.status && value.registeredEngine == f.e
    }
    check("cancel-before-shared-assembler") { let f = try NormalInjectedOwnerFixture(action:"cancel-before"); let (c,r) = try f.collector(); let value = try c.seal(resources:r,work:f.work); return value.outcome == "passed" && value.terminal?.engine == nil && value.registeredEngine == nil && value.engine == nil }
    check("helper-shared-assembler") { let f = try NormalInjectedOwnerFixture(action:"read-owned"); let (c,r) = try f.collector(); let value = try c.seal(resources:r,work:f.work); return value.outcome == "passed" && value.children.count == 1 && value.terminal == nil && value.registeredEngine == nil }
    check("recognizer-string-256") { let raw = Data(("\""+String(repeating:"a",count:256)+"\"\n").utf8); try NormalRecognizer.recognize(raw,maximum:16384); return true }
    check("recognizer-string-257-refused") { let raw = Data(("\""+String(repeating:"a",count:257)+"\"\n").utf8); return refuses { try NormalRecognizer.recognize(raw,maximum:16384) } }
    check("terminal-canonical-roundtrip") { let f = try NormalInjectedOwnerFixture(); let data = try normalData(f.terminal,maximum:8192); let value = try normalDecode(NormalTerminal.self,data,maximum:8192); try value.validate(run:f.input.context.token,generation:1,guardian:f.g,registeredEngine:f.e); return true }
    for field in ["pid","parent","uid","group","session","seconds","micros"] {
        check("stable-G-mismatch-"+field) { let f = try NormalInjectedOwnerFixture(); return refuses { try f.terminal.validate(run:f.input.context.token,generation:1,guardian:f.changedG(field),registeredEngine:f.e) } }
    }
    for literal in ["true","-1","4294967296","1.0"] {
        check("strict-status-"+literal) { let f = try NormalInjectedOwnerFixture(); let data = try normalData(f.terminal,maximum:8192); let text = String(decoding:data,as:UTF8.self).replacingOccurrences(of:"\"status\":9",with:"\"status\":\(literal)"); return refuses { _ = try normalDecode(NormalTerminal.self,Data(text.utf8),maximum:8192) } }
    }
    check("missing-owner-blocks") { let f = try NormalInjectedOwnerFixture(); let (c,r) = try f.collector(missing:"H"); return try c.seal(resources:r,work:f.work).outcome == "blocked" }
    check("partial-PID-no-registration-blocks") {
        let f = try NormalInjectedOwnerFixture(); let c = try NormalOwnerCollector(input:f.input,supervisor:f.s,engineMode:true)
        c.retain("G",DirectOwner(pid:121,parent:111,policyWitness:true)); return try c.seal(resources:[NormalClose(fd:20,rc:0,errno:0)],work:f.work).outcome == "blocked"
    }
    check("copied-wait-dictionary-not-owner") { let f = try NormalInjectedOwnerFixture(); let (c,r) = try f.collector(rawWait:true); return try c.seal(resources:r,work:f.work).outcome == "blocked" }
    check("partial-drainer-acquisition-blocks") {
        let f = try NormalInjectedOwnerFixture(); let c = try NormalOwnerCollector(input:f.input,supervisor:f.s,engineMode:true)
        let owner = DirectOwner(pid:121,parent:111,policyWitness:true); c.retain("G",owner); owner.fdUnproved = true
        var closes: [Int32] = []; var failure: ResourceFailure?
        do { _ = try Drainer([20,21],prepare:{_ in false},closeFD:{fd in closes.append(fd); return fd == 20 ? -1 : 0}) }
        catch let error as ResourceFailure { failure = error }
        let value = try c.seal(resources:[],work:f.work)
        return value.outcome == "blocked" && owner.held && owner.normalWait == nil && Set(closes) == Set([20,21]) && closes.count == 2 && failure?.proof.proved == false
    }
    check("actual-close-failure-blocks") { let f = try NormalInjectedOwnerFixture(); let (c,r) = try f.collector(fdFault:true); return try c.seal(resources:r,work:f.work).outcome == "blocked" }
    check("auxiliary-close-failure-blocks") { let f = try NormalInjectedOwnerFixture(); let (c,r) = try f.collector(); return try c.seal(resources:r+[NormalClose(fd:99,rc:-1,errno:EBADF)],work:f.work).outcome == "blocked" }
    check("empty-auxiliary-not-proof") { let f = try NormalInjectedOwnerFixture(); let (c,_) = try f.collector(); return try c.seal(resources:[],work:f.work).outcome == "blocked" }
    check("workload-error-blocks") { let f = try NormalInjectedOwnerFixture(); let (c,r) = try f.collector(); var work = f.work; work.error = "denial"; return try c.seal(resources:r,work:work).outcome == "blocked" }
    check("duplicate-collector-publication-refused") { let f = try NormalInjectedOwnerFixture(); let (c,r) = try f.collector(); _ = try c.seal(resources:r,work:f.work); return refuses { _ = try c.seal(resources:r,work:f.work) } }
    check("reader-status-terminal-EOF") {
        let f = try NormalInjectedOwnerFixture(); let state = Status(v:1,run:f.input.context.token,generation:1,state:"starting",error:"none",birth:f.e,reapOwner:"unproved",bytes:[0,0],drained:false,exit:nil)
        var reader = NormalStatusReader(); try reader.feed(normalData(state,maximum:512)); try reader.feed(normalData(f.terminal,maximum:8192)); try reader.feed(Data(),eof:true); return reader.ended && reader.terminal?.guardian.status == 9
    }
    check("reader-duplicate-terminal-refused") { let f = try NormalInjectedOwnerFixture(); let frame = try normalData(f.terminal,maximum:8192); var reader = NormalStatusReader(); try reader.feed(frame); return refuses { try reader.feed(frame) } }
    check("reader-truncated-refused") { let f = try NormalInjectedOwnerFixture(); let frame = try normalData(f.terminal,maximum:8192); var reader = NormalStatusReader(); return refuses { try reader.feed(Data(frame.dropLast()),eof:true) } }
    check("reader-post-terminal-status-refused") { let f = try NormalInjectedOwnerFixture(); var reader = NormalStatusReader(); try reader.feed(normalData(f.terminal,maximum:8192)); return refuses { try reader.feed(Data("{}\n".utf8)) } }
    check("reader-missing-terminal-EOF-refused") { var reader = NormalStatusReader(); return refuses { try reader.feed(Data(),eof:true) } }
    check("duplicate-json-key-refused") { let f = try NormalInjectedOwnerFixture(); let data = try normalData(f.terminal,maximum:8192); let text = String(decoding:data,as:UTF8.self).replacingOccurrences(of:"\"v\":1",with:"\"v\":1,\"v\":1"); return refuses { _ = try normalDecode(NormalTerminal.self,Data(text.utf8),maximum:8192) } }
    check("terminal-send-close-order") {
        let f = try NormalInjectedOwnerFixture(); var events: [String] = []
        _ = try normalGSeal(f.terminal,send:{_ in events.append("send")},close:{events.append("close5"); return NormalClose(fd:5,rc:0,errno:0)})
        return events == ["send","close5"]
    }
    check("terminal-send-failure-no-close-seal") { let f = try NormalInjectedOwnerFixture(); var closed = false; let blocked = refuses { _ = try normalGSeal(f.terminal,send:{_ in throw GuardianFault.cleanup},close:{closed = true; return NormalClose(fd:5,rc:0,errno:0)}) }; return blocked && !closed }
    check("terminal-close5-failure-no-seal") { let f = try NormalInjectedOwnerFixture(); return refuses { _ = try normalGSeal(f.terminal,send:{_ in },close:{NormalClose(fd:5,rc:-1,errno:EBADF)}) } }
    check("output-injected-read-no-EOF") { let f = try NormalInjectedOwnerFixture(); let (owner,out) = try f.closed("G",f.g,fds:[20,21],eof:false); return refuses { _ = try normalDirect("G",owner:owner,output:out) } }
    check("actual-wait-retains-original-birth") { let f = try NormalInjectedOwnerFixture(); let (owner,out) = try f.closed("G",f.g,fds:[20,21]); let proof = try normalDirect("G",owner:owner,output:out); return proof.birth == f.g && owner.registered == f.g && owner.normalWait?.pid == f.g.pid && !owner.held }
    check("original-E-no-terminal-overwrite") { let f = try NormalInjectedOwnerFixture(); let (c,_) = try f.collector(); let changed = Birth(pid:f.e.pid,parent:f.e.parent,uid:f.e.uid,group:f.e.group,session:f.e.session,seconds:f.e.seconds,micros:f.e.micros,status:2); return refuses { try c.registerEngine(changed) } }
    for fault in ["early","short-time","positive","errno","changed-original"] {
        check("held-original-orphan-"+fault) {
            let f = try NormalInjectedOwnerFixture(action:"guardian-kill"); let c = try NormalOwnerCollector(input:f.input,supervisor:f.s,engineMode:true)
            let owner = DirectOwner(pid:f.g.pid,parent:f.g.parent,policyWitness:true); owner.registered = f.g; c.retain("G",owner); try c.registerEngine(f.e)
            if fault == "early" { owner.held = false }
            let changed = fault == "changed-original" ? f.changedG("micros") : f.g
            let observations = [NormalSample(at_ms:100,pid:131,proc_result:0,proc_errno:ESRCH,pgid_result:-1,pgid_errno:ESRCH),NormalSample(at_ms:fault == "short-time" ? 109 : 110,pid:131,proc_result:fault == "positive" ? 1 : 0,proc_errno:fault == "errno" ? EPERM : ESRCH,pgid_result:-1,pgid_errno:ESRCH)]
            return refuses { try c.observeOrphan(NormalOrphan(kind:"os_orphan",birth:f.e,heldLeader:changed,samples:observations),owner:owner) }
        }
    }
    check("held-original-orphan-positive") {
        let f = try NormalInjectedOwnerFixture(action:"guardian-kill"); let c = try NormalOwnerCollector(input:f.input,supervisor:f.s,engineMode:true)
        let owner = DirectOwner(pid:f.g.pid,parent:f.g.parent,policyWitness:true); owner.registered = f.g; c.retain("G",owner); try c.registerEngine(f.e)
        let samples = [100,110].map{NormalSample(at_ms:UInt64($0),pid:131,proc_result:0,proc_errno:ESRCH,pgid_result:-1,pgid_errno:ESRCH)}
        try c.observeOrphan(NormalOrphan(kind:"os_orphan",birth:f.e,heldLeader:f.g,samples:samples),owner:owner); return owner.held && owner.normalWait == nil
    }
    check("G-loss-shared-assembler") {
        let f = try NormalInjectedOwnerFixture(action:"guardian-kill"); let c = try NormalOwnerCollector(input:f.input,supervisor:f.s,engineMode:true)
        let owner = DirectOwner(pid:121,parent:111,policyWitness:true); owner.registered = f.g; owner.resources.results = [ResourceResult(kind:"spawn-actions",result:0)]
        c.retain("G",owner); try c.registerEngine(f.e)
        let samples = [100,110].map{NormalSample(at_ms:UInt64($0),pid:131,proc_result:0,proc_errno:ESRCH,pgid_result:-1,pgid_errno:ESRCH)}
        owner.releaseBarrier = { try c.observeOrphan(NormalOrphan(kind:"os_orphan",birth:f.e,heldLeader:f.g,samples:samples),owner:owner); return true }
        var output = try Drainer([20,21],prepare:{_ in true},closeFD:{_ in 0},readCall:{_,_ in (0,0,Data())}); try output.tick(); output.closeAll()
        guard owner.held, try owner.releaseBarrier!() else { return false }; owner.barrierProved = true
        var held = HeldChild(birth:f.g,owner:owner); let api = NormalInjectedWaitKernel(status:9); _ = try held.reap(api,until:115); try c.closeChild("G",output)
        var resources = output.normalCloses
        let peers: [(String,pid_t,[Int32])] = [("H",122,[22,23]),("echo",123,[24,25])]
        for (role,pid,fds) in peers {
            let birth = Birth(pid:pid,parent:111,uid:7,group:111,session:111,seconds:11,micros:UInt64(pid),status:1)
            let (direct,drain) = try f.closed(role,birth,fds:fds); c.retain(role,direct); try c.closeChild(role,drain); resources += drain.normalCloses
        }
        let value = try c.seal(resources:resources,work:f.work); try value.validate(input:f.input,supervisor:f.s,engineMode:true)
        let raw = try normalData(value,maximum:16384)
        let zero = String(decoding:raw,as:UTF8.self).replacingOccurrences(of:"\"wait\":{\"kind\":\"direct_wait\",\"pid\":121,\"status\":9}",with:"\"wait\":{\"kind\":\"direct_wait\",\"pid\":121,\"status\":0}")
        guard zero != String(decoding:raw,as:UTF8.self) else { return false }
        let changed = try normalDecode(NormalOwnerEnvelope.self,Data(zero.utf8),maximum:16384)
        guard refuses({try changed.validate(input:f.input,supervisor:f.s,engineMode:true)}) else { return false }
        return value.outcome == "passed" && value.terminal == nil && value.registeredEngine == f.e && api.base.waits == [f.g.pid] && owner.registered == f.g
    }
    check("held-release-cannot-skip-barrier") {
        let f = try NormalInjectedOwnerFixture(); let api = NormalInjectedWaitKernel(status:0); let owner = DirectOwner(pid:121,parent:111,policyWitness:true)
        owner.releaseBarrier = { false }; var held = HeldChild(birth:f.g,owner:owner)
        return refuses { _ = try held.reap(api,until:115) } && api.base.waits.isEmpty && owner.held
    }
    check("terminal-release-before-EOF-refused") {
        let f = try NormalInjectedOwnerFixture(); var output = try Drainer([20,21],prepare:{_ in true},closeFD:{_ in 0},readCall:{_,_ in (0,0,Data())})
        try output.tick(); let owner = DirectOwner(pid:121,parent:111,policyWitness:true); owner.registered = f.g
        var reader = NormalStatusReader(); try reader.feed(normalData(f.terminal,maximum:8192))
        return refuses { _ = try normalTerminalRelease(reader,output:output,owner:owner) } && owner.held && owner.normalWait == nil
    }
    check("terminal-release-shared-gate") {
        let f = try NormalInjectedOwnerFixture(); var output = try Drainer([20,21],prepare:{_ in true},closeFD:{_ in 0},readCall:{_,_ in (0,0,Data())})
        try output.tick(); let owner = DirectOwner(pid:121,parent:111,policyWitness:true); owner.registered = f.g
        var reader = NormalStatusReader(); try reader.feed(normalData(f.terminal,maximum:8192)); try reader.feed(Data(),eof:true)
        guard try normalTerminalRelease(reader,output:output,owner:owner) else { return false }
        let api = InjectedKernel(); api.term = true; var held = HeldChild(birth:f.g,owner:owner); _ = try held.reap(api,until:115)
        return api.waits == [f.g.pid] && owner.normalWait?.pid == f.g.pid && owner.registered == f.g
    }
    check("fresh-normal-generation-dispatch") { let test = guardianCases.first(where:{$0.action == "crash-restart"})!; return try normalEpochCase(test,generation:1).action == "crash-restart" && normalEpochCase(test,generation:2).action == "cycle" }
    check("C26-normal-route-refused") { let test = guardianCases.first(where:{$0.action == "supervisor-death"})!; return refuses { _ = try normalEpochCase(test,generation:1) } }
    return ["schema":1,"result":failed.isEmpty ? "passed" : "failed","testCount":count,"failures":failed,"disposition":"injected-source-only","runtimeEligible":false]
}

func publicationInjectedTests() -> [String:Any] {
    var count = 0; var failed: [String] = []
    func check(_ name: String, _ body: () throws -> Bool) { count += 1; do { if try !body() { failed.append(name) } } catch { failed.append(name) } }
    func refuses(_ body: () throws -> Void) -> Bool { do { try body(); return false } catch { return true } }
    for key in ["engineConfig","guardian","host","echo","engine","helper"] {
        check("manifest-template-"+key) {
            let m = try NativeFixtureInjectedIO(); let input = try m.admit(); let raw = try nativePublicationManifest(input)
            let obj = try JSONSerialization.jsonObject(with:raw) as! [String:Any]; let t = obj["templates"] as! [String:String]
            let paths = Paths(root:m.root,selfPath:m.root+"/bin/guardian")
            let expected: Data
            switch key {
            case "engineConfig": expected = try renderEngineConfig(input.fixture)
            case "guardian": expected = try Profile.make(role:.guardian,paths:paths,fixture:input.fixture).data
            case "host": expected = try Profile.make(role:.hostShim,paths:paths,fixture:input.fixture).data
            case "echo": expected = try Profile.make(role:.echo,paths:paths,fixture:input.fixture).data
            case "engine": expected = try Profile.make(role:.guardian,engine:true,paths:paths,fixture:input.fixture).data
            default: expected = try nativeFixtureHelperProfile(paths:paths,fixture:input.fixture).data
            }
            return t.count == 6 && Data(t[key]!.utf8) == expected && raw.count <= 65536 && raw.last == 10
        }
    }
    check("manifest-exact-probes") {
        let input = try NativeFixtureInjectedIO().admit(); let raw = try nativePublicationManifest(input)
        let obj = try JSONSerialization.jsonObject(with:raw) as! [String:Any]; let probes = obj["probes"] as! [[String:Any]]
        let expected = guardianCases.enumerated().filter{!$0.element.engine}
        return probes.count == 52 && zip(probes,expected).allSatisfy{p,e in (p["index"] as? Int) == e.offset && (p["name"] as? String) == e.element.name}
    }
    for g in 1...3 {
        check("manifest-context-g\(g)") {
            let m = try NativeFixtureInjectedIO(generation:g); let input = try m.admit()
            let obj = try JSONSerialization.jsonObject(with:nativePublicationManifest(input)) as! [String:Any]
            return obj["generation"] as? Int == g && obj["caseToken"] as? String == input.context.token
                && obj["fixtureSha256"] as? String == input.fixtureHash && obj["contextSha256"] as? String == input.contextHash
                && obj["root"] as? String == m.root
        }
    }
    for fault in ["none","missing","open","fstat","read","early-eof","overflow","close","ordinary-close","timeout","mode","uid","link","replace","parent","bytes","eintr","short"] {
        check("probe-"+fault) {
            let m = try NativeFixtureInjectedIO(); let input = try m.admit()
            let helper = try nativeFixtureHelperProfile(paths:Paths(root:m.root,selfPath:m.root+"/bin/guardian"),fixture:input.fixture)
            let path = m.root+"/profiles/probe-owned-read.sb"
            let pin = NativeFixtureInjectedIO.observed(inode:90,uid:7,mode:UInt32(S_IFREG)|0o600,size:helper.data.count)
            let parent = NativeFixtureInjectedIO.observed(inode:91,uid:7,mode:UInt32(S_IFDIR)|0o700,size:0,links:2)
            var api = NativeFixtureReadAPI(); var offset = 0; var opens = 0; var closes = 0; var effects = 0; var reads = 0; var time = 100.0
            api.clock = {time}; api.uid = {7}
            api.lstatCall = { p in
                if p != path { return fault == "parent" ? NativeFixtureInjectedIO.observed(inode:91,uid:8,mode:UInt32(S_IFDIR)|0o700,size:0,links:2) : parent }
                if fault == "missing" { throw GuardianFault.identity }
                let i = pin.identity
                return NativeFixtureInjectedIO.observed(inode:fault == "replace" && reads > 0 ? 99 : i.ino,
                    uid:fault == "uid" ? 8 : i.uid,mode:fault == "mode" ? UInt32(S_IFREG)|0o700 : i.mode,
                    size:helper.data.count,links:fault == "link" ? 2 : 1)
            }
            api.openCall = { _,flags in guard flags == O_RDONLY|O_NOFOLLOW|O_NONBLOCK else { throw GuardianFault.identity }
                if fault == "open" { return (-1,EACCES) }; opens += 1; return (50,0) }
            api.fstatCall = { _ in if fault == "fstat" { throw GuardianFault.identity }; return pin }
            api.readCall = { _,cap in
                reads += 1
                if fault == "read" { throw GuardianFault.identity }
                if fault == "timeout" { time = 116; return (-1,EINTR,Data()) }
                if fault == "eintr" && reads == 1 { return (-1,EINTR,Data()) }
                if fault == "early-eof" { return (0,0,Data()) }
                if fault == "overflow" { return (cap+1,0,Data(repeating:65,count:cap+1)) }
                let n = min(fault == "short" ? 3 : cap,helper.data.count-offset)
                let raw = fault == "bytes" ? Data(repeating:65,count:n) : Data(helper.data[offset..<offset+n]); offset += n; return (n,0,raw)
            }
            api.closeCall = { _ in closes += 1; if fault == "ordinary-close" { throw GuardianFault.cleanup }
                return fault == "close" ? (-1,EBADF) : (0,0) }
            let accepted: Bool
            do { let proof = try prepublishedProbe(helper,path:path,until:115,api:api) { effects += 1 }
                accepted = proof.hash == sha(helper.data) && proof.closes.count == 1 && closes == 1
            } catch { accepted = false }
            return accepted == ["none","eintr","short"].contains(fault) && closes == opens && effects == (accepted ? 1 : 0)
        }
    }
    check("integrated-control-received-recipes-refuse-before-engine") {
        let run = String(repeating:"a",count:32)
        return refuses { _ = try Control.parse(controlRecipe(run,1,"invalid-control"),run:run,generation:1) }
            && refuses { _ = try Control.parse(controlRecipe(run,1,"stale-generation"),run:run,generation:1) }
            && (try Control.parse(Control(run:run,generation:1,op:.start).data,run:run,generation:1)).op == .start
    }
    check("integrated-current-pair-owned-symbolic-fd-manifest") {
        let b = Birth(pid:100,parent:200,uid:getuid(),group:100,session:200,seconds:10,micros:1,status:1)
        let close = NormalClose(fd:32,rc:0,errno:0)
        let mappings = [CurrentMappedFD(source:32,destination:0,type:UInt32(PROX_FDTYPE_VNODE),sourceClosed:close)]
        let first = CurrentSample(at_ms:100000,birth:b,fds:[CurrentFD(fd:0,type:UInt32(PROX_FDTYPE_VNODE))],sockets:[])
        let second = CurrentSample(at_ms:100011,birth:b,fds:first.fds,sockets:[])
        try currentValidate(first,birth:b,mappings:mappings,closed:[]); try currentPair(first,second,until:115)
        let short = CurrentSample(at_ms:100009,birth:b,fds:first.fds,sockets:[])
        let unregistered = CurrentSample(at_ms:100011,birth:b,fds:[CurrentFD(fd:1,type:UInt32(PROX_FDTYPE_PIPE))],sockets:[])
        let wrong = CurrentSample(at_ms:100011,birth:b,fds:[CurrentFD(fd:0,type:UInt32(PROX_FDTYPE_SOCKET))],sockets:[])
        return refuses { try currentPair(first,short,until:115) } && refuses { try currentValidate(unregistered,birth:b,mappings:mappings,closed:[]) }
            && refuses { try currentValidate(wrong,birth:b,mappings:mappings,closed:[]) }
            && refuses { try currentValidate(first,birth:b,mappings:[],closed:[]) }
    }
    check("integrated-current-actual-source-close-and-birth-required") {
        let b = Birth(pid:100,parent:200,uid:getuid(),group:100,session:200,seconds:10,micros:1,status:1)
        let sample = CurrentSample(at_ms:100000,birth:b,fds:[CurrentFD(fd:0,type:UInt32(PROX_FDTYPE_VNODE))],sockets:[])
        let bad = CurrentMappedFD(source:32,destination:0,type:UInt32(PROX_FDTYPE_VNODE),sourceClosed:NormalClose(fd:32,rc:-1,errno:EBADF))
        let foreign = Birth(pid:100,parent:200,uid:getuid(),group:100,session:200,seconds:11,micros:1,status:1)
        return refuses { try currentValidate(sample,birth:b,mappings:[bad],closed:[]) }
            && refuses { try currentValidate(sample,birth:foreign,mappings:[],closed:[]) }
    }
    check("integrated-injected-call-fault-preserves-real-owner") {
        let b = Birth(pid:100,parent:getpid(),uid:getuid(),group:100,session:100,seconds:10,micros:1,status:1)
        let base = InjectedKernel(); base.births[100] = b; base.term = true
        let decoy = Birth(pid:200,parent:getpid(),uid:getuid(),group:200,session:200,seconds:10,micros:1,status:1)
        let mismatch = ControlKernel(base:base,action:"birth-mismatch",subject:b,decoy:decoy)
        guard refuses({try HeldChild(birth:b).signal(mismatch,value:SIGTERM,parent:getpid())}), base.signals.isEmpty else { return false }
        try HeldChild(birth:b).signal(base,value:SIGTERM,parent:getpid())
        let fault = ControlKernel(base:base,action:"wait-error",subject:b,decoy:decoy)
        return refuses { _ = try fault.terminal(100,until:115) } && fault.fired && fault.faultErrno == EIO && mismatch.faultErrno == nil && (try base.terminal(100,until:115)) && base.signals.count == 1
    }
    check("integrated-starting-status-actual-launch-before-release") {
        let run = String(repeating:"a",count:32)
        let g = Birth(pid:121,parent:111,uid:getuid(),group:121,session:111,seconds:10,micros:1,status:1)
        let e = Birth(pid:131,parent:121,uid:getuid(),group:121,session:111,seconds:11,micros:1,status:1)
        var status = Status(v:2,run:run,generation:1,state:"starting",error:"none",birth:e,reapOwner:"unproved",bytes:[0,0],drained:false,exit:nil)
        status.launch = [[5,32,0,Int64(PROX_FDTYPE_VNODE),0,0],[7,33,1,Int64(PROX_FDTYPE_PIPE),0,0],[8,34,2,Int64(PROX_FDTYPE_PIPE),0,0]]
        status.nullClose = [5,0,0]; status.closed = [[7,0,0],[8,0,0]]
        let raw = try normalData(status,maximum:512)
        let proof = try fdStatusAdmission(status,raw:raw,guardian:g,run:run,generation:1)
        guard proof.registeredRaw == currentHexData(raw), proof.closed.isEmpty, proof.launch.count == 3 else { return false }
        var missing = status; missing.launch = nil
        var badClose = status; badClose.closed = [[7,-1,Int64(EBADF)],[8,0,0]]
        var badOrigin = status; badOrigin.launch![1][0] = 9
        var badNull = status; badNull.nullClose = [6,0,0]
        var badClone = status; badClone.launch![1][1] = 32
        for value in [missing,badClose,badOrigin,badNull,badClone] {
            if !refuses({ _ = try fdStatusAdmission(value,raw:normalData(value,maximum:512),guardian:g,run:run,generation:1) }) { return false }
        }
        return refuses { _ = try fdStatusAdmission(status,raw:raw+Data([32]),guardian:g,run:run,generation:1) }
            && refuses { _ = try fdStatusAdmission(status,raw:raw,guardian:g,run:run,generation:2) }
            && refuses { try statusAdmission(Status(v:2,run:run,generation:3,state:"ready",error:"none",birth:nil,reapOwner:"unproved",bytes:[0,0],drained:false,exit:nil),run:run,generation:1,schema:2) }
    }
    return ["schema":1,"result":failed.isEmpty ? "passed":"failed","cases":count,"failed_cases":failed,"runtimeEligible":false]
}
