"""Compile-only candidate. CLI is inert until a separately reviewed binding exists."""
import errno
import hashlib
import json
import math
import os
from pathlib import Path
import plistlib
import re
import selectors
import shlex
import signal
import stat
import struct
import subprocess
import time
import uuid
import zlib

P = "docs/planning/poc/client-framework/native-lab"
FILES = {f"{P}/Host.swift": 8192, f"{P}/Info.plist": 4096,
         f"{P}/build.py": 65536, f"{P}/Tests/test_build.py": 65536,
         ".github/workflows/g0-client-native-build.yml": 8192}
INPUT_FILES = {**FILES, f"{P}/Lifecycle.swift": 12288, f"{P}/Tests/LifecycleTests.swift": 16384}
INPUT_CONTRACT = "docs/planning/poc/client-framework/native-input-validation-contract.md"
INPUT_PAIR = ("one-fixture-compile-test-only", "native-input-hosted-v1")
DEV = Path("/Applications/Xcode_16.4.app/Contents/Developer")
SWIFT = DEV / "Toolchains/XcodeDefault.xctoolchain/usr/bin/swiftc"
GUARDIAN_BOOTSTRAP_ARGV = (
    ("/usr/bin/sw_vers", "-productVersion"), ("/usr/bin/sw_vers", "-buildVersion"),
    ("/usr/bin/uname", "-m"), (str(DEV / "usr/bin/xcodebuild"), "-version"),
    ("/usr/bin/xcrun", "--sdk", "macosx", "--show-sdk-version"),
    ("/usr/bin/xcrun", "--toolchain", "XcodeDefault", "--find", "swiftc"),
    ("/usr/bin/xcrun", "--sdk", "macosx", "--show-sdk-path"),
    (str(SWIFT), "--version"), (str(SWIFT), "-help"))
SDK = DEV / "Platforms/MacOSX.platform/Developer/SDKs/MacOSX15.5.sdk"
BASE = {"os": "15.7.9", "build": "24G830", "arch": "arm64",
        "image_os": "macos15", "image_version": "20260907.0337.1",
        "xcode": "Xcode 16.4\nBuild version 16F6", "sdk_version": "15.5"}
REQUIRED = ("-parse-as-library", "-emit-executable", "-swift-version",
            "-target", "-sdk", "-module-cache-path", "-module-name", "-framework")
BINDING_PATH = "docs/planning/task-bindings/native-build-runtime.json"
TOPS = ["app", "module-cache", "result", "src", "tmp"]


class Reject(Exception):
    def __init__(self, code):
        self.code = code


def require(ok, code):
    if not ok:
        raise Reject(code)


def regular(path, maximum, mode=None, deadline=float("inf")):
    checkpoint(deadline)
    """Reject link components and bound reads before opening with O_NOFOLLOW."""
    path = Path(path).absolute()
    for parent in (path, *path.parents):
        require(not parent.is_symlink(), "source-mismatch")
    info = path.lstat()
    require(stat.S_ISREG(info.st_mode) and info.st_size <= maximum, "source-mismatch")
    if mode is not None:
        require(stat.S_IMODE(info.st_mode) == mode, "source-mismatch")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    try:
        require(os.fstat(fd) == info, "source-mismatch")
        data = os.read(fd, maximum + 1)
        require(len(data) == info.st_size and len(data) <= maximum, "source-mismatch")
        checkpoint(deadline)
        return data
    finally:
        os.close(fd)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sources(repo, binding, deadline=float("inf")):
    checkpoint(deadline)
    require(isinstance(binding, dict) and binding.get("schema") == 1, "source-mismatch")
    for name, size in (("feature", 40), ("workflow", 64), ("contract", 64), ("manifest", 64)):
        require(bool(re.fullmatch(r"[0-9a-f]{" + str(size) + r"}", binding.get(name, "")))
                and set(binding[name]) != {"0"}, "source-mismatch")
    require(binding.get("checkout") == binding["feature"], "source-mismatch")
    pair = (binding.get("grant"), binding.get("qualification"))
    fixture = pair == INPUT_PAIR
    require(not (pair[0] == INPUT_PAIR[0] or pair[1] == INPUT_PAIR[1]) or fixture, "source-mismatch")
    files = INPUT_FILES if fixture else FILES
    manifest = binding.get("sources", {})
    require(set(manifest) == set(files), "source-mismatch")
    require(digest(json.dumps(manifest, sort_keys=True, separators=(",", ":")).encode())
            == binding["manifest"], "source-mismatch")
    verified = {}
    for name, maximum in files.items():
        checkpoint(deadline)
        item = manifest[name]
        require(set(item) == {"sha256", "size", "mode", "type"}
                and item["type"] == "regular" and item["mode"] == 0o644, "source-mismatch")
        data = regular(repo / name, maximum, item["mode"], deadline)
        require(len(data) == item["size"] and digest(data) == item["sha256"], "source-mismatch")
        verified[name] = data
    require(digest(verified[".github/workflows/g0-client-native-build.yml"])
            == binding["workflow"], "source-mismatch")
    contract = regular(repo / "docs/planning/poc/client-framework/native-build-contract.md", 40960, deadline=deadline)
    require(digest(contract) == binding["contract"], "source-mismatch")
    if fixture:
        value = binding.get("input_contract")
        require(isinstance(value, str) and bool(re.fullmatch(r"[0-9a-f]{64}", value))
                and set(value) != {"0"}, "source-mismatch")
        require(digest(regular(repo / INPUT_CONTRACT, 16384, 0o644, deadline)) == value, "source-mismatch")
    return verified


def environment(root):
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "DEVELOPER_DIR": str(DEV),
           "TMPDIR": str(root / "tmp")}
    for name in ("HOME", "CODEX_HOME"):
        if name in os.environ:
            env[name] = os.environ[name]
    return env


def read_sdk_metadata(qualified_sdk, deadline=float("inf")):
    """Validate a small supported SDKSettings subset without retaining raw input."""
    stage = "sdk-metadata"
    metadata_stage = "path"
    def version(value):
        require(isinstance(value, str) and len(value) <= 17
                and re.fullmatch(r"[0-9]+(?:\.[0-9]+){0,2}", value), stage)
        parts = tuple(int(part) for part in value.split("."))
        require(all(part <= 65535 for part in parts), stage)
        return parts + (0,) * (3 - len(parts))
    def stable(info):
        return (info.st_dev, info.st_ino, info.st_mode, info.st_size,
                info.st_mtime_ns, info.st_ctime_ns)
    def pairs(items):
        obj = {}
        for key, value in items:
            require(key not in obj, stage)
            obj[key] = value
        return obj
    def finite_float(value):
        number = float(value)
        require(math.isfinite(number), stage)
        return number
    def invalid_constant(_):
        raise Reject(stage)
    try:
        checkpoint(deadline)
        sdk = Path(qualified_sdk)
        require(sdk.is_absolute() and sdk != Path("/"), stage)
        canonical = sdk.resolve(strict=True)
        require(canonical.is_dir() and canonical != Path("/")
                and canonical.is_relative_to(DEV.resolve(strict=True))
                and canonical == SDK.resolve(strict=True), stage)
        logical = sdk / "SDKSettings.json"
        target = logical.resolve(strict=True)
        require(target.is_relative_to(canonical), stage)
        info = target.lstat()
        require(stat.S_ISREG(info.st_mode), stage)
        metadata_stage = "limits"
        require(0 < info.st_size <= 256 * 1024, stage)
        metadata_stage = "open"
        fd = os.open(target, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        with os.fdopen(fd, "rb") as stream:
            metadata_stage = "stability"
            opened = os.fstat(stream.fileno())
            require(stat.S_ISREG(opened.st_mode) and stable(opened) == stable(info), stage)
            data = stream.read(256 * 1024 + 1)
            checkpoint(deadline)
            require(len(data) == info.st_size and stable(os.fstat(stream.fileno())) == stable(info)
                    and stable(target.lstat()) == stable(info)
                    and logical.resolve(strict=True) == target
                    and sdk.resolve(strict=True) == canonical, stage)
        metadata_stage = "json"
        text = data.decode("utf-8", errors="strict")
        # Bound container nesting before JSON allocates recursively, ignoring string contents.
        metadata_stage = "limits"
        depth, quoted, escaped = 0, False, False
        for char in text:
            if quoted:
                if escaped:
                    escaped = False
                elif char == "\\":
                    escaped = True
                elif char == '"':
                    quoted = False
            elif char == '"':
                quoted = True
            elif char in "[{":
                depth += 1
                require(depth <= 16, stage)
            elif char in "]}":
                depth -= 1
        metadata_stage = "json"
        obj = json.loads(text, object_pairs_hook=pairs, parse_constant=invalid_constant, parse_float=finite_float)
        require(isinstance(obj, dict), stage)
        metadata_stage = "limits"
        members, pending = 0, [obj]
        while pending:
            checkpoint(deadline)
            value = pending.pop()
            if isinstance(value, (dict, list)):
                members += len(value)
                require(members <= 4096, stage)
                pending.extend(value.values() if isinstance(value, dict) else value)
        metadata_stage = "version"
        current = version(obj.get("Version"))
        require(current == (15, 5, 0), stage)
        metadata_stage = "canonical-name"
        require(obj.get("CanonicalName") == "macosx15.5", stage)
        metadata_stage = "maximum"
        maximum = version(obj.get("MaximumDeploymentTarget"))
        require(maximum >= (15, 0, 0), stage)
        metadata_stage = "map"
        maps = obj.get("VersionMap")
        require(isinstance(maps, dict) and "macOS_iOSMac" in maps, stage)
        for name, mapping in maps.items():
            if name in ("macOS_iOSMac", "iOSMac_macOS") or name.lower().startswith("ios_"):
                require(isinstance(mapping, dict) and bool(mapping), stage)
                for key, value in mapping.items():
                    version(key)
                    version(value)
        checkpoint(deadline)
        return {"sha256": digest(data), "size": len(data), "Version": ".".join(map(str, current)),
                "MaximumDeploymentTarget": ".".join(map(str, maximum)),
                "CanonicalName": "macosx15.5", "sdkroot-qualified": True}
    except Reject as exc:
        if exc.code in (stage, "timeout"):
            exc.metadata_stage = metadata_stage
        raise
    except (OSError, ValueError, UnicodeError, RecursionError, TypeError):
        exc = Reject(stage)
        exc.metadata_stage = metadata_stage
        raise exc from None


class Cancellation:
    def __init__(self):
        self.cancelled = False
        self.previous = {}

    def __enter__(self):
        require(signal.getsignal(signal.SIGCHLD) == signal.SIG_DFL, "cleanup")
        for sig in (signal.SIGTERM, signal.SIGINT):
            self.previous[sig] = signal.getsignal(sig)
            signal.signal(sig, self.mark)
        return self

    def mark(self, *_):
        self.cancelled = True

    def __exit__(self, *_):
        for sig, handler in self.previous.items():
            signal.signal(sig, handler)


def checkpoint(deadline, cancel=None):
    require(cancel is None or not cancel.cancelled, "cancelled")
    require(time.monotonic() < deadline, "timeout")


def capture(argv, root, env, whole, budget, records, cancel=None, guardian_hook=None, fixture_writer=None, normal_end=None, publication_end=None, retained_stdout=None, *, trusted_bootstrap=False):
    """14s metadata has 10s work + 2s TERM + 2s KILL/drain/reap allowance."""
    require(type(trusted_bootstrap) is bool, "identity")
    if trusted_bootstrap:
        guardian_bootstrap_admit(argv,root,env,budget,guardian_hook,fixture_writer,normal_end,publication_end,retained_stdout)
    if cancel is None:
        with Cancellation() as local:
            return capture(argv, root, env, whole, budget, records, local, guardian_hook, fixture_writer, normal_end, publication_end, trusted_bootstrap=trusted_bootstrap)
    normal_mode = type(guardian_hook) is GuardianNormalOwnerHook
    publication_mode = type(guardian_hook) is GuardianPublicationHook
    proof_mode = normal_mode or publication_mode
    if publication_end is not None:
        require(publication_mode and normal_end is None and fixture_writer is None
                and type(publication_end) in (int,float) and math.isfinite(publication_end)
                and time.monotonic() < publication_end <= min(whole,time.monotonic()+budget)
                and budget == (120 if guardian_hook.phase == "compiler" else 14)
                and publication_end == guardian_hook.deadline and tuple(argv) == guardian_hook.argv
                and Path(root) == guardian_hook.root and env == guardian_hook.env,"cleanup")
    else: require(not publication_mode,"cleanup")
    if normal_end is not None:
        require(normal_mode and type(normal_end) in (int,float) and math.isfinite(normal_end)
                and time.monotonic() < normal_end <= min(whole,time.monotonic()+15)
                and normal_end == guardian_hook.deadline,"cleanup")
    else: require(not normal_mode,"cleanup")
    c26_mode = type(guardian_hook) is GuardianCaptureHook
    if c26_mode:
        valid_deadline = (type(guardian_hook.deadline) in (int,float) and math.isfinite(guardian_hook.deadline)
                          and time.monotonic() < guardian_hook.deadline <= min(whole,time.monotonic()+budget))
        if not valid_deadline:
            try: guardian_hook.close()
            finally: raise Reject("cleanup")
    end = publication_end if publication_mode else normal_end if normal_mode else guardian_hook.deadline if c26_mode else min(whole, time.monotonic() + budget)
    work_end = end - 4
    rec = {"command": len(records), "exit": None, "deadline": budget, "bytes": [0, 0],
           "drained": False, "fd_closed": False, "reaped": False, "cancelled": False,
           "group_observation": "not-requested", "ownership": "not-spawned",
           "primary_error": "none", "group_stage": "none", "group_errno": "none"}
    records.append(rec)
    proc = None
    sel = selectors.DefaultSelector()
    chunks = [bytearray(), bytearray()]
    error = None; bootstrap_selector_closed = False
    def drain(until, stop_on_fault):
        while sel.get_map() and time.monotonic() < until:
            if guardian_hook is not None:
                guardian_hook.tick()
            for key, _ in sel.select(min(0.05, max(0, until - time.monotonic()))):
                data = os.read(key.fileobj.fileno(), 8192)
                index = key.data
                if not data:
                    if proof_mode: guardian_hook.observed_eof(key.fileobj)
                    sel.unregister(key.fileobj)
                else:
                    rec["bytes"][index] += len(data)
                    chunks[index].extend(data[:max(0, 65536 - len(chunks[index]))])
            if stop_on_fault:
                checkpoint(until, cancel)
                require(max(rec["bytes"]) <= 65536, "overflow")
        rec["drained"] = not sel.get_map()
    def owned_signal(sig):
        stage = "identity"
        try:
            require(proc.returncode is None and rec["ownership"] == "held"
                    and signal.getsignal(signal.SIGCHLD) == signal.SIG_DFL, "cleanup")
            require(os.getpgid(proc.pid) == proc.pid, "cleanup")
            stage = "term" if sig == signal.SIGTERM else "kill"
            os.killpg(proc.pid, sig)
        except (OSError, Reject) as exc:
            if rec["group_stage"] == "none":
                rec["group_stage"] = stage
                number = getattr(exc, "errno", None)
                rec["group_errno"] = ("absent" if number == errno.ESRCH else "permission"
                                      if number in (errno.EPERM, errno.EACCES) else
                                      "other" if isinstance(exc, OSError) else "none")
            raise
        rec["group_observation"] = "signals-issued-unproven"
    try:
        if proof_mode: guardian_hook.bind_selector(sel)
        checkpoint(work_end, cancel)
        if fixture_writer is not None:
            require(type(fixture_writer) is GuardianFixtureWriter and str(root) == str(fixture_writer.root)
                    and Path(root).is_absolute() and str(Path(root)) == str(root) and ".." not in Path(root).parts
                    and type(guardian_hook) in (GuardianCaptureHook,GuardianNormalOwnerHook)
                    and all(type(t) in (int,float) and 0 < t < float("inf") for t in
                            (end,fixture_writer.end,guardian_hook.deadline))
                    and end == fixture_writer.end == guardian_hook.deadline, "cleanup")
            fixture_writer.arm(guardian_hook)
        options = {} if guardian_hook is None else {"pass_fds": guardian_hook.pass_fds}
        proc = subprocess.Popen(argv, cwd=root, env=env if guardian_hook is None else guardian_hook.environment(env), stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True, **({"umask":0o077} if publication_mode else {}), **options)
        rec["ownership"] = "held"
        if guardian_hook is not None:
            guardian_hook.bind(proc)
        if proof_mode: guardian_hook.bind_outputs((proc.stdout,proc.stderr),sel)
        if not trusted_bootstrap: require(os.getpgid(proc.pid) == proc.pid, "cleanup")
        rec["ownership"] = "held"
        for index, stream in enumerate((proc.stdout, proc.stderr)):
            os.set_blocking(stream.fileno(), False)
            sel.register(stream, selectors.EVENT_READ, index)
        # No poll/wait before EOF: inherited writers may still hold the pipes.
        drain(work_end, True)
        require(rec["drained"], "timeout")
        checkpoint(work_end, cancel)
        if guardian_hook is not None:
            guardian_hook.tick()
            guardian_hook.before_reap()
        try:
            wait_status = proc.wait(timeout=max(0,work_end-time.monotonic()) if proof_mode else max(0.001,end-4-time.monotonic()))
            if proof_mode: rec["reaped"] = True; rec["ownership"] = "released"
            if type(guardian_hook) in (GuardianCaptureHook,GuardianNormalOwnerHook,GuardianPublicationHook): guardian_hook.record_wait(proc, wait_status)
        except subprocess.TimeoutExpired:
            raise Reject("timeout") from None
        rec["reaped"] = True
        rec["ownership"] = "released"
    except Reject as exc:
        error = exc.code
        if proc is not None and rec["ownership"] == "not-spawned":
            rec["group_stage"] = "identity"
    except KeyboardInterrupt:
        cancel.mark()
        error = "cancelled"
    except (OSError, ValueError) as exc:
        error = "spawn" if proc is None else "cleanup"
        if proc is not None and rec["ownership"] == "not-spawned":
            rec["group_stage"] = "identity"
            rec["group_errno"] = ("absent" if getattr(exc, "errno", None) == errno.ESRCH else
                                  "permission" if getattr(exc, "errno", None) in (errno.EPERM, errno.EACCES)
                                  else "other")
    except Exception:
        if guardian_hook is None and not trusted_bootstrap:
            raise
        error = "cleanup" if trusted_bootstrap else "reap_unproved"
    finally:
        rec["primary_error"] = error or "none"
        rec["cancelled"] = cancel.cancelled
        if proc is not None:
            if not rec["reaped"]:
                try:
                    owned_signal(signal.SIGTERM)
                    drain(end - 2, False)
                    if rec["drained"]:
                        try:
                            if guardian_hook is not None and not proof_mode:
                                guardian_hook.tick(); guardian_hook.before_reap()
                            wait_status = proc.wait(timeout=max(0, end - 2 - time.monotonic()))
                            if proof_mode: rec["reaped"] = True; rec["ownership"] = "released"
                            if type(guardian_hook) in (GuardianCaptureHook,GuardianNormalOwnerHook,GuardianPublicationHook): guardian_hook.record_wait(proc, wait_status)
                            rec["reaped"] = True
                            rec["ownership"] = "released"
                        except subprocess.TimeoutExpired:
                            pass
                        except Exception:
                            if guardian_hook is None and not trusted_bootstrap:
                                raise
                            error = "reap_unproved"
                    if not rec["reaped"]:
                        owned_signal(signal.SIGKILL)
                except Exception:
                    rec["ownership"] = "ambiguous"
                    error = "cleanup"
                # Group signaling failure must never skip direct-child cleanup.
                if not rec["reaped"] and proc.returncode is None and signal.getsignal(signal.SIGCHLD) == signal.SIG_DFL:
                    try:
                        os.kill(proc.pid, signal.SIGKILL)
                    except OSError:
                        error = "cleanup"
                    except Exception:
                        if not proof_mode and not trusted_bootstrap: raise
                        error = "cleanup"
                try:
                    drain(end, False)
                except Exception:
                    error = "cleanup"
                try:
                    if not rec["reaped"]:
                        if guardian_hook is not None:
                            if not proof_mode: guardian_hook.tick(); guardian_hook.before_reap()
                        wait_status = proc.wait(timeout=max(0, end - time.monotonic()))
                        if proof_mode: rec["reaped"] = True; rec["ownership"] = "released"
                        if type(guardian_hook) in (GuardianCaptureHook,GuardianNormalOwnerHook,GuardianPublicationHook): guardian_hook.record_wait(proc, wait_status)
                        rec["reaped"] = True
                        rec["ownership"] = "released"
                except Exception:
                    if proof_mode and rec["reaped"]:
                        rec["ownership"] = "released"
                        error = "reap_unproved"
                    else:
                        rec["ownership"] = "ambiguous"
                        error = "cleanup"
            rec["exit"] = proc.returncode
            if proof_mode and not guardian_hook._streams:
                try: guardian_hook.bind_outputs((proc.stdout,proc.stderr),sel)
                except Exception: error = "cleanup"
            for stream in (proc.stdout, proc.stderr):
                if stream is not None:
                    try:
                        if proof_mode and stream in guardian_hook._streams: guardian_hook.close_object(stream)
                        else: stream.close()
                    except OSError:
                        error = "cleanup"
                    except Exception:
                        if not proof_mode and not trusted_bootstrap: raise
                        error = "cleanup"
        if proof_mode:
            try:
                if guardian_hook._selector is sel: guardian_hook.close_object(sel)
                else: sel.close(); error = error or "cleanup"
            except Exception: error = error or "cleanup"
        elif trusted_bootstrap:
            try:
                sel.close(); require(not sel.get_map(), "cleanup"); bootstrap_selector_closed = True
            except Exception: error = "cleanup"
        else: sel.close()
        if guardian_hook is not None:
            try: guardian_hook.close()
            except Exception: error = "cleanup"
        rec["cancelled"] = cancel.cancelled
        rec["fd_closed"] = (proc is None or all(stream is None or stream.closed for stream in (proc.stdout, proc.stderr)))
        if trusted_bootstrap:
            rec["fd_closed"] = rec["fd_closed"] and bootstrap_selector_closed
            if not rec["fd_closed"]: error = "cleanup"
        if guardian_hook is not None:
            rec["fd_closed"] = rec["fd_closed"] and getattr(guardian_hook, "fd_closed_proved", False) is True
            if not rec["fd_closed"]: error = (error or "cleanup") if proof_mode else "cleanup"
            if error is None and publication_mode:
                try: rec["publication"] = guardian_hook.publish(rec,bytes(chunks[0]),bytes(chunks[1]))
                except Exception: error = "reap_unproved"
            if error is None and normal_mode:
                try:
                    rec["normal_owner"] = guardian_hook.publish(rec,bytes(chunks[0]))
                    if fixture_writer is not None: rec["fixture_writer"] = fixture_writer.restore_normal(guardian_hook,rec)
                except Exception as failure:
                    error = "reap_unproved" if getattr(failure,"code",None) == "reap_unproved" else "cleanup"
                    if hasattr(failure,"writer_receipt"): rec["fixture_writer_error"] = failure.writer_receipt
            if error is None and type(guardian_hook) is GuardianCaptureHook and guardian_hook.verified:
                try: rec["c26"] = guardian_hook.publish(rec,bytes(chunks[0]) if guardian_hook.integrated is not None else None)
                except Exception: error = "reap_unproved"
                if error is None and fixture_writer is not None:
                    try: rec["fixture_writer"] = fixture_writer.restore_c26(guardian_hook, rec, rec["c26"])
                    except Exception as failure:
                        rec["fixture_writer_error"] = getattr(failure, "writer_receipt", {"state":"BLOCKED", "error":"cleanup", "runtimeEligible":False})
                        error = "cleanup"
    if error:
        if type(fixture_writer) is GuardianFixtureWriter and fixture_writer.state == "EXPOSED":
            fixture_writer.state = "BLOCKED"; fixture_writer.errors.append(dict(stage="capture",code=error))
            try: rec["fixture_writer_error"] = fixture_writer._receipt()
            except Reject: rec["fixture_writer_error"] = {"state":"BLOCKED","error":"overflow","runtimeEligible":False}
        if not trusted_bootstrap or rec["primary_error"] == "none": rec["primary_error"] = error
        raise Reject(error)
    rec["primary_error"] = ("overflow" if max(rec["bytes"]) > 65536 else
                            ("compile" if budget == 120 else "tool-unavailable") if rec["exit"] != 0 and not (type(guardian_hook) is GuardianCaptureHook and guardian_hook.verified and guardian_hook.wait_receipt is not None) else "none")
    require(rec["primary_error"] == "none", rec["primary_error"])
    if retained_stdout is not None:
        require(type(retained_stdout) is list and not retained_stdout,"identity"); retained_stdout.append(bytes(chunks[0]))
    try:
        return bytes(chunks[0]).decode("utf-8", errors="strict").strip()
    except UnicodeDecodeError:
        rec["primary_error"] = "identity"
        raise Reject("identity") from None


def driver_jobs(text, logical_sdk, canonical_sdk):
    """Keep semantic planned forwarding only; never run or retain printed argv."""
    require(all(isinstance(value, str) for value in (text, logical_sdk, canonical_sdk)), "plan-format")
    try:
        require(len(text.encode("utf-8", errors="strict")) <= 65536 and "\0" not in text, "plan-format")
        lines = [line for line in text.splitlines() if line.strip()]
        require(1 <= len(lines) <= 8, "plan-format")
        jobs = []
        relevant = r"^(?:--?target|-sdk|-isysroot|-syslibroot|--sysroot|-platform_version)"
        flags = dict.fromkeys(("-sdk", "-isysroot", "-syslibroot", "--sysroot"), "sdk")
        flags.update({"-target": "target", "--target": "target", "-platform_version": "platform_version_present"})
        for line in lines:
            tokens = shlex.split(line, posix=True, comments=False)
            require(1 <= len(tokens) <= 512 and tokens[0] and not tokens[0].startswith("-"), "plan-format")
            require(all(len(token.encode("utf-8")) <= 4096 and not token.startswith("@")
                        and token != "-filelist" for token in tokens), "plan-format")
            tool = Path(tokens[0]).name
            job = {"tool": {"swift-frontend": "frontend", "clang": "clang", "ld": "ld"}.get(tool, "other"),
                   "target": "absent", "sdk": "absent", "platform_version_present": False}
            index = 1
            frontend_sdk_seen = set()
            while index < len(tokens):
                token = tokens[index]
                operands = []
                category = None
                wrapped_parts = []
                if token in ("-target-sdk-version", "-target-sdk-name", "-target-variant-sdk-version"):
                    require(tool == "swift-frontend" and token not in frontend_sdk_seen
                            and index + 1 < len(tokens) and tokens[index + 1]
                            and not tokens[index + 1].startswith(("-", "@")), "plan-format")
                    frontend_sdk_seen.add(token)
                    index += 2
                elif token.startswith("-X"):
                    require(index + 1 < len(tokens) and tokens[index + 1], "plan-format")
                    wrapped = tokens[index + 1]
                    if token == "-Xlinker" and wrapped == "-platform_version":
                        require(tokens[index:index + 8:2] == ["-Xlinker"] * 4
                                and len(tokens[index:index + 8]) == 8, "plan-format")
                        operands = tokens[index + 3:index + 8:2]
                        category, index = "platform_version_present", index + 8
                    else:
                        wrapped_parts = wrapped.split(",")
                        index += 2
                elif token.startswith("-") and "," in token and not token.startswith("--target="):
                    parts = token.split(",")
                    if parts[0] == "-Wl" and parts[1] == "-platform_version":
                        require(len(parts) == 5, "plan-format")
                        operands, category = parts[2:], "platform_version_present"
                    else:
                        wrapped_parts = parts
                    index += 1
                elif token in flags:
                    category = flags[token]
                    count = 3 if category == "platform_version_present" else 1
                    operands = tokens[index + 1:index + 1 + count]
                    require(len(operands) == count, "plan-format")
                    index += count + 1
                elif token.startswith("--target="):
                    operands, category = [token[len("--target="):]], "target"
                    index += 1
                else:
                    require(not re.match(relevant, token), "plan-format")
                    index += 1
                require(not any(re.match(relevant, part) or part.startswith("@") or part == "-filelist"
                                for part in wrapped_parts), "plan-format")
                if category is not None:
                    require(all(value and not value.startswith(("-", "@")) for value in operands)
                            and job[category] in ("absent", False), "plan-format")
                    values = ({"arm64-apple-macosx15.0": "expected"} if category == "target" else
                              {canonical_sdk: "qualified-canonical", logical_sdk: "qualified-logical"})
                    job[category] = True if category == "platform_version_present" else values.get(operands[0], "other")
            jobs.append(job)
        return jobs
    except (UnicodeError, ValueError):
        raise Reject("plan-format") from None


def entry_hash(path, deadline):
    """Selected vendor entry: explicitly bounded 512MiB streaming observation."""
    try:
        info = path.lstat()
        def stable(value):
            return (value.st_dev, value.st_ino, value.st_mode, value.st_size,
                    value.st_mtime_ns, value.st_ctime_ns)
        require(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= 512 * 1024 * 1024, "identity")
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
        with os.fdopen(fd, "rb") as stream:
            require(stable(os.fstat(stream.fileno())) == stable(info), "identity")
            hashed = hashlib.sha256()
            total = 0
            while True:
                checkpoint(deadline)
                chunk = stream.read(1024 * 1024)
                if not chunk:
                    break
                total += len(chunk)
                require(total <= info.st_size, "identity")
                hashed.update(chunk)
            require(total == info.st_size and stable(os.fstat(stream.fileno())) == stable(info), "identity")
        return hashed.hexdigest(), total
    except OSError:
        raise Reject("identity") from None


def identity(run, observed, deadline=float("inf")):
    for key, expected in BASE.items():
        require(observed.get(key) == expected, "identity")
    compiler = Path(run(["/usr/bin/xcrun", "--toolchain", "XcodeDefault", "--find", "swiftc"]))
    sdk = Path(run(["/usr/bin/xcrun", "--sdk", "macosx", "--show-sdk-path"]))
    try:
        require(compiler == SWIFT and sdk.resolve(strict=True) == SDK.resolve(strict=True)
                and sdk.resolve().is_dir(), "identity")
    except OSError:
        raise Reject("identity") from None
    for path in (compiler, sdk):
        require(path.resolve().is_relative_to(DEV.resolve()), "identity")
    sha, size = entry_hash(compiler.resolve(strict=True), deadline)
    version = run([str(compiler), "--version"])
    require(0 < len(version.encode()) <= 2048 and all(c == "\n" or 32 <= ord(c) <= 126
                                                    for c in version), "identity")
    help_text = run([str(compiler), "-help"])
    require(all(re.search(r"(?<![\w-])" + re.escape(flag) + r"(?![\w-])", help_text)
                for flag in REQUIRED), "flags")
    return {"path": str(compiler), "hash_path": str(compiler.resolve()),
            "version": version, "sha256": sha, "size": size}, SDK


def artifact(executable, plist, deadline=float("inf"), out=None):
    if out is None:
        out = {}
    out["artifact_predicate"] = "file-mode-bounds"
    out["artifact_sdk_version"] = None
    checkpoint(deadline)
    try:
        data = regular(executable, 32 * 1024 * 1024, 0o700, deadline)
    except Reject as exc:
        if exc.code == "timeout":
            raise
        raise Reject("artifact") from None
    except OSError:
        raise Reject("artifact") from None
    out["artifact_predicate"] = "header-length"
    require(len(data) >= 32, "artifact")
    out["artifact_predicate"] = "header-fields"
    magic, cpu, _, kind, count, size, _, _ = struct.unpack_from("<8I", data)
    require(magic == 0xFEEDFACF and cpu == 0x100000C and kind == 2
            and 0 < count <= 4096 and 8 * count <= size <= len(data) - 32, "artifact")
    offset = 32
    build = 0
    segments = []
    entry = None
    for _ in range(count):
        checkpoint(deadline)
        out["artifact_predicate"] = "command-header"
        require(offset + 8 <= 32 + size, "artifact")
        command, length = struct.unpack_from("<2I", data, offset)
        out["artifact_predicate"] = "command-length"
        require(length >= 8 and length % 8 == 0 and offset + length <= 32 + size, "artifact")
        if command == 0x32:
            out["artifact_predicate"] = "build-length"
            require(length >= 24, "artifact")
            out["artifact_predicate"] = "build-fields"
            platform, minimum, sdk, tools = struct.unpack_from("<4I", data, offset + 8)
            major = sdk >> 16
            out["artifact_sdk_version"] = ({"major": major, "minor": (sdk >> 8) & 255,
                                            "patch": sdk & 255} if major <= 255 else None)
            out["artifact_build_mismatches"] = {"platform": platform != 1,
                "minimum": minimum != 0xF0000, "sdk": sdk != 0xF0500,
                "length": length != 24 + 8 * tools}
            require(platform == 1 and minimum == 0xF0000 and sdk == 0xF0500
                    and length == 24 + 8 * tools, "artifact")
            build += 1
        if command == 0x19:
            out["artifact_predicate"] = "segment-length"
            require(length >= 72, "artifact")
            out["artifact_predicate"] = "segment-bounds"
            _, _, _, vm, vm_size, file_at, file_size, maxprot, prot, sections, _ = struct.unpack_from("<II16sQQQQiiII", data, offset)
            require(length == 72 + 80 * sections and file_at + file_size <= len(data)
                    and file_size <= vm_size and 0 <= prot <= maxprot <= 7
                    and prot & ~maxprot == 0, "artifact")
            if file_size:
                out["artifact_predicate"] = "segment-overlap"
                require(all(file_at + file_size <= a or file_at >= z for a, z, _ in segments), "artifact")
                segments.append((file_at, file_at + file_size, prot))
            for index in range(sections):
                out["artifact_predicate"] = "section-vm"
                section = offset + 72 + 80 * index
                address, section_size, section_at = struct.unpack_from("<QQI", data, section + 32)
                flags = struct.unpack_from("<I", data, section + 64)[0]
                require(vm <= address <= vm + vm_size and section_size <= vm + vm_size - address, "artifact")
                if flags & 0xFF not in (1, 0xC, 0x12):
                    out["artifact_predicate"] = "section-file"
                    require(file_at <= section_at and section_at + section_size <= file_at + file_size, "artifact")
        if command == 0x80000028:
            out["artifact_predicate"] = "entry-command"
            require(length == 24 and entry is None, "artifact")
            entry, _ = struct.unpack_from("<QQ", data, offset + 8)
        offset += length
    out["artifact_predicate"] = "entry-bounds"
    require(offset == 32 + size and build == 1 and entry is not None
            and any(a <= entry < z and prot & 4 for a, z, prot in segments)
            and entry >= 32 + size, "artifact")
    try:
        out["artifact_predicate"] = "plist-read"
        metadata = plistlib.loads(regular(plist, 4096, 0o600, deadline))
    except (Reject, OSError, ValueError, plistlib.InvalidFileException):
        raise Reject("artifact") from None
    out["artifact_predicate"] = "plist-content"
    require(metadata == {"CFBundlePackageType": "APPL", "CFBundleExecutable": executable.name,
            "CFBundleIdentifier": "com.example.easynet.native-lab", "CFBundleName": "EasyNet Native Lab",
            "CFBundleVersion": "0.0.1", "CFBundleShortVersionString": "0.0.1",
            "LSMinimumSystemVersion": "15.0"}, "artifact")
    out["artifact_predicate"] = "passed"
    return {"sha256": digest(data), "size": len(data)}


def inventory(root, tops, deadline=float("inf"), exact_engine=None, entry_cap=2048, strict=False):
    entries = []
    total = 0
    def ancestors(path):
        values = []
        for ancestor in reversed((path, *path.parents)):
            info = ancestor.lstat()
            require(stat.S_ISDIR(info.st_mode) and not stat.S_ISLNK(info.st_mode)
                    and info.st_uid in (0, os.getuid()), "cleanup")
            values.append({"path": str(ancestor), "dev": info.st_dev, "inode": info.st_ino,
                           "uid": info.st_uid, "mode": info.st_mode})
        return values
    root = Path(root).absolute()
    root_ancestors = ancestors(root) if strict else None
    def visit(path):
        nonlocal total
        checkpoint(deadline)
        info = path.lstat()
        require(info.st_uid == os.getuid() and not stat.S_ISLNK(info.st_mode), "cleanup")
        require(stat.S_ISREG(info.st_mode) or stat.S_ISDIR(info.st_mode), "cleanup")
        total += info.st_size if stat.S_ISREG(info.st_mode) else 0
        require(len(entries) < entry_cap and total <= 128 * 1024 * 1024, "cleanup")
        entry = {"path": str(path.relative_to(root)), "inode": info.st_ino,
                 "type": "directory" if stat.S_ISDIR(info.st_mode) else "regular"}
        if strict:
            entry.update(dev=info.st_dev, uid=info.st_uid, mode=info.st_mode,
                         ancestors=ancestors(path.parent))
        entries.append(entry)
        if stat.S_ISREG(info.st_mode):
            if exact_engine is not None and path == exact_engine:
                require(path == root / "bin/sing-box", "cleanup")
                entry["sha256"] = engine_digest(path, deadline)
            else:
                entry["sha256"] = digest(regular(path, 32 * 1024 * 1024, deadline=deadline))
            entry["size"] = info.st_size
        else:
            for child in sorted(path.iterdir()):
                visit(child)
        if strict:
            after = path.lstat()
            require((after.st_dev, after.st_ino, after.st_mode, after.st_uid, after.st_size if stat.S_ISREG(after.st_mode) else None)
                    == (info.st_dev, info.st_ino, info.st_mode, info.st_uid, info.st_size if stat.S_ISREG(info.st_mode) else None)
                    and ancestors(path.parent) == entry["ancestors"], "cleanup")
    for top in sorted(tops):
        require(isinstance(top, str) and top and Path(top).parts == (top,) and top not in (".", ".."), "cleanup")
        visit(root / top)
    if strict: require(ancestors(root) == root_ancestors, "cleanup")
    return entries


def cleanup(root, owner, inode, expected, deadline=float("inf"), exact_engine=None, entry_cap=2048):
    checkpoint(deadline)
    require(not root.is_symlink(), "cleanup")
    info = root.lstat()
    require(info.st_uid == owner and info.st_ino == inode, "cleanup")
    current = inventory(root, sorted(p.name for p in root.iterdir()), deadline, exact_engine, entry_cap)
    require(current == expected, "cleanup")
    for entry in reversed(current):
        checkpoint(deadline)
        path = root / entry["path"]
        info = path.lstat()
        require(info.st_uid == owner and info.st_ino == entry["inode"], "cleanup")
        if entry["type"] == "directory":
            path.rmdir()
        else:
            path.unlink()
    root.rmdir()


def pure_record(text, record):
    """Accept only the finite pure-fixture record; retain no rejected output."""
    def pairs(items):
        obj = {}
        for key, value in items:
            require(key not in obj, "pure-test")
            obj[key] = value
        return obj
    def invalid(_):
        raise Reject("pure-test")
    try:
        require(record.get("bytes", [None, None])[1] == 0
                and type(record["bytes"][0]) is int and 0 <= record["bytes"][0] <= 1024
                and len(text.encode("utf-8")) <= 1024, "pure-test")
        obj = json.loads(text, object_pairs_hook=pairs, parse_constant=invalid)
        require(isinstance(obj, dict) and set(obj) == {"schema", "result", "tests", "failed_case"}
                and type(obj["schema"]) is int and obj["schema"] == 1
                and type(obj["tests"]) is int and 0 <= obj["tests"] <= 39, "pure-test")
        require((obj["result"] == "passed" and obj["tests"] == 39 and obj["failed_case"] is None)
                or (obj["result"] == "failed" and isinstance(obj["failed_case"], str)
                    and obj["failed_case"] in ("parse", "structure", "ports", "nonce", "refusal",
                                              "size", "endpoints", "whitespace")), "pure-test")
        return obj
    except (ValueError, TypeError, KeyError, IndexError, UnicodeError, RecursionError):
        raise Reject("pure-test") from None


def result():
    return {"schema": 1, "phase": "compile", "result": "rejected", "error": "source-mismatch",
            "feature": None, "workflow": None, "contract": None, "manifest": None,
            "run_token": None, "baseline": {}, "compiler": None, "sdk": None, "sources": {},
            "sdk_metadata": None, "sdk_metadata_stage": "not-run",
            "pure_test": None, "pure-test-executed": False,
            "driver_jobs": None, "artifact": None, "artifact_predicate": "not-run", "commands": [], "generated": None, "cleanup": "not-created",
            "primary-error": "none", "artifact_build_mismatches": None, "artifact_sdk_version": None,
            "external-effects": "trusted-vendor-not-denied", "candidate-executed": False,
            "gui": "not-run", "engine": "not-run", "ne": "not-run"}


def adoption(root, expected, deadline):
    require(sorted(p.name for p in root.iterdir()) == TOPS, "cleanup")
    current = inventory(root, TOPS, deadline)
    def fixed(items):
        return [item for item in items if item["path"].split("/")[0] in ("src", "result")
                or item["path"].endswith("/Info.plist")]
    require(fixed(current) == fixed(expected), "cleanup")
    return current


def build(repo, binding, permission=None):
    with Cancellation() as cancel:
        return build_owned(repo, binding, cancel, permission)


def build_owned(repo, binding, cancel, permission=None):
    out = result()
    whole = time.monotonic() + 180
    root = None
    expected = None
    try:
        require(isinstance(binding, dict), "source-mismatch")
        if (binding.get("grant"), binding.get("qualification")) == GUARDIAN_PAIR:
            return guardian_package(Path(repo), binding, cancel, whole, permission)
        require(binding.get("grant") != GUARDIAN_PAIR[0] and binding.get("qualification") != GUARDIAN_PAIR[1], "identity")
        diagnostic = binding.get("grant") == "one-driver-jobs-only"
        fixture = (binding.get("grant"), binding.get("qualification")) == INPUT_PAIR
        require((diagnostic and binding.get("qualification") == "sdk-driver-jobs-hosted19-v1")
                or (binding.get("grant") == "one-compile-only"
                    and binding.get("qualification") == "sdk-producer-hosted21-v1") or fixture, "identity")
        out["phase"] = "fixture-compile-test" if fixture else "driver-jobs" if diagnostic else "compile"
        data = sources(Path(repo), binding, whole - 4)
        out.update({name: binding[name] for name in ("feature", "workflow", "contract", "manifest")})
        out["sources"] = {name: digest(value) for name, value in data.items()}
        require((fixture or diagnostic or binding.get("grant") == "one-compile-only") and binding.get("python_verified") is True,
                "identity")  # Trusted pre-import launcher must independently enforce both.
        token = uuid.uuid4().hex
        parent = Path("/private/tmp")
        require(parent.resolve() == parent and not parent.is_symlink(), "cleanup")
        root = parent / ("easynet-qb-build-" + token)
        root.mkdir(mode=0o700)
        owner, inode = root.stat().st_uid, root.stat().st_ino
        out["run_token"] = token
        checkpoint(whole - 4, cancel)
        for name in ("src", "tmp", "module-cache", "app", "result", "app/EasyNetNativeLab.app",
                     "app/EasyNetNativeLab.app/Contents", "app/EasyNetNativeLab.app/Contents/MacOS"):
            (root / name).mkdir(mode=0o700)
        staged = [("Tests/LifecycleTests.swift" if fixture else "Host.swift", root / "src/Host.swift",
                   16384 if fixture else 8192),
                  ("Info.plist", root / "app/EasyNetNativeLab.app/Contents/Info.plist", 8192)]
        if fixture:
            staged.append(("Lifecycle.swift", root / "src/Lifecycle.swift", 12288))
        for name, target, maximum in staged:
            fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
            with os.fdopen(fd, "wb") as stream:
                stream.write(data[f"{P}/{name}"])
            checkpoint(whole - 4, cancel)
            require(digest(regular(target, maximum, 0o600, whole - 4)) == digest(data[f"{P}/{name}"]), "source-mismatch")
        expected = inventory(root, sorted(p.name for p in root.iterdir()), whole - 4)
        env = environment(root)
        def run(argv, budget=14, hook=None):
            nonlocal expected
            checkpoint(whole - 4, cancel)
            require(expected is not None, "cleanup")
            try:
                return capture(argv, root, env, whole, budget, out["commands"], cancel, hook)
            finally:
                record = out["commands"][-1] if out["commands"] else {}
                if record.get("reaped") and record.get("drained") and record.get("fd_closed"):
                    try:
                        expected = adoption(root, expected, whole - 1)
                    except Reject:
                        expected = None  # Preserve primary capture error; retain tree.
                else:
                    expected = None
        observed = {"os": run(["/usr/bin/sw_vers", "-productVersion"]),
                    "build": run(["/usr/bin/sw_vers", "-buildVersion"]),
                    "arch": run(["/usr/bin/uname", "-m"]),
                    "xcode": run([str(DEV / "usr/bin/xcodebuild"), "-version"]),
                    "sdk_version": run(["/usr/bin/xcrun", "--sdk", "macosx", "--show-sdk-version"]),
                    "image_os": os.environ.get("ImageOS"), "image_version": os.environ.get("ImageVersion")}
        require(all(observed.get(k) == v for k, v in BASE.items()), "identity")
        out["baseline"] = dict(BASE)
        compiler, sdk = identity(run, observed, whole - 4)
        out["compiler"], out["sdk"] = compiler, {"path": str(sdk), "version": "15.5"}
        out["sdk_metadata_stage"] = "preflight"
        try:
            out["sdk_metadata"] = read_sdk_metadata(sdk, whole - 4)
        except Reject as exc:
            refused_stage = getattr(exc, "metadata_stage", None)
            if isinstance(refused_stage, str) and refused_stage in ("not-run", "preflight", "qualified",
                    "path", "open", "stability", "json", "limits", "version", "canonical-name", "maximum", "map"):
                out["sdk_metadata_stage"] = refused_stage
            raise
        out["sdk_metadata_stage"] = "qualified"
        env["SDKROOT"] = str(sdk)
        executable = root / "app/EasyNetNativeLab.app/Contents/MacOS/EasyNetNativeLab"
        argv = [compiler["path"], "-parse-as-library", "-emit-executable", "-swift-version", "6", "-Onone",
             "-target", "arm64-apple-macosx15.0", "-sdk", str(sdk), "-module-cache-path",
             str(root / "module-cache"), "-module-name", "EasyNetNativeLab", "-framework", "SwiftUI",
             "-framework", "AppKit", "-framework", "Foundation", str(root / "src/Host.swift"),
             "-o", str(executable)]
        if fixture:
            argv.insert(-2, str(root / "src/Lifecycle.swift"))
        planned = run(argv + (["-driver-print-jobs"] if diagnostic else []), 120)
        if diagnostic:
            require(expected is not None, "cleanup")
            observations = driver_jobs(planned, str(sdk), str(sdk.resolve(strict=True)))
            checkpoint(whole - 4, cancel)
            out.update(result="planned", error="none", driver_jobs=observations)
            return out
        if fixture:
            require(expected is not None, "cleanup")
        out["artifact_predicate"] = "file-preflight"
        try:
            regular(executable, 32 * 1024 * 1024, deadline=whole - 4)
        except (Reject, OSError):
            raise Reject("artifact") from None
        os.chmod(executable, 0o700, follow_symlinks=False)
        artifact_info = executable.lstat() if fixture else None
        out["artifact"] = artifact(executable, root / "app/EasyNetNativeLab.app/Contents/Info.plist", whole - 4, out)
        out["generated"] = digest(json.dumps(inventory(root, ["tmp", "module-cache", "app"], whole - 4),
                                            sort_keys=True, separators=(",", ":")).encode())
        expected = inventory(root, sorted(p.name for p in root.iterdir()), whole - 4)
        checkpoint(whole - 4, cancel)
        if fixture:
            require(expected is not None, "cleanup")
            accepted_entry = next(item for item in expected if item["path"] == str(executable.relative_to(root)))
            expected = adoption(root, expected, whole - 4)
            try:
                require(executable.lstat().st_ino == accepted_entry["inode"] == artifact_info.st_ino
                        and executable.lstat().st_dev == artifact_info.st_dev, "artifact")
                accepted = regular(executable, 32 * 1024 * 1024, 0o700, whole - 4)
                require(executable.lstat().st_ino == accepted_entry["inode"]
                        and len(accepted) == out["artifact"]["size"]
                        and digest(accepted) == out["artifact"]["sha256"], "artifact")
            except (OSError, Reject) as exc:
                raise Reject("timeout" if isinstance(exc, Reject) and exc.code == "timeout" else "artifact") from None
            try:
                text = run([str(executable)])
            except Reject as exc:
                raise Reject("pure-test" if exc.code in ("tool-unavailable", "identity") else exc.code) from None
            record = out["commands"][-1]
            require(all(record.get(key) is True for key in ("reaped", "drained", "fd_closed")), "cleanup")
            out["pure-test-executed"] = True
            out["pure_test"] = pure_record(text, record)
            require(out["pure_test"]["result"] == "passed", "pure-test")
            require(expected is not None, "cleanup")
            expected = adoption(root, expected, whole - 4)
        out.update(result="tested" if fixture else "compiled", error="none")
    except Reject as exc:
        out.update(result="rejected" if exc.code in ("source-mismatch", "identity", "flags") else "failed",
                   error=exc.code)
    except (Exception, KeyboardInterrupt):
        out.update(result="failed", error="internal")
    finally:
        if root is not None:
            try:
                require(expected is not None, "cleanup")
                cleanup(root, owner, inode, expected, whole)
                out["cleanup"] = "removed"
            except Exception:
                out.update(result="failed", **{"primary-error": out["error"]}, error="cleanup", cleanup="retained")
    return out


def c26_encode(value):
    data = (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True) + "\n").encode("ascii")
    require(len(data) <= 4096 and b"\\" not in data, "reap_unproved")
    return data


def c26_frame(data, token, generation, s_pid, b_pid, uid):
    def pairs(items):
        obj = {}
        for key, value in items:
            require(key not in obj, "reap_unproved"); obj[key] = value
        return obj
    def bad_number(_): raise Reject("reap_unproved")
    def integer(n, low, high): return type(n) is int and low <= n < high
    require(integer(generation, 1, 4) and integer(uid, 0, 1 << 32) and integer(s_pid, 2, 1 << 31) and integer(b_pid, 2, 1 << 31)
            and isinstance(data, bytes) and 0 < len(data) <= 4096 and data.endswith(b"\n")
            and data.count(b"\n") == 1 and data.isascii() and b"\\" not in data, "reap_unproved")
    try: value = json.loads(data, object_pairs_hook=pairs, parse_float=bad_number, parse_constant=bad_number)
    except (ValueError, UnicodeError, TypeError): raise Reject("reap_unproved") from None
    require(isinstance(value, dict) and set(value) == {"v", "run", "generation", "kind", "owners"}
            and type(value["v"]) is int and value["v"] == 1 and value["run"] == token
            and isinstance(token, str) and re.fullmatch(r"[0-9a-f]{32}", token)
            and integer(value["generation"], 1, 4) and value["generation"] == generation
            and value["kind"] in ("registered", "terminal") and isinstance(value["owners"], dict)
            and set(value["owners"]) == {"S", "G", "E", "H", "echo"} and data == c26_encode(value), "reap_unproved")
    owners = value["owners"]
    for owner in owners.values():
        require(isinstance(owner, dict) and set(owner) == {"birth", "wait", "closed", "absence", "observations", "state"}
                and type(owner["closed"]) is bool and type(owner["absence"]) is bool and isinstance(owner["observations"], list)
                and (owner["wait"] is None or integer(owner["wait"], 0, 1 << 31)), "reap_unproved")
        birth = owner["birth"]
        require(isinstance(birth, dict) and set(birth) == {"pid", "parent", "uid", "group", "session", "seconds", "micros", "status"}
                and all(integer(birth[k], 2, 1 << 31) for k in ("pid", "parent", "group", "session"))
                and integer(birth["uid"], 0, 1 << 32) and birth["uid"] == uid and integer(birth["status"], 0, 1 << 32)
                and integer(birth["seconds"], 1, 1 << 64) and integer(birth["micros"], 0, 1000000), "reap_unproved")
    births = {r: o["birth"] for r, o in owners.items()}; g_pid = births["G"]["pid"]
    require(len({b["pid"] for b in births.values()}) == 5 and births["S"]["pid"] == s_pid and births["S"]["parent"] == b_pid
            and births["S"]["group"] == s_pid and all(b["session"] == s_pid for b in births.values())
            and all(births[r]["parent"] == s_pid for r in ("G", "H", "echo"))
            and births["G"]["group"] == g_pid and births["E"]["parent"] == g_pid and births["E"]["group"] == g_pid
            and all(births[r]["group"] == s_pid for r in ("H", "echo")), "reap_unproved")
    for role, owner in owners.items():
        observations = owner["observations"]
        if value["kind"] == "registered":
            require(owner["wait"] is None and owner["closed"] is False and owner["absence"] is False and observations == []
                    and owner["state"] in (("registered", "ready") if role == "E" else ("registered",)), "reap_unproved")
        else:
            require(owner["state"] == "terminal", "reap_unproved")
            if role == "E":
                require(owner["wait"] is not None and owner["closed"] is True and owner["absence"] is False and len(observations) == 1, "reap_unproved")
                obs = observations[0]
                require(isinstance(obs, dict) and set(obs) == {"kind", "pid", "status", "drained", "bytes", "close_results"}
                        and obs["kind"] == "direct_reap" and type(obs["pid"]) is int and obs["pid"] == births[role]["pid"]
                        and type(obs["status"]) is int and obs["status"] == owner["wait"] and obs["drained"] is True
                        and isinstance(obs["bytes"], list) and len(obs["bytes"]) == 2 and all(integer(n, 0, 65537) for n in obs["bytes"])
                        and isinstance(obs["close_results"], list) and len(obs["close_results"]) == 4, "reap_unproved")
                results = obs["close_results"]
                require(all(isinstance(c, dict) and set(c) == {"fd", "rc"} and type(c["fd"]) is int and type(c["rc"]) is int
                            and c["rc"] == 0 for c in results) and {c["fd"] for c in results} == {7,8,9,10}, "reap_unproved")
            elif role in ("H", "echo"):
                require(owner["wait"] is None and owner["closed"] is True and owner["absence"] is True and len(observations) == 2, "reap_unproved")
                for obs in observations:
                    require(isinstance(obs, dict) and set(obs) == {"kind", "at_ms", "pid", "pidinfo_rc", "pidinfo_errno", "pgid_rc", "pgid_errno"}
                            and obs["kind"] == "absence" and integer(obs["at_ms"], 0, 1 << 53)
                            and all(type(obs[k]) is int for k in ("pid", "pidinfo_rc", "pidinfo_errno", "pgid_rc", "pgid_errno"))
                            and obs["pid"] == births[role]["pid"] and obs["pidinfo_rc"] == 0 and obs["pidinfo_errno"] == errno.ESRCH
                            and obs["pgid_rc"] == -1 and obs["pgid_errno"] == errno.ESRCH, "reap_unproved")
                require(observations[1]["at_ms"] - observations[0]["at_ms"] >= 10, "reap_unproved")
            else:
                require(owner["wait"] is None and owner["closed"] is False and owner["absence"] is False and observations == [], "reap_unproved")
    return value


class C26WaitReceipt(tuple):
    __slots__ = ()
    def __new__(cls, proc, status):
        require(type(status) is int and -(1 << 31) <= status < (1 << 31)
                and type(proc.returncode) is int and proc.returncode == status, "reap_unproved")
        return tuple.__new__(cls, (proc, proc.pid, status))
    proc = property(lambda self: self[0])
    pid = property(lambda self: self[1])
    status = property(lambda self: self[2])


class GuardianCaptureHook:
    """B's closed C26 channels; no orphan wait, birth ABI or G-group signal."""
    def __init__(self, token, generation, deadline, integrated=None):
        self.integrated = integrated; self._actual_wait = None; self._packet_raw = None; self._packet_record = None
        self.token, self.generation, self.deadline = token, generation, deadline
        self.owned_fds, self.original_fds, self.close_results, self.close_errors, self.closed_fds = [], [], [], [], []
        self.fd_closed_proved = False
        def close_owned(fd):
            if fd not in self.owned_fds: return
            self.owned_fds.remove(fd)
            try: os.close(fd); self.closed_fds.append(fd); rc = 0
            except OSError as error: self.close_errors.append(error.errno); rc = -1
            self.close_results.append({"fd": fd, "rc": rc})
            self.fd_closed_proved = not self.owned_fds and not self.close_errors
        self.close_owned = close_owned
        try:
            self.reg_r, self.reg_w = os.pipe(); self.owned_fds.extend((self.reg_r, self.reg_w))
            self.term_r, self.term_w = os.pipe(); self.owned_fds.extend((self.term_r, self.term_w))
            self.ack_r, self.ack_w = os.pipe(); self.owned_fds.extend((self.ack_r, self.ack_w))
            self.original_fds = self.owned_fds.copy()
            require(len(set(self.owned_fds)) == 6 and all(type(fd) is int and fd >= 3 for fd in self.owned_fds), "cleanup")
            for fd in self.original_fds: os.set_blocking(fd, False)
        except Exception as error:
            for fd in list(dict.fromkeys(self.owned_fds)): close_owned(fd)
            error.resource_proof = {"closed": self.closed_fds, "errors": self.close_errors, "remaining": self.owned_fds}
            raise
        self.pass_fds = (self.reg_w, self.term_w, self.ack_r)
        self.buffers = {self.reg_r: bytearray(), self.term_r: bytearray()}; self.eof = set()
        self.frames, self.wire_bytes, self.registration, self.owners, self.terminal, self.proc = 0, 0, None, None, None, None
        self.ack_pending, self.acked, self.ready, self.closed, self.verified = b"", False, False, False, False
        self.killed, self.kill_at, self.group_killed, self.absence_samples = False, None, False, {}
        self.registration_bytes, self.terminal_bytes, self.sample_bytes, self.wait_receipt = None, None, None, None
    def environment(self, env):
        require(not any(k.startswith("EASYNET_C26_") for k in env), "reap_unproved")
        return dict(env, EASYNET_C26_REG=str(self.reg_w), EASYNET_C26_TERMINAL=str(self.term_w), EASYNET_C26_ACK=str(self.ack_r))
    def bind(self, proc):
        self.proc = proc  # Direct handle retained even if a child-endpoint close fails.
        while self.pass_fds:
            fd, *remaining = self.pass_fds; self.pass_fds = tuple(remaining); self.close_owned(fd)
            require(not self.close_errors, "cleanup")
    def close(self):
        if self.closed: return
        self.closed = True
        for fd in list(dict.fromkeys(self.owned_fds)): self.close_owned(fd)
        self.pass_fds = ()
    def parse(self, data):
        require(self.proc is not None, "reap_unproved")
        return c26_frame(data, self.token, self.generation, self.proc.pid, os.getpid(), os.getuid())
    def leader(self):
        require(self.proc is not None and self.proc.returncode is None and os.getpgid(self.proc.pid) == self.proc.pid
                and os.getsid(self.proc.pid) == self.proc.pid and signal.getsignal(signal.SIGCHLD) == signal.SIG_DFL, "reap_unproved")
    def flush_ack(self):
        if not self.ack_pending: return
        try: count = os.write(self.ack_w, self.ack_pending)
        except (BlockingIOError, InterruptedError): return
        require(type(count) is int and 0 < count <= len(self.ack_pending), "reap_unproved")
        self.ack_pending = self.ack_pending[count:]
        if not self.ack_pending: self.acked = True
    def accept(self, fd, frame):
        value = self.parse(frame)
        if fd == self.reg_r:
            require(value["kind"] == "registered", "reap_unproved")
            if self.registration is None:
                require(all(o["state"] == "registered" for o in value["owners"].values()), "reap_unproved")
                self.leader(); self.registration = value; self.owners = value["owners"]; self.registration_bytes = bytes(frame)
                self.ack_pending = frame
            else:
                require(self.acked and not self.ready and not self.killed and value["owners"]["E"]["state"] == "ready"
                        and all(value["owners"][r]["birth"] == self.owners[r]["birth"] for r in self.owners), "reap_unproved")
                self.leader(); self.ready = True
                os.kill(self.proc.pid, signal.SIGKILL); self.killed = True; self.kill_at = time.monotonic()
                os.killpg(self.proc.pid, signal.SIGTERM)
        else:
            require(fd == self.term_r and value["kind"] == "terminal" and self.terminal is None and self.killed and self.ready
                    and self.owners is not None and all(value["owners"][r]["birth"] == self.owners[r]["birth"] for r in self.owners), "reap_unproved")
            self.terminal = value; self.terminal_bytes = bytes(frame)
        require(self.frames <= 8 and self.wire_bytes <= 32768, "reap_unproved")
    def tick(self):
        checkpoint(self.deadline); self.flush_ack()
        for fd, buffered in self.buffers.items():
            if fd in self.eof: continue
            try: data = os.read(fd, 4096)
            except (BlockingIOError, InterruptedError): continue
            require(isinstance(data, bytes), "reap_unproved")
            if not data:
                require(not buffered and (self.terminal is not None if fd == self.term_r else self.ready), "reap_unproved")
                self.eof.add(fd); continue
            self.wire_bytes += len(data); buffered.extend(data)
            require(len(buffered) <= 8192 and self.wire_bytes <= 32768, "reap_unproved")
            while b"\n" in buffered:
                line, _, remainder = buffered.partition(b"\n"); buffered[:] = remainder; self.frames += 1
                self.accept(fd, bytes(line) + b"\n")
            require(len(buffered) < 4096, "reap_unproved")
        self.flush_ack()
        if self.killed and time.monotonic() >= self.kill_at + 2 and not self.group_killed:
            self.leader(); os.killpg(self.proc.pid, signal.SIGKILL); self.group_killed = True
    def before_reap(self):
        if self.verified: return
        require(self.ready and self.killed and self.acked and self.terminal is not None and self.term_r in self.eof and self.reg_r in self.eof, "reap_unproved")
        samples = {r: [] for r in ("H", "echo", "G")}
        for attempt in range(2):
            checkpoint(self.deadline)
            for role in samples:
                pid = self.owners[role]["birth"]["pid"]; codes = []
                for observe in (os.getpgid, os.getsid):
                    try: observe(pid)
                    except OSError as error: require(error.errno == errno.ESRCH, "reap_unproved"); codes.append(error.errno)
                    else: raise Reject("reap_unproved")
                instant = time.monotonic()
                require(type(instant) in (int, float) and math.isfinite(instant) and 0 <= instant*1000 < 1 << 53, "reap_unproved")
                samples[role].append(dict(at_ms=int(instant*1000), pid=pid, pgid_errno=codes[0], sid_errno=codes[1]))
            if attempt == 0: checkpoint(self.deadline); time.sleep(0.01)
        require(all(s[1]["at_ms"] - s[0]["at_ms"] >= 10 for s in samples.values()), "reap_unproved")
        self.absence_samples, self.verified = samples, True
        self.sample_bytes = json.dumps(samples, sort_keys=True, separators=(",", ":")).encode()
    def record_wait(self, proc, status):
        require(proc is self.proc and self.verified and self.wait_receipt is None, "reap_unproved")
        self.wait_receipt = C26WaitReceipt(proc, status); self._actual_wait = self.wait_receipt
    def publish(self, record, stdout=None):
        receipt = self.wait_receipt
        require(type(self) is GuardianCaptureHook and type(receipt) is C26WaitReceipt and receipt.proc is self.proc
                and type(receipt.pid) is int and receipt.pid == self.proc.pid and type(receipt.status) is int
                and -(1 << 31) <= receipt.status < (1 << 31) and type(self.proc.returncode) is int
                and type(record.get("exit")) is int and record["exit"] == self.proc.returncode == receipt.status
                and self.verified is True and self.ready is True and self.killed is True and self.acked is True
                and self.reg_r in self.eof and self.term_r in self.eof and self.closed is True and self.fd_closed_proved is True and record.get("reaped") is True
                and record.get("drained") is True and record.get("fd_closed") is True and not self.close_errors, "reap_unproved")
        registration = self.parse(self.registration_bytes); terminal = self.parse(self.terminal_bytes)
        require(registration == self.parse(c26_encode(self.registration)) and terminal == self.parse(c26_encode(self.terminal)) and registration["kind"] == "registered"
                and all(o["state"] == "registered" for o in registration["owners"].values())
                and json.dumps(registration["owners"], sort_keys=True, separators=(",", ":")) == json.dumps(self.owners, sort_keys=True, separators=(",", ":"))
                and terminal["kind"] == "terminal"
                and all(terminal["owners"][r]["birth"] == self.owners[r]["birth"] for r in self.owners), "reap_unproved")
        require(isinstance(self.sample_bytes, bytes), "reap_unproved")
        samples = json.loads(self.sample_bytes)
        require(json.dumps(self.absence_samples, sort_keys=True, separators=(",", ":")).encode() == self.sample_bytes and isinstance(samples, dict) and set(samples) == {"H","echo","G"}, "reap_unproved")
        for role, pair in samples.items():
            require(isinstance(pair, list) and len(pair) == 2, "reap_unproved")
            for sample in pair:
                require(isinstance(sample, dict) and set(sample) == {"at_ms","pid","pgid_errno","sid_errno"}
                        and all(type(n) is int for n in sample.values()) and 0 <= sample["at_ms"] < 1 << 53
                        and sample["pid"] == self.owners[role]["birth"]["pid"]
                        and sample["pgid_errno"] == sample["sid_errno"] == errno.ESRCH, "reap_unproved")
            require(pair[1]["at_ms"]-pair[0]["at_ms"] >= 10, "reap_unproved")
        require(len(self.original_fds) == len(self.close_results) == 6 and len(set(self.original_fds)) == 6
                and all(type(fd) is int and fd >= 3 for fd in self.original_fds)
                and all(isinstance(c, dict) and set(c) == {"fd","rc"} and type(c["fd"]) is int
                        and type(c["rc"]) is int and c["rc"] == 0 for c in self.close_results)
                and {c["fd"] for c in self.close_results} == set(self.original_fds), "reap_unproved")
        value = dict(v=1, run=self.token, generation=self.generation, disposition="channel-evidence-only", runtimeEligible=False,
                     registration=registration, terminal=terminal, B=dict(pid=os.getpid(), uid=os.getuid(), s_pid=receipt.pid,
                     s_wait=receipt.status, s_reaped=True, drained=True, fd_results=[dict(c) for c in self.close_results], absence_samples=samples))
        require(len((json.dumps(value, sort_keys=True, separators=(",", ":"))+"\n").encode()) <= 16384, "reap_unproved")
        if self.integrated is not None:
            require(receipt is self._actual_wait,"reap_unproved")
            if self._packet_raw is None:
                require(type(stdout) is bytes and 0 < len(stdout) <= 65536,"reap_unproved"); self._packet_raw,self._packet_record = stdout,record
            require(record is self._packet_record and (stdout is None or stdout is self._packet_raw),"reap_unproved")
            packet = guardian_normal_json(self._packet_raw,65536); ctx,cases,fixture_hash,context_hash,config_hash,controller = self.integrated
            require(set(packet) == {"v","kind","run","generation","caseIndex","fixtureHash","contextHash","engineConfigHash","effects"}
                    and type(packet["v"]) is int and packet["v"] == 2 and packet["kind"] == "c26-effects" and packet["run"] == self.token
                    and type(packet["generation"]) is int and packet["generation"] == self.generation and type(packet["caseIndex"]) is int
                    and packet["caseIndex"] == ctx["caseIndex"] and packet["fixtureHash"] == fixture_hash and packet["contextHash"] == context_hash
                    and packet["engineConfigHash"] == config_hash,"reap_unproved")
            require(type(controller) is GuardianPublicationController,"producer-blocked"); controller.admit_tool(json.loads(controller._tool_current))
            births = [o["birth"] for o in value["registration"]["owners"].values()]
            guardian_effects(packet["effects"],cases[ctx["caseIndex"]],births,json.loads(controller._symbol_current),value,self.deadline,self.token,self.generation,controller)
            self.effects = packet["effects"]; self.preloss_hash = digest(self._packet_raw)
        return value


# One additional pair in the existing driver. The source-only binding never matches it.
GUARDIAN_PAIR = ("one-guardian-control-suite", "native-guardian-hosted-v1")
GUARDIAN_CONTRACT = "docs/planning/poc/client-framework/native-guardian-sandbox-contract.md"
GUARDIAN_FILES = {**INPUT_FILES, f"{P}/build.py": 303104, f"{P}/Tests/test_build.py": 270336,
                  f"{P}/Guardian.swift": 270336, f"{P}/Tests/GuardianTests.swift": 131072}
ENGINE_SIZE = 83818578
ENGINE_SHA = "d652879eed7e38b866fa980bc2e119dcdb13968fe5e6583670293a258686d0e7"
ARCHIVE_SIZE = 29161521
ARCHIVE_SHA = "925c5382eca8492b0150f868a6db20b18290a38700e621724b3703fd453e032d"
MEMBERS = (
    ("sing-box-1.14.2-darwin-arm64", "directory", 0, 0o755, None),
    ("sing-box-1.14.2-darwin-arm64/LICENSE", "regular", 791, 0o644,
     "650d5e3b99a446fb38e820fa87a49562e0c79eab868fff58618ac487a58e554c"),
    ("sing-box-1.14.2-darwin-arm64/sing-box", "regular", ENGINE_SIZE, 0o755, ENGINE_SHA))


def streaming_digest(path, maximum, deadline, expected_size=None):
    checkpoint(deadline)
    path = Path(path).absolute()
    require(all(not part.is_symlink() for part in (path, *path.parents)), "identity")
    before = path.lstat()
    require(stat.S_ISREG(before.st_mode) and 0 < before.st_size <= maximum
            and (expected_size is None or before.st_size == expected_size), "identity")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    try:
        require(os.fstat(fd) == before, "identity")
        hashed, count = hashlib.sha256(), 0
        while True:
            checkpoint(deadline)
            data = os.read(fd, 65536)
            if not data:
                break
            count += len(data)
            require(count <= maximum, "overflow")
            hashed.update(data)
        require(count == before.st_size and os.fstat(fd) == before and path.lstat() == before, "identity")
        return hashed.hexdigest()
    finally:
        os.close(fd)


def engine_digest(path, deadline):
    require(Path(path).name == "sing-box" and Path(path).parent.name == "bin", "identity")
    value = streaming_digest(path, ENGINE_SIZE, deadline, ENGINE_SIZE)
    require(value == ENGINE_SHA, "identity")
    return value


def guardian_stage_eligibility(binding, receipt, accepted):
    """Dormant admission only; accepted must be independently pinned before import."""
    err = "producer-blocked"
    def keys(value, names):
        require(type(value) is dict and set(value) == set(names.split()), err)
    def hash_value(value):
        require(type(value) is str and re.fullmatch(r"[0-9a-f]{64}", value), err)
    def encode(value):
        return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("ascii")
    fields = "schema stage sourceManifest targetSha256 toolSha256 symbolSha256 profiles matrixSha256 schedule names receiptSha256 reviewSha256 extract"
    identities = "sourceManifest targetSha256 toolSha256 symbolSha256 profiles matrixSha256 schedule names".split()
    require(type(binding) is dict and "hosted_stage" in binding, err)
    stage = binding["hosted_stage"]
    for value in (stage, accepted):
        keys(value, fields)
        require(type(value["schema"]) is int and value["schema"] == 1
                and type(value["stage"]) is str and value["stage"] in ("controls", "engine"), err)
        for name in identities[:4] + ["matrixSha256"]: hash_value(value[name])
        require(value["matrixSha256"] == GUARDIAN_MATRIX_SHA
                and type(value["schedule"]) is str and value["schedule"] == GUARDIAN_SCHEDULE, err)
        profiles = value["profiles"]; names = value["names"]
        require(type(profiles) is dict and len(profiles) == 56, err)
        for path, sha in profiles.items():
            require(type(path) is str and re.fullmatch(r"profiles/[a-z0-9-]{1,80}\.sb", path), err)
            hash_value(sha)
        require(type(names) is list and len(names) == 52
                and all(type(n) is str and re.fullmatch(r"[a-z0-9-]{1,64}", n) for n in names)
                and len(set(names)) == 52, err)
        require(set(profiles) == {"profiles/"+n+".sb" for n in ("guardian", "host", "engine", "echo")}
                | {"profiles/probe-"+n+".sb" for n in names}, err)
        if value["stage"] == "controls":
            require(all(value[k] is None for k in ("receiptSha256", "reviewSha256", "extract")), err)
        else:
            hash_value(value["receiptSha256"]); hash_value(value["reviewSha256"])
            grant = value["extract"]
            keys(grant, "archiveSize archiveSha256 binarySize binarySha256 memberManifestSha256 remaining")
            for name in ("archiveSha256", "binarySha256", "memberManifestSha256"): hash_value(grant[name])
            require(all(type(grant[k]) is int for k in ("archiveSize", "binarySize", "remaining"))
                    and (grant["archiveSize"], grant["binarySize"], grant["remaining"]) == (ARCHIVE_SIZE, ENGINE_SIZE, 1)
                    and (grant["archiveSha256"], grant["binarySha256"]) == (ARCHIVE_SHA, ENGINE_SHA)
                    and grant["memberManifestSha256"] == digest(encode(MEMBERS)), err)
    require(stage == accepted, err)
    if stage["stage"] == "controls":
        require(receipt is None, err)
        return "controls"
    keys(receipt, "schema stage sourceManifest targetSha256 toolSha256 symbolSha256 profiles matrixSha256 schedule names epochCount reportSha256 cleanup")
    require(type(receipt["schema"]) is int and receipt["schema"] == 1
            and type(receipt["stage"]) is str and receipt["stage"] == "controls"
            and type(receipt["epochCount"]) is int and receipt["epochCount"] == 52
            and type(receipt["cleanup"]) is str and receipt["cleanup"] == "removed", err)
    hash_value(receipt["reportSha256"])
    # Canonical-byte equality also rejects bool/int aliases and non-JSON container types.
    for name in identities:
        require(type(receipt[name]) is type(accepted[name]) and receipt[name] == accepted[name], err)
    require(all(type(k) is str and type(v) is str for k,v in receipt["profiles"].items())
            and all(type(n) is str for n in receipt["names"]), err)
    raw = encode(receipt)
    require(len(raw) <= 32768 and digest(raw) == accepted["receiptSha256"], err)
    return "engine"


def guardian_sources(repo, binding, deadline):
    require(binding.get("schema") == 1 and binding.get("status") == "frozen"
            and (binding.get("grant"), binding.get("qualification")) == GUARDIAN_PAIR
            and binding.get("python_verified") is True and binding.get("preimport_verified") is True
            and binding.get("checkout") == binding.get("feature")
            and re.fullmatch(r"[0-9a-f]{40}", binding.get("feature", "")), "source-mismatch")
    manifest = binding.get("sources")
    require(isinstance(manifest, dict) and set(manifest) == set(GUARDIAN_FILES), "source-mismatch")
    require(digest(json.dumps(manifest, sort_keys=True, separators=(",", ":")).encode()) == binding.get("manifest"), "source-mismatch")
    data = {}
    for name, cap in GUARDIAN_FILES.items():
        item = manifest[name]
        require(isinstance(item, dict) and set(item) == {"sha256", "size", "mode", "type"}
                and item["mode"] == 0o644 and item["type"] == "regular", "source-mismatch")
        data[name] = regular(repo / name, cap, 0o644, deadline)
        require(len(data[name]) == item["size"] and digest(data[name]) == item["sha256"], "source-mismatch")
    require(digest(data[".github/workflows/g0-client-native-build.yml"]) == binding.get("workflow"), "source-mismatch")
    require(digest(regular(repo / GUARDIAN_CONTRACT, 32768, 0o644, deadline)) == binding.get("guardian_contract"), "source-mismatch")
    return data


def expanded_guardian_cases(text):
    # Source syntax is deliberately explicit; no executable candidate import.
    cases = re.findall(r'\.init\(row:"(C[0-9]{2})",name:"([a-z0-9-]+)",action:"([a-z0-9-]+)",engine:(true|false)\)', text)
    require(cases and len({item[1] for item in cases}) == len(cases)
            and {item[0] for item in cases} == {f"C{i:02d}" for i in range(1, 33)}, "source-mismatch")
    return [{"row": row, "name": name, "action": action, "engine": engine == "true"}
            for row, name, action, engine in cases]


def sandbox_tool_metadata(value):
    require(isinstance(value, dict) and set(value) == {"identityMode", "path", "identity", "sha256", "requirement",
            "identifier", "cdhash", "flags", "platformIdentifier"}, "identity")
    require(value["identityMode"] == "trusted-vendor-bootstrap" and value["path"] == "/usr/bin/sandbox-exec"
            and value["requirement"] == "anchor apple" and re.fullmatch(r"[0-9a-f]{64}", value["sha256"])
            and isinstance(value["identifier"], str) and 1 <= len(value["identifier"]) <= 128
            and all(32 <= ord(char) < 127 for char in value["identifier"])
            and re.fullmatch(r"(?:[0-9a-f]{2}){1,64}", value["cdhash"])
            and type(value["flags"]) is int and 0 <= value["flags"] <= 0xffffffff
            and (value["platformIdentifier"] is None or type(value["platformIdentifier"]) is int
                 and 0 <= value["platformIdentifier"] <= 0xffffffff), "identity")
    identity = value["identity"]
    require(isinstance(identity, dict) and identity.get("uid") == 0 and type(identity.get("mode")) is int
            and identity["mode"] & 0o022 == 0 and stat.S_ISREG(identity["mode"])
            and type(identity.get("size")) is int and 0 < identity["size"] <= 8 * 1024 * 1024, "identity")
    return value


def guardian_fd_manifest(value, case, births, symbols, owner, run, generation):
    roles = {"G","H","echo"} if case["action"] == "cancel-before" else {"G","H","E","echo"} if case["engine"] else {"G","H"} if case["action"] in ("invalid-control","stale-generation") else {"helper"}
    require(type(value) is dict and set(value) == roles and len(guardian_normal_encode(value,16384)) <= 16384,"identity")
    result = {}
    for role,m in value.items():
        require(type(m) is dict and set(m) == {"birth","launch","nullClose","closed","registeredRaw"} and len(guardian_normal_encode(m,4096)) <= 4096,"identity")
        birth = m["birth"]; require(type(birth) is dict and set(birth) == {"pid","parent","uid","group","session","seconds","micros","status"} and all(type(n) is int and n >= 0 for n in birth.values()) and any(all(birth.get(k) == b[k] for k in b if k != "status") for b in births),"identity")
        if owner is not None and "registration" in owner:
            require(case["action"] == "supervisor-death" and role in owner["registration"]["owners"]
                    and birth == owner["registration"]["owners"][role]["birth"] == owner["terminal"]["owners"][role]["birth"],"identity")
            registered = owner["registration"]["owners"]; leader = registered["S"]["birth"]; g = registered["G"]["birth"]
            require(birth["uid"] == leader["uid"] and birth["session"] == leader["session"]
                    and (birth["parent"],birth["group"]) == ((g["pid"],g["group"]) if role == "E" else (leader["pid"],birth["pid"] if role == "G" else leader["group"])),"identity")
        destinations = list(range(12 if case["action"] == "supervisor-death" else 11)) if role == "G" else list(range(5 if role == "H" else 4 if role == "echo" else 3))
        launch = m["launch"]; require(type(launch) is list and len(launch) == len(destinations) and len(launch) <= 12,"identity")
        clones = set(); mapped = {}
        for row,destination in zip(launch,destinations):
            require(type(row) is list and len(row) == 6 and all(type(n) is int for n in row)
                    and all(0 <= n <= 4096 for n in row[:3]) and row[2] == destination and row[1] not in clones
                    and row[1] != row[0] and row[1] not in destinations and row[3] == symbols["fdType"]["vnode" if destination == 0 else "pipe"] and row[4:] == [0,0],"identity")
            clones.add(row[1]); mapped[destination] = row[3]
        require(type(m["nullClose"]) is list and len(m["nullClose"]) == 3 and all(type(n) is int for n in m["nullClose"])
                and m["nullClose"] == [launch[0][0],0,0] and type(m["closed"]) is list and len(m["closed"]) <= 64,"identity")
        closed = set()
        for close in m["closed"]:
            require(type(close) is dict and set(close) == {"fd","rc","errno"} and all(type(n) is int for n in close.values())
                    and close["fd"] in destinations and close["fd"] not in closed and close["rc"] == close["errno"] == 0,"identity"); closed.add(close["fd"])
        if role == "E":
            raw = m["registeredRaw"]; require(type(raw) is str and len(raw) <= 1024 and len(raw)%2 == 0 and re.fullmatch(r"[0-9a-f]+",raw),"identity")
            status = guardian_normal_json(bytes.fromhex(raw),512)
            require(set(status) == {"v","run","generation","state","error","birth","reapOwner","bytes","drained","exit","launch","nullClose","closed"}
                    and type(status["v"]) is int and status["v"] == 2 and type(status["generation"]) is int and status["generation"] == generation
                    and status["run"] == run and status["state"] == "starting" and status["error"] == "none" and status["birth"] == birth
                    and status["launch"] == launch and status["nullClose"] == m["nullClose"] and status["closed"] == [[7,0,0],[8,0,0]]
                    and launch[1][0] == 7 and launch[2][0] == 8 and m["closed"] == [],"identity")
            require(birth["parent"] == value["G"]["birth"]["pid"] and birth["group"] == value["G"]["birth"]["group"]
                    and birth["session"] == value["G"]["birth"]["session"] and birth["uid"] == value["G"]["birth"]["uid"],"identity")
            require(value["G"]["closed"] == [dict(fd=fd,rc=0,errno=0) for fd in (7,8)],"identity")
        else: require(m["registeredRaw"] is None and (role == "G" or m["closed"] == []),"identity")
        if owner is not None and "children" in owner:
            direct = next((c for c in owner["children"] if c["role"] == role),None)
            if role == "E" and owner["terminal"] is not None: direct = owner["terminal"]["engine"]
            if role == "E" and owner["terminal"] is None:
                require(case["action"] == "guardian-kill" and birth == owner["registeredEngine"]
                        and owner["engine"]["birth"] == birth and owner["engine"]["heldLeader"] == value["G"]["birth"],"identity")
                # The actual registered Status already proves E launch; killed G cannot emit an E terminal resource record.
                result[role] = dict(birth=birth,mapped=mapped,closed=closed)
                continue
            require(direct is not None and all(birth[k] == direct["birth"][k] for k in birth if k != "status"),"identity")
            for origin,clone,destination,kind,rc,error in launch:
                label = "vnode-null" if destination == 0 else "pipe"
                require(dict(kind=f"map:{origin}:{clone}:{destination}:{label}",rc=0) in direct["resources"],"identity")
            require(dict(kind=f"stdin-null:{m['nullClose'][0]}",rc=0) in direct["resources"],"identity")
        result[role] = dict(birth=birth,mapped=mapped,closed=closed)
    return result


def guardian_effects(value, case, births, symbols, owner, end, run=None, generation=None, publication_controller=None):
    err = "identity"
    require(type(end) in (int, float) and math.isfinite(end) and end > 0, err)
    def keys(v,names): require(type(v) is dict and set(v) == set(names.split()),err)
    def integer(v,a=0,z=1<<53): require(type(v) is int and a <= v < z,err)
    def hash_value(v,nullable=False): require(nullable and v is None or type(v) is str and re.fullmatch(r"[0-9a-f]{64}",v),err)
    def bound_birth(v):
        keys(v,"pid parent uid group session seconds micros status")
        for k,n in v.items(): integer(n,0,1<<64)
        require(v["uid"] == os.getuid() and v["pid"] > 1 and v["parent"] > 1 and v["group"] > 1 and v["session"] > 1 and v["seconds"] > 0 and v["micros"] < 1000000
                and any(all(v[k] == b[k] for k in v if k != "status") for b in births),err)
    keys(value,"scope profiles current files fdCloses denials fdManifest"); require(value["scope"] == "CURRENT-plus-owned-denial-controls",err)
    profiles = value["profiles"]; require(type(profiles) is dict and 1 <= len(profiles) <= 5,err)
    authority = None if publication_controller is None else publication_controller.effect_authority(case)
    if authority is not None: require(profiles == authority["profiles"],"profile")
    for role,p in profiles.items():
        require(role in ("guardian","host-shim","engine","echo","helper"),err); keys(p,"hash reads writes execs"); hash_value(p["hash"])
        for field in ("reads","writes","execs"):
            require(type(p[field]) is list and len(p[field]) <= 64 and all(type(x) is str and x.isascii() and 0 < len(x.encode()) <= 1024 for x in p[field]),err)
    keys(value["files"],"before after")
    for entries in value["files"].values():
        require(type(entries) is dict and len(entries) <= 128,err)
        for path,pin in entries.items(): require(type(path) is str and 0 < len(path.encode()) <= 1024,err); hash_value(pin)
    require(type(value["fdCloses"]) is list and len(value["fdCloses"]) <= 64,err)
    for close in value["fdCloses"]:
        keys(close,"fd rc errno"); integer(close["fd"],0,1<<31); require(type(close["rc"]) is type(close["errno"]) is int and close["rc"] == close["errno"] == 0,"cleanup")
    require(type(value["denials"]) is list and len(value["denials"]) <= 64,err)
    mandatory_denial = case["action"] in ("read-outside","write-outside","inherited-read","inherited-write","inherited-network","connect-wrong-port","connect-wrong-ip","connect-extra","connect-ipv6","connect-domain","connect-udp","connect-dns","listen-wrong-port")
    require(not mandatory_denial or len(value["denials"]) == 1,"denial")
    for denial in value["denials"]:
        keys(denial,"name target rc errno sentinelBytes beforeHash afterHash")
        require(denial["name"] == case["name"] and type(denial["target"]) is str and 0 < len(denial["target"].encode()) <= 1024,err)
        integer(denial["rc"],-(1<<31),1<<31); integer(denial["errno"],-(1<<31),1<<31); integer(denial["sentinelBytes"],0,2)
        hash_value(denial["beforeHash"],True); hash_value(denial["afterHash"],True)
        if case["action"] in ("read-outside","write-outside","inherited-read","inherited-write","inherited-network","connect-wrong-port","connect-wrong-ip","connect-extra","connect-ipv6","connect-domain","connect-udp","connect-dns","listen-wrong-port"):
            require(denial["rc"] < 0 and denial["errno"] in (errno.EPERM,errno.EACCES) and denial["sentinelBytes"] == 0 and denial["beforeHash"] == denial["afterHash"],"denial")
    current = value["current"]; require(type(current) is dict and len(current) <= 5 and set(current) <= {"G","H","E","echo","helper"},err)
    manifest = guardian_fd_manifest(value["fdManifest"],case,births,symbols,owner,run,generation)
    if case["engine"] and case["action"] not in ("cancel-before","cancel-ready","occupied","bad-config","supervisor-death"):
        require(set(current) == {"G","H","E","echo"},err)
    require(set(current) == set(manifest),err)
    for role,pair in current.items():
        require(type(pair) is list and len(pair) == 2 and role in manifest,err)
        parent_birth = manifest[role]["birth"]; mapped = manifest[role]["mapped"]; closed = manifest[role]["closed"]
        for sample in pair:
            keys(sample,"at_ms birth fds sockets"); integer(sample["at_ms"]); require(sample["at_ms"] < end*1000,err); bound_birth(sample["birth"])
            require(all(sample["birth"][k] == parent_birth[k] for k in parent_birth if k != "status"),err)
            require(type(sample["fds"]) is list and 0 < len(sample["fds"]) <= 64 and type(sample["sockets"]) is list and len(sample["sockets"]) <= 64,err)
            fds = {}
            for fd in sample["fds"]:
                keys(fd,"fd type"); integer(fd["fd"],0,1<<31); integer(fd["type"],0,1<<32)
                require(fd["fd"] not in fds and fd["type"] in symbols["fdType"].values(),err); fds[fd["fd"]] = fd["type"]
            require(list(fds) == sorted(fds),err)
            socket_fds = []
            for socket in sample["sockets"]:
                keys(socket,"fd generation family type protocol kind state vflag localRaw remoteRaw class")
                for field in ("fd","generation","family","type","protocol","kind","state","vflag"): integer(socket[field],0,1<<64 if field == "generation" else 1<<32)
                require(socket["fd"] not in socket_fds and fds.get(socket["fd"]) == symbols["fdType"]["socket"],err); socket_fds.append(socket["fd"])
                for namespace,key in (("family","inet"),("type","stream"),("protocol","tcp"),("kind","tcp"),("vflag","ipv4")):
                    require(socket[namespace] == symbols[namespace][key],err)
                require(socket["class"] in ("owned-listener","socks-inbound","echo-outbound","echo-inbound")
                        and socket["state"] == symbols["state"]["listen" if socket["class"] == "owned-listener" else "established"]
                        and all(type(socket[k]) is str and re.fullmatch(r"[0-9a-f]{12}",socket[k]) for k in ("localRaw","remoteRaw")),err)
                require(role != "H" and (role != "G" or socket["class"] == "socks-inbound")
                        and (role != "echo" or socket["class"] in ("owned-listener","echo-inbound")),err)
            require(socket_fds == sorted(socket_fds) and set(socket_fds) == {fd for fd,t in fds.items() if t == symbols["fdType"]["socket"]},err)
            require(all(fd in mapped and mapped[fd] == t for fd,t in fds.items() if t != symbols["fdType"]["socket"])
                    and all(fd in fds or fd in closed for fd in mapped),err)
        require(pair[1]["at_ms"] >= pair[0]["at_ms"]+10 and {k:v for k,v in pair[0].items() if k != "at_ms"} == {k:v for k,v in pair[1].items() if k != "at_ms"},err)
    if authority is not None:
        socks,echo = authority["endpoints"]
        for role,pair in current.items():
            for sample in pair:
                sockets = sample["sockets"]
                for socket in sockets:
                    local,remote,label = socket["localRaw"],socket["remoteRaw"],socket["class"]
                    require(local[:8] == "7f000001" and (remote == "000000000000" if label == "owned-listener" else remote[:8] == "7f000001"),err)
                    if role == "E": require((label == "owned-listener" and local == socks) or (label == "socks-inbound" and local == socks) or (label == "echo-outbound" and remote == echo),err)
                    elif role == "G": require(label == "socks-inbound" and remote == socks,err)
                    elif role == "echo": require(label in ("owned-listener","echo-inbound") and local == echo,err)
                    elif role == "helper": require((case["action"] == "listen-owned" and label == "owned-listener" and local == socks) or (case["action"] == "connect-owned" and label == "echo-outbound" and remote == echo),err)
                if role == "helper": require(len(sockets) == (1 if case["action"] in ("listen-owned","connect-owned") else 0),err)
                if {"G","E","echo"} <= set(current) and case["action"] not in ("cancel-before","cancel-ready","occupied"):
                    expected = {"G":["socks-inbound"],"H":[],"E":["echo-outbound","owned-listener","socks-inbound"],"echo":["echo-inbound","owned-listener"]}
                    require(sorted(s["class"] for s in sockets) == expected[role],err)
    if case["action"] in ("cancel-before","cancel-ready","occupied"):
        require(all(not pair[0]["sockets"] if role != "echo" else len(pair[0]["sockets"]) <= 1 and all(s["class"] == "owned-listener" for s in pair[0]["sockets"]) for role,pair in current.items()),err)
    elif {"G","E","echo"} <= set(current):
        sockets = {r:current[r][0]["sockets"] for r in ("G","E","echo")}
        g = [x for x in sockets["G"] if x["class"] == "socks-inbound"]; inbound = [x for x in sockets["E"] if x["class"] == "socks-inbound"]
        outbound = [x for x in sockets["E"] if x["class"] == "echo-outbound"]; echo = [x for x in sockets["echo"] if x["class"] == "echo-inbound"]
        require(len(g) == len(inbound) == len(outbound) == len(echo) == 1 and g[0]["localRaw"] == inbound[0]["remoteRaw"] and g[0]["remoteRaw"] == inbound[0]["localRaw"]
                and outbound[0]["localRaw"] == echo[0]["remoteRaw"] and outbound[0]["remoteRaw"] == echo[0]["localRaw"],err)
    return value


def guardian_control_validate(value, case, owner=None, ctx=None, record=None, authority=None):
    if value is None:
        require(case["row"] not in ("C09","C13","C14","C15","C16","C20","C22","C29","C30","C31","C32"),"identity"); return
    require(type(value) is dict and set(value) == {"action","kind","stage","inputHash","expected","observed","subject","child"}
            and value["action"] == case["action"] and value["kind"] in ("owned-mutation","boundary-injection","injected-api","held-topology","inherited-child")
            and type(value["stage"]) is str and re.fullmatch(r"[!-~]{1,64}",value["stage"])
            and type(value["inputHash"]) is str and re.fullmatch(r"[0-9a-f]{64}",value["inputHash"])
            and len(guardian_normal_encode(value,4096)) <= 4096,"identity")
    fields = {"rc","errno","count","sha256","birth","identity","argvHash","envHash","stage","bytes","at_ms"}
    for measure in (value["expected"],value["observed"]):
        require(type(measure) is dict and set(measure) == fields,"identity")
        for k,v in measure.items():
            if v is None: continue
            if k in ("rc","errno","count","at_ms"): require(type(v) is int and (-(1<<31) <= v < 1<<31 if k in ("rc","errno") else 0 <= v < 1<<53),"identity")
            elif k in ("sha256","argvHash","envHash"): require(type(v) is str and re.fullmatch(r"[0-9a-f]{64}",v),"identity")
            elif k == "stage": require(type(v) is str and re.fullmatch(r"[!-~]{1,64}",v),"identity")
            elif k == "bytes": require(type(v) is str and len(v) <= 1024 and len(v)%2 == 0 and re.fullmatch(r"[0-9a-f]*",v),"identity")
            elif k == "birth":
                require(type(v) is dict and set(v) == {"pid","parent","uid","group","session","seconds","micros","status"}
                        and all(type(n) is int and n >= 0 for n in v.values()) and v["pid"] > 1 and v["micros"] < 1000000,"identity")
            elif k == "identity":
                require(type(v) is dict and set(v) == {"dev","ino","uid","mode","size","mtime","nanos","ctime","cnanos"}
                        and all(type(n) is int and -(1<<63) <= n < 1<<64 for n in v.values()) and v["ino"] > 0,"identity")
            else: raise Reject("identity")
    require(value["observed"]["stage"] is not None,"identity")
    for birth in (value["subject"],value["child"]["birth"] if type(value["child"]) is dict else None):
        require(birth is None or type(birth) is dict and set(birth) == {"pid","parent","uid","group","session","seconds","micros","status"} and all(type(n) is int and n >= 0 for n in birth.values()),"identity")
    if case["row"] == "C09":
        require(value["kind"] == "inherited-child" and value["child"] is not None and type(value["observed"]["rc"]) is type(value["observed"]["errno"]) is int,"identity")
        require(value["observed"]["rc"] < 0 and value["observed"]["errno"] in (errno.EPERM,errno.EACCES),"denial")
    if case["row"] == "C13": require(value["kind"] == "boundary-injection" and value["expected"]["sha256"] != value["observed"]["sha256"],"identity")
    if case["row"] == "C15": require(value["child"] is None and value["observed"]["stage"] == "invalid_fixture" and value["observed"]["count"] == 0 and value["observed"]["sha256"] == value["inputHash"],"identity")
    if case["row"] == "C20":
        require(value["kind"] == "boundary-injection" and value["observed"]["stage"] == "generation-refused" and value["observed"]["sha256"] == value["inputHash"]
                and type(value["observed"]["bytes"]) is str,"identity")
        raw = bytes.fromhex(value["observed"]["bytes"]); status = guardian_normal_json(raw,512)
        require(set(status) == {"v","run","generation","state","error","birth","reapOwner","bytes","drained","exit","launch","nullClose","closed"}
                and digest(raw) == value["inputHash"] and type(status["generation"]) is int and status["generation"] == 3
                and type(status["v"]) is int and status["v"] == 2 and status["state"] == "ready" and status["error"] == "none"
                and status["reapOwner"] == "unproved" and status["bytes"] == [0,0] and status["drained"] is False
                and all(status[k] is None for k in ("birth","exit","launch","nullClose","closed")),"identity")
    if case["row"] == "C30": require(value["kind"] == "injected-api" and value["observed"]["count"] == 0 and value["expected"]["birth"] != value["observed"]["birth"],"identity")
    if case["row"] == "C32": require(value["observed"]["sha256"] is not None and value["observed"]["stage"] is not None,"identity")
    action = case["action"]; e,o = value["expected"],value["observed"]
    def exact(measure,required):
        require({k for k,v in measure.items() if v is not None} == set(required),"identity")
    helper = None if owner is None or "children" not in owner else next((c for c in owner["children"] if c["role"] == "helper"),None)
    if ctx is not None:
        require(type(record) is dict and record["run"] == ctx["caseToken"] and record["generation"] in (1,2,3)
                and case["name"] == record.get("name",case["name"]) and value is record["controlEvidence"],"identity")
    if case["row"] in ("C13","C14","C16","C32") or action == "bad-config":
        require(owner is record and record is not None and record["closure"] == "b-unexposed" and record["engineSpawns"] == 0
                and value["subject"] is value["child"] is None and record["run"] == ctx["caseToken"] and record["caseIndex"] == ctx["caseIndex"],"identity")
        if case["row"] == "C13":
            exact(e,{"sha256","stage"}); exact(o,{"sha256","stage"}); require(value["kind"] == "boundary-injection" and o["stage"] == ("profile" if action == "wrong-profile" else "identity"),"identity")
        elif case["row"] == "C14":
            exact(e,{"stage","count"}); exact(o,{"sha256","stage","count"})
            require(value["kind"] == "owned-mutation" and e["count"] > 0 and o["count"] > 0 and e["count"] != o["count"]
                    and o["sha256"] == value["inputHash"] and o["stage"] in ("identity","cleanup","source-mismatch") and record["before"] == record["after"],"identity")
            original = next((entry for entry in record["before"] if entry["path"] == ("config/case.json" if action == "symlink" else "config")),None)
            require(original is not None and e["count"] == original["inode"],"identity")
        elif case["row"] == "C16":
            exact(e,{"argvHash","envHash","stage"}); exact(o,{"argvHash","envHash","stage"})
            require(value["kind"] == "boundary-injection" and e["stage"] == o["stage"] == "identity"
                    and (e["envHash"] != o["envHash"] and e["argvHash"] == o["argvHash"] if action == "environment" else e["argvHash"] != o["argvHash"] and e["envHash"] == o["envHash"]),"identity")
        elif action == "bad-config":
            exact(e,{"rc","stage"}); exact(o,{"rc","count","sha256","stage"}); captured = record["capture"]
            require(value["kind"] == "owned-mutation" and e["rc"] == -1 and e["stage"] == o["stage"] == "engine-check" and type(captured) is dict
                    and o["rc"] == captured["exit"] != 0 and o["count"] == sum(captured["bytes"]) and o["sha256"] == value["inputHash"]
                    and all(captured[k] is True for k in ("drained","reaped","fd_closed")),"identity")
        else:
            exact(e,{"count","stage"}); exact(o,{"count","sha256","stage"}); cap = 65536 if action == "report-limit" else 128 if action == "manifest-limit" else GUARDIAN_FILES[f"{P}/Guardian.swift"]
            require(e["count"] == cap and o["count"] == cap+1 and o["sha256"] == value["inputHash"] and o["stage"] in ("reap_unproved","cleanup","source-mismatch"),"identity")
    elif case["row"] in ("C09","C29","C30","C31"):
        require(helper is not None and value["subject"] == helper["birth"] and helper["wait"]["pid"] == helper["birth"]["pid"],"identity")
        if case["row"] == "C09" or action == "early-engine":
            exact(e,{"stage"}); exact(o,{"rc","errno","count","birth","stage"})
            require(value["child"] == owner["controlChild"] and value["child"] is not None and o["birth"] == value["child"]["birth"]
                    and o["count"] == sum(value["child"]["drain"]["bytes"])
                    and e["stage"] == o["stage"] == ("before-readiness" if action == "early-engine" else "denial")
                    and (o["rc"] == 0 and value["kind"] == "held-topology" if action == "early-engine" else o["rc"] == -1 and o["errno"] in (errno.EPERM,errno.EACCES)),"identity")
        elif action == "early-guardian":
            exact(e,{"stage"}); exact(o,{"rc","count","birth","stage"})
            require(value["kind"] == "held-topology" and value["child"] is None and e["stage"] == "before-registration" and o["stage"] == "direct-wait"
                    and o["rc"] == helper["wait"]["status"] == 0 and o["count"] == 0 and o["birth"] == helper["birth"]
                    and helper["birth"]["group"] == helper["birth"]["pid"] and owner["registeredEngine"] is owner["terminal"] is owner["engine"] is None,"identity")
        else:
            exact(e,{"birth","stage"}); exact(o,{"count","stage","birth"} if case["row"] == "C30" else {"errno","count","stage"})
            require(value["kind"] == "injected-api" and value["child"] is None and e["birth"] == helper["birth"] and e["stage"] == value["stage"] == action
                    and o["count"] == 0 and (o["errno"] is None if case["row"] == "C30" else o["errno"] == errno.EIO)
                    and o["stage"] == ("reap_unproved" if action == "wait-error" else "identity" if case["row"] == "C30" else "cleanup"),"identity")
            if case["row"] == "C30":
                observed_birth = o["birth"]; expected_birth = e["birth"]
                require(observed_birth == owner["s"] if action == "unrelated" else observed_birth == dict(expected_birth,micros=(expected_birth["micros"]+1)%1000000),"identity")
    elif action == "occupied":
        exact(e,{"count","stage"}); exact(o,{"rc","count","birth","stage","bytes"})
        require(owner is not None and authority is not None and value["kind"] == "owned-mutation" and value["subject"] == owner["s"] == o["birth"]
                and e["stage"] == o["stage"] == "before-release" and e["count"] == o["count"] == int(authority["endpoints"][0][8:],16)
                and o["rc"] == 0 and o["bytes"] == authority["endpoints"][0].encode("ascii").hex() and value["inputHash"] == digest(authority["endpoints"][0].encode("ascii"))
                and owner["terminal"] is not None and owner["terminal"]["error"] != "none" and record["state"] != "ready","identity")
    elif case["row"] == "C15":
        exact(e,{"stage"}); exact(o,{"count","sha256","stage"}); require(e["stage"] == o["stage"] == "invalid_fixture","identity")
        if owner is not None:
            g = next(c for c in owner["children"] if c["role"] == "G"); require(value["subject"] == g["birth"] and owner["terminal"]["controlInputHash"] == value["inputHash"] and record["engineSpawns"] == 0,"identity")
    elif case["row"] == "C20":
        exact(e,{"stage"}); exact(o,{"sha256","stage","bytes"}); require(e["stage"] == o["stage"] == "generation-refused","identity")
        if ctx is not None: require(status["run"] == ctx["caseToken"] and record["generation"] == 1 and value["subject"] == owner["registeredEngine"],"identity")
    return value


def guardian_record(text, case, token, capture_record, names, publication_controller=None, normal_deadline=None):
    def pairs(items):
        obj = {}
        for key, value in items:
            require(key not in obj, "identity")
            obj[key] = value
        return obj
    require(len(text.encode()) <= 65536 and capture_record.get("bytes", [0, 1])[1] == 0
            and all(capture_record.get(k) is True for k in ("drained", "reaped", "fd_closed")), "cleanup")
    obj = json.loads(text, object_pairs_hook=pairs, parse_constant=lambda _: require(False, "identity"))
    integrated = type(obj) is dict and type(obj.get("schema")) is int and obj["schema"] == 2
    root_keys = {"schema", "result", "tool", "cases", "expandedCases", "error", "gaps", "externalEffects"}
    require(isinstance(obj, dict) and set(obj) == root_keys | ({"qualificationGaps","normal_owner"} if integrated else set())
            and type(obj["schema"]) is int and obj["schema"] in (1,2) and obj["expandedCases"] == names
            and obj["externalEffects"] == "trusted-vendor-not-denied" and obj["result"] in ("passed", "failed")
            and obj["gaps"] == [], "identity")
    sandbox_tool_metadata(obj["tool"])
    if integrated:
        require(type(publication_controller) is GuardianPublicationController,"producer-blocked")
        publication_controller.admit_tool(obj["tool"])
        require(type(obj["qualificationGaps"]) is list and obj["qualificationGaps"] and len(obj["qualificationGaps"]) <= 64,"identity")
    require(isinstance(obj["cases"], list) and len(obj["cases"]) == 1, "identity")
    record = obj["cases"][0]
    required = {"schema", "row", "name", "run", "generation", "result", "error", "state", "births", "fds", "bytes",
                "reapOwner", "drained", "fdClosed", "portsReusable", "profileHashes", "reads", "writes", "execs",
                "listeners", "connections", "filesBefore", "filesAfter", "outputLowerBound", "engineSpawns", "signals", "gui"}
    optional = {"exit", "negativeTarget", "syscallResult", "syscallErrno"}
    if integrated: required |= {"effects","controlEvidence"}
    require(isinstance(record, dict) and required <= set(record) <= required | optional
            and type(record["schema"]) is int and type(record["generation"]) is int
            and all(type(record[key]) is bool for key in ("drained", "fdClosed", "portsReusable", "outputLowerBound"))
            and record["gui"] == "not-run" and record["state"] in ("idle", "starting", "ready", "stopping", "failed")
            and type(record["engineSpawns"]) is int and 0 <= record["engineSpawns"] <= 3
            and isinstance(record["profileHashes"], dict) and 1 <= len(record["profileHashes"]) <= 5
            and all(isinstance(key, str) and re.fullmatch(r"[0-9a-f]{64}", value) for key, value in record["profileHashes"].items()), "identity")
    for key in ("reads", "writes", "execs", "listeners", "connections"):
        require(isinstance(record[key], list) and len(record[key]) <= 64 and all(isinstance(value, str) and len(value) <= 1024 for value in record[key]), "identity")
    for key in ("filesBefore", "filesAfter"):
        require(isinstance(record[key], dict) and len(record[key]) <= 128
                and all(isinstance(path, str) and re.fullmatch(r"[0-9a-f]{64}", value) for path, value in record[key].items()), "identity")
    require(isinstance(record["births"], list) and 1 <= len(record["births"]) <= 16
            and len({birth.get("pid") for birth in record["births"] if isinstance(birth, dict)}) == len(record["births"]), "identity")
    for birth in record["births"]:
        require(isinstance(birth, dict) and set(birth) == {"pid", "parent", "uid", "group", "session", "seconds", "micros", "status"}
                and all(type(value) is int and value >= 0 for value in birth.values())
                and birth["pid"] > 1 and birth["group"] > 1 and birth["session"] > 1 and birth["uid"] == os.getuid()
                and birth["seconds"] > 0 and birth["micros"] < 1000000, "identity")
    require(isinstance(record["fds"], list) and len(record["fds"]) <= 16
            and all(type(fd) is int and 0 <= fd <= 1024 for fd in record["fds"])
            and isinstance(record["signals"], list) and len(record["signals"]) <= 16
            and all(type(sig) is int and sig in (signal.SIGTERM, signal.SIGKILL, signal.SIGCONT) for sig in record["signals"]), "identity")
    for key in ("exit", "syscallResult", "syscallErrno"):
        require(key not in record or record[key] is None or type(record[key]) is int and -(1 << 31) <= record[key] < (1 << 31), "identity")
    require(record.get("schema") == (2 if integrated else 1) and record.get("row") == case["row"] and record.get("name") == case["name"]
            and record.get("run") == token and record.get("generation") in (1, 2, 3)
            and record.get("result") in ("passed", "failed"), "identity")
    if obj["result"] == "passed":
        require(record["result"] == "passed" and record.get("error") == "none"
                and all(record.get(k) is True for k in ("drained", "fdClosed", "portsReusable"))
                and record.get("reapOwner") in ("guardian", "os_orphan") and record.get("births")
                and len(record["births"]) <= 16 and len(record.get("fds", [])) <= 16
                and len(record.get("bytes", [])) == 2 and all(type(n) is int and n >= 0 for n in record["bytes"]), "cleanup")
    if integrated:
        ctx = publication_controller._current_observation[4]; generation = publication_controller._current_observation[6]
        require(record["run"] == ctx["caseToken"] and record["generation"] == generation and names[ctx["caseIndex"]] == record["name"],"identity")
        require(all(record["effects"]["profiles"][role]["hash"] == pin for role,pin in record["profileHashes"].items()),"profile")
        guardian_effects(record["effects"],case,record["births"],json.loads(publication_controller._symbol_current),obj["normal_owner"],normal_deadline,record["run"],record["generation"],publication_controller)
        guardian_control_validate(record["controlEvidence"],case,obj["normal_owner"],ctx,record,publication_controller.effect_authority(case))
        if case["row"] == "C20": require(guardian_normal_json(bytes.fromhex(record["controlEvidence"]["observed"]["bytes"]),512)["run"] == record["run"] and record["generation"] == 1,"identity")
        if case["action"] == "cancel-before": require(record["engineSpawns"] == 0 and obj["normal_owner"]["registeredEngine"] is obj["normal_owner"]["engine"] is obj["normal_owner"]["terminal"]["engine"] is None,"identity")
    return obj


def extract_guardian_engine(archive, root, deadline, grant):
    # This callable itself requires an independently reviewed future extraction grant.
    require(grant.get("engine_extract") == "after-all-controls-passed" and grant.get("controls_passed") is True
            and grant.get("extract_remaining") == 1 and root.name.startswith("easynet-qb-guardian-")
            and root.parent == Path("/private/tmp"), "identity")
    require(streaming_digest(archive, ARCHIVE_SIZE, deadline, ARCHIVE_SIZE) == ARCHIVE_SHA, "identity")
    before = archive.lstat()
    fd = os.open(archive, os.O_RDONLY | os.O_NOFOLLOW)
    outputs = []
    try:
        require(os.fstat(fd) == before, "identity")
        decoder, buffered, total, headers = zlib.decompressobj(31), bytearray(), 0, 0
        compressed_eof = False
        compressed_pending = b""
        def take(n):
            nonlocal total, compressed_eof, compressed_pending
            require(0 <= n <= 65536, "identity")
            while len(buffered) < n and not compressed_eof:
                checkpoint(deadline)
                if not compressed_pending:
                    compressed_pending = os.read(fd, 65536)
                if not compressed_pending:
                    compressed_eof = True
                    require(decoder.eof and not decoder.unused_data, "identity")
                    break
                data = decoder.decompress(compressed_pending, 65536)
                require(not decoder.unused_data, "identity")
                compressed_pending = decoder.unconsumed_tail
                total += len(data)
                require(total <= 201326592 and len(buffered) + len(data) <= 131072, "overflow")
                buffered.extend(data)
            data = bytes(buffered[:n]); del buffered[:n]
            return data
        def octal(raw):
            value = raw.strip(b"\0 ")
            require(re.fullmatch(b"[0-7]+", value), "identity")
            return int(value, 8)
        def field(raw):
            head, separator, tail = raw.partition(b"\0")
            require(not separator or not tail.strip(b"\0"), "identity")
            return head.decode("ascii")
        for expected in MEMBERS:
            header = take(512); headers += 1
            require(len(header) == 512 and octal(header[148:156]) == sum(header[:148]) + 8 * 32 + sum(header[156:])
                    and (header[257:263], header[263:265]) in ((b"ustar\0", b"00"), (b"ustar ", b" \0"))
                    and not field(header[157:257]), "identity")
            prefix = field(header[345:500]); name = (prefix + "/" if prefix else "") + field(header[:100])
            kind = "directory" if header[156:157] == b"5" else "regular" if header[156:157] in (b"0", b"\0") else "invalid"
            if kind == "directory": name = name.removesuffix("/")
            mode, size = octal(header[100:108]), octal(header[124:136])
            require((name, kind, size, mode) == expected[:4], "identity")
            target = root / "bin" / ("LICENSE" if name.endswith("/LICENSE") else "sing-box")
            out = None; hashed = hashlib.sha256(); remaining = size
            if kind == "regular":
                out = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
                outputs.append(target)
            try:
                while remaining:
                    data = take(min(65536, remaining)); require(data, "identity"); remaining -= len(data); hashed.update(data)
                    if out is not None:
                        offset = 0
                        while offset < len(data):
                            checkpoint(deadline); written = os.write(out, data[offset:]); require(written > 0, "cleanup"); offset += written
                if out is not None: os.fsync(out)
            finally:
                if out is not None: os.close(out)
            padding = take((-size) % 512)
            require(len(padding) == (-size) % 512 and not padding.strip(b"\0")
                    and (kind == "directory" or hashed.hexdigest() == expected[4]), "identity")
        require(take(512) == bytes(512) and take(512) == bytes(512), "identity"); headers += 2
        while True:
            tail = take(65536)
            if not tail: break
            require(len(tail) % 512 == 0 and not tail.strip(b"\0"), "identity"); headers += len(tail) // 512
            require(headers <= 64, "overflow")
        require(total % 512 == 0 and archive.lstat() == before and os.fstat(fd) == before, "identity")
        require(engine_digest(root / "bin/sing-box", deadline) == ENGINE_SHA, "identity")
        os.chmod(root / "bin/sing-box", 0o700, follow_symlinks=False)
        return outputs
    finally:
        os.close(fd)


def guardian_inventory_transition(before, after, publications=()):
    """Only named exclusive publications may extend an owned immutable inventory."""
    require(isinstance(before, list) and isinstance(after, list) and isinstance(publications, (list, tuple))
            and len(before) <= 128 and len(after) <= 128 and len(publications) <= 128, "cleanup")
    roots = set()
    for entry, publication in [(item, False) for item in before + after] + [(item, True) for item in publications]:
        fields = {"path", "type", "uid", "mode", "ancestors"} | (set() if publication else {"inode", "dev"})
        require(isinstance(entry, dict) and entry.get("type") in ("regular", "directory")
                and set(entry) == fields | ({"size", "sha256"} if entry["type"] == "regular" else set())
                and isinstance(entry["path"], str) and len(entry["path"]) <= 1024 and not Path(entry["path"]).is_absolute()
                and str(Path(entry["path"])) == entry["path"] and all(part not in (".", "..", "") for part in entry["path"].split("/"))
                and all(type(entry[key]) is int and entry[key] >= 0 for key in ({"uid", "mode"} if publication else {"inode", "dev", "uid", "mode"}))
                and (publication or 0 < entry["inode"] < 1 << 64 and entry["dev"] < 1 << 64)
                and entry["uid"] == os.getuid() and entry["uid"] < 1 << 32 and entry["mode"] < 1 << 32
                and (stat.S_ISREG(entry["mode"]) if entry["type"] == "regular" else stat.S_ISDIR(entry["mode"]))
                and not entry["mode"] & 0o022 and isinstance(entry["ancestors"], list) and 1 <= len(entry["ancestors"]) <= 16, "cleanup")
        for ancestor in entry["ancestors"]:
            require(isinstance(ancestor, dict) and set(ancestor) == {"path", "dev", "inode", "uid", "mode"}
                    and isinstance(ancestor["path"], str) and Path(ancestor["path"]).is_absolute()
                    and str(Path(ancestor["path"])) == ancestor["path"] and ".." not in Path(ancestor["path"]).parts
                    and all(type(ancestor[key]) is int and ancestor[key] >= 0 for key in ("dev", "inode", "uid", "mode"))
                    and 0 < ancestor["inode"] < 1 << 64 and ancestor["dev"] < 1 << 64
                    and ancestor["uid"] in (0, os.getuid()) and ancestor["uid"] < 1 << 32
                    and ancestor["mode"] < 1 << 32 and stat.S_ISDIR(ancestor["mode"]), "cleanup")
        chain = entry["ancestors"]
        require(chain[0]["path"] == "/" and all(str(Path(chain[i]["path"]).parent) == chain[i-1]["path"] for i in range(1, len(chain))), "cleanup")
        root = Path(chain[-1]["path"])
        for _ in Path(entry["path"]).parent.parts: root = root.parent
        anchor = next((item for item in chain if item["path"] == str(root)), None)
        require(anchor is not None and anchor["uid"] == os.getuid() and not anchor["mode"] & 0o022
                and chain[-1]["path"] == str(root / Path(entry["path"]).parent), "cleanup")
        roots.add(str(root))
        if entry["type"] == "regular":
            require(type(entry["size"]) is int and 0 <= entry["size"] <= 83818578
                    and isinstance(entry["sha256"], str) and re.fullmatch(r"[0-9a-f]{64}", entry["sha256"]), "cleanup")
    require(len(roots) == 1, "cleanup")
    expected = {}
    for publication in publications:
        require(isinstance(publication, dict) and set(publication) == {"path", "type", "size", "sha256", "uid", "mode", "ancestors"}
                and isinstance(publication["path"], str) and publication["type"] == "regular" and publication["path"] not in expected, "cleanup")
        expected[publication["path"]] = publication
    old = {entry["path"]: entry for entry in before}
    new = {entry["path"]: entry for entry in after}
    pins = {}
    for entry in before:
        for ancestor in entry["ancestors"]:
            require(ancestor["path"] not in pins or pins[ancestor["path"]] == ancestor, "cleanup")
            pins[ancestor["path"]] = ancestor
        if entry["type"] == "directory":
            absolute = str(Path(entry["ancestors"][-1]["path"]) / Path(entry["path"]).name)
            pins[absolute] = {key: entry[key] for key in ("dev", "inode", "uid", "mode")}; pins[absolute]["path"] = absolute
    require(all(pins.get(ancestor["path"]) == ancestor for entry in after for ancestor in entry["ancestors"]), "cleanup")
    require(len(old) == len(before) and len(new) == len(after)
            and all(new.get(path) == entry for path, entry in old.items()), "cleanup")
    added = set(new) - set(old)
    require(added == set(expected) and not set(expected) & set(old)
            and all({key: new[path][key] for key in expected[path]} == expected[path] for path in added), "cleanup")
    return after


GUARDIAN_SCHEDULE = "guardian-controls-first-v1"
GUARDIAN_MATRIX_SHA = "ddd7999cd497d7adbc226e5efa1ef5c8c98af891acf9b192f07f95d11606e1f7"


def guardian_epoch_schedule(cases, schedule=None):
    require(schedule in (None, GUARDIAN_SCHEDULE), "invalid_fixture")
    if schedule is None:
        return tuple((i, g) for i in range(70) for g in (1, 2, 3))
    controls = tuple((i, 1) for i, c in enumerate(cases) if not c["engine"])
    engines = tuple((i, g) for i, c in enumerate(cases) if c["engine"]
                    for g in ((1, 2, 3) if c["action"] in ("restart", "crash-restart") else (1,)))
    require(len(controls) == 52 and len(engines) == 22 and len(set(controls+engines)) == 74, "invalid_fixture")
    return controls + engines


def guardian_case_contexts(cases, package, consumed=(), ctx=None, schedule=None):
    err = "invalid_fixture"
    require(isinstance(cases, list) and len(cases) == 70 and isinstance(package, str)
            and re.fullmatch(r"[0-9a-f]{32}", package) and isinstance(consumed, (list, tuple)), err)
    require(digest(json.dumps(cases, sort_keys=True, separators=(",", ":")).encode()) ==
            GUARDIAN_MATRIX_SHA, err)
    require(len(consumed) <= 210 and all(isinstance(n, str) and re.fullmatch(r"[0-9a-f]{32}", n) for n in consumed)
            and len(set(consumed)) == len(consumed), err)
    guardian_epoch_schedule(cases, schedule)
    encode = lambda value: json.dumps(value, separators=(",", ":")).encode()
    contexts = []
    for index, case in enumerate(cases):
        token = digest(encode(["EasyNet-case-v1", package, index, case["name"]]))[:32]
        gens = [{"generation": g, "nonce": digest(encode(["EasyNet-fixture-v1", token, g]))[:32]} for g in (1, 2, 3)]
        context = dict(schema=1 if schedule is None else 2, packageToken=package, caseIndex=index, caseName=case["name"], caseToken=token, generations=gens, consumedNonces=list(consumed))
        if schedule is not None: context["schedule"] = schedule
        contexts.append(context)
    require(len({c["caseToken"] for c in contexts}) == 70 and len({g["nonce"] for c in contexts for g in c["generations"]}) == 210, err)
    if ctx is not None:
        require(isinstance(ctx, dict) and type(ctx.get("caseIndex")) is int and 0 <= ctx["caseIndex"] < 70, err)
        require(json.dumps(ctx, sort_keys=True) == json.dumps(contexts[ctx["caseIndex"]], sort_keys=True), err)
    return contexts
def guardian_fixture_replay_guard(ctx, cases, index, generation, ledger, schedule=None):
    err = "invalid_fixture"
    require(isinstance(ctx, dict) and type(index) is int and type(generation) is int and 1 <= generation <= 3 and isinstance(ledger, list), err)
    contexts = guardian_case_contexts(cases, ctx.get("packageToken"), ledger, ctx, schedule)
    require(ctx["caseIndex"] == index, err)
    plan = guardian_epoch_schedule(cases, schedule)
    ordered = [contexts[i]["generations"][g-1]["nonce"] for i,g in plan]
    nonce = ctx["generations"][generation - 1]["nonce"]
    require(len(ledger) < len(plan) and ledger == ordered[:len(ledger)] and plan[len(ledger)] == (index,generation), err)
    ledger.append(nonce)
    return nonce
def guardian_fixture_slots(ctx, cases, fixture, before, current, uid):
    err = "invalid_fixture"
    require(type(uid) is int and 0 <= uid < 1 << 32 and isinstance(ctx, dict), err)
    guardian_case_contexts(cases, ctx.get("packageToken"), ctx.get("consumedNonces"), ctx, ctx.get("schedule"))
    require(isinstance(fixture, dict) and set(fixture) == {"version", "socks_port", "echo_port", "nonce"}
            and type(fixture["version"]) is int and fixture["version"] == 1
            and all(type(fixture[p]) is int and 1024 <= fixture[p] <= 65534 for p in ("socks_port", "echo_port"))
            and fixture["socks_port"] != fixture["echo_port"] and fixture["nonce"] in [g["nonce"] for g in ctx["generations"]], err)
    require(isinstance(before, list) and 1 <= len(before) <= 128 and all(isinstance(e, dict) and isinstance(e.get("path"), str) for e in before)
            and json.dumps(before, sort_keys=True) == json.dumps(current, sort_keys=True) and len({e["path"] for e in before}) == len(before), "cleanup")
    bad = "cleanup"
    pins, roots = {}, set(); fields = {"path", "type", "uid", "mode", "inode", "dev", "ancestors"}
    for entry in before:
        require(isinstance(entry, dict) and set(entry) == fields | ({"size", "sha256"} if entry.get("type") == "regular" else set())
                and entry["type"] in ("regular", "directory") and isinstance(entry["path"], str) and not Path(entry["path"]).is_absolute()
                and all(p not in ("", ".", "..") for p in entry["path"].split("/")) and str(Path(entry["path"])) == entry["path"]
                and all(type(entry[k]) is int and 0 <= entry[k] < 1 << 64 for k in ("uid", "mode", "inode", "dev"))
                and entry["inode"] > 0 and entry["uid"] == uid and entry["mode"] < 1 << 32 and not entry["mode"] & 0o022, bad)
        require((stat.S_ISREG(entry["mode"]) and type(entry["size"]) is int and 0 <= entry["size"] <= 83818578
                 and isinstance(entry["sha256"], str) and re.fullmatch(r"[0-9a-f]{64}", entry["sha256"])) if entry["type"] == "regular" else stat.S_ISDIR(entry["mode"]), bad)
        chain = entry["ancestors"]
        require(isinstance(chain, list) and 1 <= len(chain) <= 16, bad)
        for i, a in enumerate(chain):
            require(isinstance(a, dict) and set(a) == {"path", "dev", "inode", "uid", "mode"} and isinstance(a["path"], str)
                    and all(type(a[k]) is int and 0 <= a[k] < 1 << 64 for k in ("dev", "inode", "uid", "mode"))
                    and a["inode"] > 0 and a["uid"] in (0, uid) and a["mode"] < 1 << 32 and stat.S_ISDIR(a["mode"])
                    and str(Path(a["path"])) == a["path"] and ".." not in Path(a["path"]).parts
                    and (a["path"] == "/" if i == 0 else str(Path(a["path"]).parent) == chain[i-1]["path"]), bad)
            require(a["path"] not in pins or pins[a["path"]] == a, bad); pins[a["path"]] = a
        root = Path(chain[-1]["path"])
        for _ in Path(entry["path"]).parent.parts: root = root.parent
        require(chain[-1]["path"] == str(root / Path(entry["path"]).parent), bad)
        require(str(root) in pins and pins[str(root)]["uid"] == uid and not pins[str(root)]["mode"] & 0o022, bad); roots.add(str(root))
    require(len(roots) == 1 and any(e["path"] == "config/fixture.json" for e in before), bad)
    require(all(e["type"] == "regular" and e["mode"] == stat.S_IFREG | 0o600 for e in before if e["path"] in ("config/fixture.json", "config/case.json")), bad)
    slots = []
    for path, value, cap in (("config/fixture.json", fixture, 1024), ("config/case.json", ctx, 16384)):
        raw = (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode(); require(len(raw) <= cap, err)
        slots.append(dict(path=path, bytes=raw.hex(), sha256=digest(raw), size=len(raw), mode=0o600, priorIdentity=next((e for e in before if e["path"] == path), None), afterIdentity=None))
    return dict(disposition="planned-only", producerQualified=False, runtimeEligible=False, slots=json.loads(json.dumps(slots)))
def guardian_fixture_epoch(ctx, cases, index, generation, ledger, fixture, before, current, uid, fault=None, owner_evidence=None, schedule=None):
    nonce = guardian_fixture_replay_guard(ctx, cases, index, generation, ledger, schedule)
    require(isinstance(fixture, dict) and fault in (None, "create", "write", "fsync", "close", "restore"), "invalid_fixture")
    plan = guardian_fixture_slots(ctx, cases, {**fixture, "nonce": nonce}, before, current, uid)
    plan.update(ctx=ctx, nonce=nonce, consumedNonces=list(ledger), blocked=True, failure=fault,
                operations=["prior-identity", "named-remove", "O_EXCL|O_NOFOLLOW-create0600", "write", "fsync", "close", "verify-hash-size", "new-inode-registration"])
    return plan
def guardian_fixture_restore(plan, baseline, cases, before, current, uid):
    err = "invalid_fixture"
    require(isinstance(plan, dict) and plan.get("disposition") == "planned-only" and plan.get("producerQualified") is False
            and plan.get("runtimeEligible") is False and isinstance(baseline, bytes), err)
    require(isinstance(plan.get("slots"), list) and len(plan["slots"]) == 2 and isinstance(plan["slots"][0].get("bytes"), str)
            and re.fullmatch(r"(?:[0-9a-f]{2}){1,1024}", plan["slots"][0]["bytes"]), err)
    fixture = json.loads(bytes.fromhex(plan["slots"][0]["bytes"]))
    checked = guardian_fixture_slots(plan["ctx"], cases, fixture, before, current, uid)
    require(plan["slots"] == checked["slots"] and plan["nonce"] in plan["consumedNonces"], err)
    prior = checked["slots"][0]["priorIdentity"]
    require(prior is not None and len(baseline) == prior["size"] and digest(baseline) == prior["sha256"], "cleanup")
    return dict(disposition="planned-only", producerQualified=False, runtimeEligible=False, afterIdentity=None, consumedNonces=plan["consumedNonces"].copy(),
                baselineBytes=baseline.hex(), operations=["held-drain-reap-FD", "new-registration", "remove-case.json", "O_EXCL|O_NOFOLLOW-restore0600", "new-inode-registration"])



def guardian_fixture_io_identity(info, kind, uid, maximum=16384):
    values = {k: getattr(info, "st_" + a) for k, a in (("dev","dev"),("inode","ino"),("uid","uid"),("mode","mode"),("nlink","nlink"),("size","size"))}
    require(type(uid) is int and 0 <= uid < 1 << 32 and all(type(v) is int and 0 <= v < 1 << 64 for v in values.values())
            and values["inode"] > 0 and values["uid"] == uid and values["mode"] < 1 << 32 and not values["mode"] & 0o022
            and (stat.S_ISREG(values["mode"]) and values["nlink"] == 1 and values["size"] <= maximum if kind == "regular"
                 else stat.S_ISDIR(values["mode"]) and values["nlink"] > 0), "cleanup")
    return values if kind == "regular" else {k: values[k] for k in ("dev","inode","uid","mode")}


def guardian_fixture_slot_transition(before, after, replacements, root, uid, epoch_config=False):
    require(type(epoch_config) is bool,"cleanup")
    slots = {"config/fixture.json", "config/case.json"} | ({"config/engine.json"} if epoch_config else set()); pins = {}
    require(isinstance(before, list) and isinstance(after, list) and isinstance(replacements, dict)
            and set(replacements) <= slots and type(uid) is int and 0 <= uid < 1 << 32, "cleanup")
    def validate(items):
        require(1 <= len(items) <= 128, "cleanup"); result = {}
        for e in items:
            fields = {"path","type","dev","inode","uid","mode","ancestors"}
            require(isinstance(e, dict) and e.get("type") in ("regular","directory")
                    and set(e) == fields | ({"size","sha256"} if e["type"] == "regular" else set())
                    and isinstance(e["path"], str) and str(Path(e["path"])) == e["path"] and not Path(e["path"]).is_absolute()
                    and all(p not in ("", ".", "..") for p in e["path"].split("/")) and e["path"] not in result
                    and all(type(e[k]) is int and 0 <= e[k] < 1 << 64 for k in ("dev","inode","uid","mode"))
                    and e["inode"] > 0 and e["uid"] == uid and e["mode"] < 1 << 32 and not e["mode"] & 0o022, "cleanup")
            if e["type"] == "regular":
                require(stat.S_ISREG(e["mode"]) and type(e["size"]) is int and 0 <= e["size"] <= 83818578
                        and isinstance(e["sha256"], str) and re.fullmatch(r"[0-9a-f]{64}", e["sha256"]), "cleanup")
            else: require(stat.S_ISDIR(e["mode"]), "cleanup")
            chain = e["ancestors"]; require(isinstance(chain, list) and 1 <= len(chain) <= 16, "cleanup")
            for i, a in enumerate(chain):
                require(isinstance(a, dict) and set(a) == {"path","dev","inode","uid","mode"} and isinstance(a["path"], str)
                        and str(Path(a["path"])) == a["path"] and Path(a["path"]).is_absolute() and ".." not in Path(a["path"]).parts
                        and all(type(a[k]) is int and 0 <= a[k] < 1 << 64 for k in ("dev","inode","uid","mode"))
                        and a["inode"] > 0 and a["uid"] in (0,uid) and a["mode"] < 1 << 32 and stat.S_ISDIR(a["mode"])
                        and (a["path"] == "/" if i == 0 else str(Path(a["path"]).parent) == chain[i-1]["path"]), "cleanup")
            require(chain[-1]["path"] == str(Path(root) / Path(e["path"]).parent), "cleanup")
            result[e["path"]] = e
        return result
    old, new = validate(before), validate(after)
    for e in before:
        for a in e["ancestors"]:
            require(a["path"] not in pins or pins[a["path"]] == a, "cleanup"); pins[a["path"]] = a
        if e["type"] == "directory": pins[str(Path(root)/e["path"])] = {"path":str(Path(root)/e["path"]), **{k:e[k] for k in ("dev","inode","uid","mode")}}
    require(str(root) in pins and pins[str(root)]["uid"] == uid and pins[str(root)]["mode"] == stat.S_IFDIR | 0o700
            and "config" in old and old["config"]["mode"] == stat.S_IFDIR | 0o700, "cleanup")
    require(all(pins.get(a["path"]) == a for e in after for a in e["ancestors"]), "cleanup")
    expected = dict(old)
    for path, e in replacements.items():
        if e is None: expected.pop(path, None)
        else:
            require(isinstance(e, dict) and e.get("path") == path and e.get("type") == "regular"
                    and e.get("mode") == stat.S_IFREG | 0o600, "cleanup"); expected[path] = e
    require(json.dumps(new, sort_keys=True) == json.dumps(expected, sort_keys=True), "cleanup")
    return json.loads(json.dumps(after))


def guardian_receipt_inventory(value, root, uid, epoch_config=False, pack=False):
    """Reversible receipt encoding; live inventories keep their strict full shape."""
    ancestor_keys = ("path", "dev", "inode", "uid", "mode")
    entry_keys = ("path", "type", "dev", "inode", "uid", "mode")
    if pack:
        full = guardian_fixture_slot_transition(value, value, {}, root, uid, epoch_config)
        pool = {}
        for entry in full:
            for ancestor in entry["ancestors"]:
                require(ancestor["path"] not in pool or pool[ancestor["path"]] == ancestor, "cleanup")
                pool[ancestor["path"]] = ancestor
        names = sorted(pool); refs = {name: i for i, name in enumerate(names)}
        packed = dict(encoding="ancestor-pool-v1",
            ancestors=[[pool[name][key] for key in ancestor_keys] for name in names],
            entries=[[entry[key] for key in entry_keys] +
                [[refs[a["path"]] for a in entry["ancestors"]], entry.get("size"), entry.get("sha256")]
                for entry in full])
        expanded = guardian_receipt_inventory(packed, root, uid, epoch_config)
        require(json.dumps(expanded, sort_keys=True) == json.dumps(value, sort_keys=True), "cleanup")
        return packed
    require(type(value) is dict and set(value) == {"encoding", "ancestors", "entries"}
            and value["encoding"] == "ancestor-pool-v1", "cleanup")
    pool, rows = value["ancestors"], value["entries"]
    require(type(pool) is list and 1 <= len(pool) <= 2048 and type(rows) is list
            and 1 <= len(rows) <= 128 and all(type(a) is list and len(a) == 5 for a in pool)
            and all(type(a[0]) is str for a in pool), "cleanup")
    names = [a[0] for a in pool]
    require(names == sorted(set(names)), "cleanup")
    full, used = [], set()
    for row in rows:
        require(type(row) is list and len(row) == 9 and type(row[6]) is list
                and 1 <= len(row[6]) <= 16 and all(type(i) is int and 0 <= i < len(pool) for i in row[6]), "cleanup")
        used.update(row[6]); entry = dict(zip(entry_keys, row[:6]))
        entry["ancestors"] = [dict(zip(ancestor_keys, pool[i])) for i in row[6]]
        if row[1] == "regular": entry.update(size=row[7], sha256=row[8])
        else: require(row[1] == "directory" and row[7] is None and row[8] is None, "cleanup")
        full.append(entry)
    require(used == set(range(len(pool))), "cleanup")
    return guardian_fixture_slot_transition(full, full, {}, root, uid, epoch_config)


class GuardianFixtureIO:
    """Actual IO defaults; only explicitly supplied call seams replace them in injected tests."""
    def __init__(self, **calls):
        defaults = dict(getuid=os.getuid, open=os.open, fstat=os.fstat, stat=os.stat, fchmod=os.fchmod,
                        write=os.write, read=os.read, fsync=os.fsync, close=os.close, unlink=os.unlink, check=checkpoint,
                        snapshot=lambda root, end: inventory(root, sorted(p.name for p in root.iterdir()), end,
                            root / "bin/sing-box", 128, strict=True))
        require(set(calls) <= set(defaults) and all(callable(c) for c in calls.values()), "cleanup")
        self.__dict__.update(defaults); self.__dict__.update(calls)


class GuardianFixtureWriter:
    def __init__(self, root, cases, package, baseline, baseline_bytes, owner_uid, deadline, io=None, schedule=None):
        self.io = GuardianFixtureIO() if io is None else io
        require(type(self.io) is GuardianFixtureIO and type(owner_uid) is int and self.io.getuid() == owner_uid
                and type(self.io.getuid()) is int and 0 <= owner_uid < 1 << 32
                and isinstance(package, str) and re.fullmatch(r"[0-9a-f]{32}",package)
                and str(root) == "/private/tmp/easynet-qb-guardian-" + package, "cleanup")
        guardian_case_contexts(cases, package, schedule=schedule)
        self.schedule = schedule
        self.epoch_config = schedule == GUARDIAN_SCHEDULE
        self.root, self.cases, self.package, self.uid, self.end = Path(root), json.loads(json.dumps(cases)), package, owner_uid, deadline
        self.baseline = guardian_fixture_slot_transition(baseline, baseline, {}, self.root, self.uid, self.epoch_config)
        by_path = {e["path"]:e for e in self.baseline}
        require("config/fixture.json" in by_path and "config/case.json" not in by_path and (not self.epoch_config or "config/engine.json" not in by_path) and isinstance(baseline_bytes, bytes)
                and 0 < len(baseline_bytes) <= 1024 and by_path["config/fixture.json"]["size"] == len(baseline_bytes)
                and by_path["config/fixture.json"]["sha256"] == digest(baseline_bytes)
                and by_path["config/fixture.json"]["mode"] == stat.S_IFREG | 0o600, "cleanup")
        self.baseline_bytes = bytes(baseline_bytes); self.ledger = []; self.state = "UNEXPOSED"; self.active = None
        self.owned, self.fd_results, self.stages, self.errors, self.created, self.verified, self.prefix = {}, [], [], [], {}, {}, {}
        self.expected = {}; self.current = self.baseline; self.hook = None; self.published = False; self.root_fd = self.config_fd = None
        self.publication = None; self._restoring = None; self.stage = "initial"
        self._receipt_publication = None
        self._epoch_runner = None; self._normal_completion = None; self._c26_completion = None; self._b_completion = None
        self.pins = {a["path"]:a for e in self.baseline for a in e["ancestors"]}
        self.pins[str(self.root/"config")] = {"path":str(self.root/"config"), **{k:by_path["config"][k] for k in ("dev","inode","uid","mode")}}
    def _slot_caps(self):
        return {"config/fixture.json":1024,"config/case.json":16384} | ({"config/engine.json":32768} if self.epoch_config else {})
    def install_engine_config(self, raw, controller, hook):
        require(self.epoch_config and self.state == "ACTIVE_UNEXPOSED" and self.active is not None
                and len(self.active["slots"]) == 2 and not self.owned and not self.errors
                and type(controller) is GuardianPublicationController and controller.hook is hook
                and type(hook) is GuardianPublicationHook and hook.phase == "renderer"
                and hook.wait_receipt is hook._actual_wait and hook.fd_closed_proved and hook._consumed and not hook._published
                and type(raw) is bytes and 0 < len(raw) <= 32768,"cleanup")
        try:
            self.root_fd = self._acquire(str(self.root),os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,"engine-root")
            self.config_fd = self._acquire("config",os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,"engine-config",self.root_fd)
            entry = self._write_slot("config/engine.json",raw)
            self.active["slots"].append(dict(path="config/engine.json",bytes=raw.hex(),sha256=digest(raw),size=len(raw),mode=0o600,
                                           priorIdentity=None,afterIdentity=entry))
        except Exception as error:
            self.state = "BLOCKED"; self.errors.append(dict(stage=self.stage,code=getattr(error,"code","cleanup")))
            raise
        finally:
            for fd in list(self.owned): self._close(fd)
            self.root_fd = self.config_fd = None
            if any(c["rc"] != 0 for c in self.fd_results): self.state = "BLOCKED"
        require(self.state == "ACTIVE_UNEXPOSED" and not self.errors,"cleanup")
        return entry

    def begin_publication_read(self, controller, hook):
        require(type(controller) is GuardianPublicationController and controller.root == self.root
                and type(hook) is GuardianPublicationHook and hook.controller is controller and controller.hook is hook
                and hook.phase == "renderer" and self.state == "ACTIVE_UNEXPOSED" and self.published
                and self.active is not None and not self.owned and self.hook is None,"cleanup")
        self._check_inventory()
        lease = (controller,hook,self.active,json.dumps(self.active,sort_keys=True,separators=(",",":")),
                 json.dumps(self.current,sort_keys=True,separators=(",",":")))
        self._publication_lease = lease; self.state = "RENDER_HELD"; return lease
    def finish_publication_read(self, controller, hook, lease):
        require(self.state == "RENDER_HELD" and self._publication_lease is lease and lease[0] is controller
                and lease[1] is hook and self.active is lease[2] and self.root == controller.root
                and self.active is not None and json.dumps(self.active,sort_keys=True,separators=(",",":")) == lease[3]
                and json.dumps(self.current,sort_keys=True,separators=(",",":")) == lease[4]
                and hook.controller is controller and hook.wait_receipt is hook._actual_wait and hook.proc is hook.wait_receipt.proc and hook.wait_receipt.status == 0
                and hook.fd_closed_proved and hook._record_bytes == guardian_publication_record_bytes(hook._record),"cleanup")
        self._check_inventory(); self._publication_lease = None; self.state = "ACTIVE_UNEXPOSED"
    def _acquire(self, name, flags, kind, dir_fd=None):
        self.stage = "open:"+kind; self.io.check(self.end); fd = self.io.open(name, flags, 0o600, dir_fd=dir_fd)
        require(type(fd) is int and fd >= 0 and fd not in self.owned, "cleanup")
        self.owned[fd] = kind; self.stages.append(dict(op="open", kind=kind, fd=fd)); return fd
    def _close(self, fd):
        if fd not in self.owned: return False
        kind = self.owned.pop(fd)
        try: require(self.io.close(fd) is None,"cleanup"); result = dict(fd=fd,kind=kind,rc=0,errno=0)
        except Exception as error:
            number = getattr(error,"errno",None); number = number if type(number) is int else None
            result = dict(fd=fd,kind=kind,rc=-1,errno=number)
            self.errors.append(dict(stage="close",kind=kind,errno=number,code="cleanup",exception=type(error).__name__))
        self.fd_results.append(result); return result["rc"] == 0
    def _check_inventory(self):
        self.stage = "inventory"; self.io.check(self.end)
        current = self.io.snapshot(self.root, self.end)
        self.current = guardian_fixture_slot_transition(self.baseline, current, self.expected, self.root, self.uid, self.epoch_config)
        for path, fd in ((str(self.root),self.root_fd),(str(self.root/"config"),self.config_fd)):
            if fd is not None:
                actual = guardian_fixture_io_identity(self.io.fstat(fd), "directory", self.uid)
                observed = guardian_fixture_io_identity(self.io.stat(path,follow_symlinks=False), "directory", self.uid)
                require(actual == observed == {k:self.pins[path][k] for k in actual}, "cleanup")
        return self.current
    def _verify_slot(self, path, identity, raw):
        require(path in self._slot_caps() and isinstance(raw, bytes) and len(raw) <= self._slot_caps()[path], "cleanup")
        self.stage = "verify:"+path
        name = Path(path).name; before = guardian_fixture_io_identity(self.io.stat(name,dir_fd=self.config_fd,follow_symlinks=False),"regular",self.uid, self._slot_caps()[path])
        require(before == identity and before["size"] == len(raw), "cleanup")
        fd = self._acquire(name,os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK,"verify:"+path,self.config_fd)
        primary = None
        try:
            require(guardian_fixture_io_identity(self.io.fstat(fd),"regular",self.uid, self._slot_caps()[path]) == identity,"cleanup")
            data = bytearray(); self.stage = "read:"+path
            while True:
                self.io.check(self.end)
                try: chunk = self.io.read(fd,min(4096,len(raw)+1-len(data)))
                except InterruptedError: continue
                require(isinstance(chunk,bytes) and len(data)+len(chunk) <= len(raw),"cleanup")
                if not chunk: break
                data.extend(chunk)
            require(bytes(data) == raw and guardian_fixture_io_identity(self.io.fstat(fd),"regular",self.uid, self._slot_caps()[path]) == identity,"cleanup")
        except Exception as error:
            primary = error; raise
        finally:
            closed = self._close(fd)
            if not closed and primary is None:
                self.stage = "close:"+self.fd_results[-1]["kind"]; raise Reject("cleanup")
        require(guardian_fixture_io_identity(self.io.stat(name,dir_fd=self.config_fd,follow_symlinks=False),"regular",self.uid, self._slot_caps()[path]) == identity,"cleanup")
        self._check_inventory(); self.stages.append(dict(op="verify",path=path,sha256=digest(raw),size=len(raw)))
        return before
    def _remove_registered(self, path, entry, raw):
        self._check_inventory(); require(entry is not None and entry["path"] == path,"cleanup")
        info = guardian_fixture_io_identity(self.io.stat(Path(path).name,dir_fd=self.config_fd,follow_symlinks=False),"regular",self.uid, self._slot_caps()[path])
        require(all(info[k] == entry[k] for k in ("dev","inode","uid","mode","size")) and digest(raw) == entry["sha256"],"cleanup")
        self._verify_slot(path,info,raw); self.io.check(self.end)
        self.stage = "unlink:"+path
        require(self.io.unlink(Path(path).name,dir_fd=self.config_fd) is None,"cleanup"); self.expected[path] = None
        self.stages.append(dict(op="unlink",path=path,inode=info["inode"])); self._check_inventory()
    def _write_slot(self, path, raw):
        self._check_inventory(); require(path in self._slot_caps() and isinstance(raw,bytes)
                and 0 < len(raw) <= self._slot_caps()[path],"cleanup")
        try: self.io.stat(Path(path).name,dir_fd=self.config_fd,follow_symlinks=False)
        except FileNotFoundError: pass
        else: raise Reject("cleanup")
        fd = self._acquire(Path(path).name,os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_NONBLOCK,"write:"+path,self.config_fd)
        primary = None
        try:
            initial = guardian_fixture_io_identity(self.io.fstat(fd),"regular",self.uid, self._slot_caps()[path]); require(initial["size"] == 0,"cleanup")
            self.created[path] = dict(initial); self.prefix[path] = b""
            self.stage = "fchmod:"+path
            require(self.io.fchmod(fd,0o600) is None,"cleanup"); actual = guardian_fixture_io_identity(self.io.fstat(fd),"regular",self.uid, self._slot_caps()[path])
            require(all(actual[k] == initial[k] for k in ("dev","inode","uid","nlink")) and actual["mode"] == stat.S_IFREG | 0o600,"cleanup")
            self.created[path] = dict(actual)
            chain = next(e["ancestors"] for e in self.baseline if e["path"] == "config/fixture.json")
            def entry(value, data): return dict(path=path,type="regular",ancestors=chain,sha256=digest(data), **{k:value[k] for k in ("dev","inode","uid","mode","size")})
            self.expected[path] = entry(actual,b"")
            while len(self.prefix[path]) < len(raw):
                self.io.check(self.end)
                require(len(self.stages) < 128,"overflow")
                self.stage = "write:"+path
                try: count = self.io.write(fd,raw[len(self.prefix[path]):])
                except InterruptedError: continue
                require(type(count) is int and 0 < count <= len(raw)-len(self.prefix[path]),"cleanup")
                self.prefix[path] += raw[len(self.prefix[path]):len(self.prefix[path])+count]
                actual = guardian_fixture_io_identity(self.io.fstat(fd),"regular",self.uid, self._slot_caps()[path])
                require(all(actual[k] == self.created[path][k] for k in ("dev","inode","uid","mode","nlink")) and actual["size"] == len(self.prefix[path]),"cleanup")
                self.created[path] = dict(actual); self.expected[path] = entry(actual,self.prefix[path])
                self.stages.append(dict(op="write",path=path,count=count))
            self.stage = "fsync:"+path
            require(self.io.fsync(fd) is None,"cleanup"); self.stages.append(dict(op="fsync",path=path))
            require(guardian_fixture_io_identity(self.io.fstat(fd),"regular",self.uid, self._slot_caps()[path]) == self.created[path],"cleanup")
        except Exception as error:
            primary = error; raise
        finally:
            closed = self._close(fd)
            if not closed and primary is None:
                self.stage = "close:"+self.fd_results[-1]["kind"]; raise Reject("cleanup")
        verified = self._verify_slot(path,self.created[path],raw); self.verified[path] = verified
        self.stage = "directory-fsync"
        self.io.check(self.end); require(self.io.fsync(self.config_fd) is None,"cleanup"); self.stages.append(dict(op="directory-fsync",path="config"))
        return self.expected[path]
    def _enable_pooled_receipt(self, controller, hook):
        require(type(controller) is GuardianPublicationController and controller.root == self.root
                and controller.state == "PUBLISHED" and type(hook) is GuardianPublicationHook
                and hook is controller.hook and hook.controller is controller and hook.phase == "renderer"
                and type(hook.wait_receipt) is PublicationWaitReceipt and hook.wait_receipt.hook is hook
                and hook.wait_receipt.proc is hook.proc and hook.wait_receipt.status == 0
                and hook.fd_closed_proved and len(hook._eof) == 2 and controller.published is not None, "cleanup")
        require(self._receipt_publication is None or self._receipt_publication[0] is controller, "cleanup")
        if self._receipt_publication is None:
            self._receipt_publication = (controller, hook, hook.wait_receipt)

    def _receipt(self, preflight=False):
        def encoded(value): return json.dumps(value,sort_keys=True,separators=(",",":")).encode()
        def identity(entry):
            return None if entry is None else {k:entry[k] for k in ("dev","inode","uid","mode","size","sha256") if k in entry}
        ctx = self.active["ctx"] if self.active else None
        slots = [{k:slot[k] for k in ("path","sha256","size","mode")} |
                 {k:identity(slot.get(k)) for k in ("priorIdentity","afterIdentity")}
                 for slot in self.active["slots"]] if self.active else []
        value = dict(task="NATIVE-FIXTURE-WRITER-1",schema=1,disposition="file-transaction-candidate",producerQualified=False,runtimeEligible=False,
                     state=self.state,error=self.errors[-1] if self.errors else None,errors=self.errors,
                     ctx={k:ctx[k] for k in ("schema","packageToken","caseIndex","caseName","caseToken")} if ctx else None,
                     generation=self.active["generation"] if self.active else None,consumedNonce=self.active["nonce"] if self.active else None,
                     nonceLedger=dict(count=len(self.ledger),sha256=digest(encoded(self.ledger))),slots=slots,
                     created=self.created,verified=self.verified,expected={p:identity(e) for p,e in self.expected.items()},
                     stages=self.stages,fd_results=self.fd_results,currentInventory=self.current,
                     publication=dict(sha256=digest(self.publication.encode()),size=len(self.publication.encode())) if self.publication is not None else None)
        raw = encoded(value)
        if len(raw) > 12288 and self._receipt_publication is not None:
            controller, hook, receipt = self._receipt_publication
            require(type(controller) is GuardianPublicationController and controller.root == self.root
                    and type(hook) is GuardianPublicationHook and hook.controller is controller
                    and hook.phase == "renderer" and type(receipt) is PublicationWaitReceipt
                    and receipt is hook.wait_receipt and receipt.hook is hook and receipt.proc is hook.proc
                    and receipt.status == 0 and hook.fd_closed_proved and len(hook._eof) == 2, "cleanup")
            value["currentInventory"] = guardian_receipt_inventory(self.current, self.root, self.uid, self.epoch_config, pack=True)
            raw = encoded(value)
        if preflight:
            # Reserve 20 KiB for two replacement identities, <=128 write stages,
            # both transaction close proofs, restoration and bounded failures.
            require(len(raw) <= 12288,"overflow")
        elif len(raw) > 32768:
            self.state = "BLOCKED"; self.published = False
            causes = [{k:(v[:256] if isinstance(v,str) else v) for k,v in e.items()
                       if isinstance(v,str) or v is None or type(v) is int} for e in self.errors]
            value = {k:value[k] for k in ("task","schema","disposition","producerQualified","runtimeEligible","ctx","generation","consumedNonce","nonceLedger","publication")}
            value.update(state="BLOCKED",error="overflow",effects="unproved-retained",errors=causes[:14]+causes[-2:],
                         primaryCause=next((e for e in reversed(causes) if e.get("stage") != "close"),None),
                         cleanupCause=next((e for e in reversed(causes) if e.get("stage") == "close"),None),
                         evidence=dict(sha256=digest(raw),size=len(raw),inventory_count=len(self.current),
                                       stage_count=len(self.stages),fd_count=len(self.fd_results),error_count=len(self.errors)),
                         fd_results=self.fd_results[:32])
            # The complete plan, inventory, stages and original causes remain
            # on this nominal writer. This bounded refusal never proves cleanup.
            raw = encoded(value)
        require(len(raw) <= 32768,"overflow")
        return json.loads(raw)
    def prepare(self, ctx, index, generation, fixture):
        require(self.state == "UNEXPOSED" and self.active is None,"cleanup")
        ledger_size = len(self.ledger)
        try:
            self.fd_results = []; self.stages = []; self.errors = []; self.publication = None; self._restoring = None; self.stage = "prepare"
            plan = guardian_fixture_epoch(ctx,self.cases,index,generation,self.ledger,fixture,self.baseline,self.baseline,self.uid,schedule=self.schedule)
            plan = json.loads(json.dumps(plan)); plan["generation"] = generation; self.active = plan; self.state = "ACTIVE_UNEXPOSED"
            self.expected = {}; self.created = {}; self.verified = {}; self.prefix = {}; self.published = False
            self._check_inventory(); self._receipt(preflight=True)
            self.root_fd = self._acquire(str(self.root),os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW,"root")
            self.config_fd = self._acquire("config",os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW,"config",self.root_fd)
            self._check_inventory()
            prior = next(e for e in self.baseline if e["path"] == "config/fixture.json")
            self._remove_registered("config/fixture.json",prior,self.baseline_bytes)
            for slot in plan["slots"]:
                slot["afterIdentity"] = self._write_slot(slot["path"],bytes.fromhex(slot["bytes"]))
            self._check_inventory(); self.published = True
        except Exception as error:
            if self.active is None and len(self.ledger) > ledger_size:
                self.active = dict(ctx=json.loads(json.dumps(ctx)),generation=generation,nonce=self.ledger[-1],slots=[])
            self.errors.append(dict(stage=self.stage,errno=getattr(error,"errno",None),code=getattr(error,"code","cleanup")))
            if self.active is None or isinstance(error,Reject) or getattr(error,"errno",None) == errno.EEXIST: self.state = "BLOCKED"
        finally:
            for fd in list(self.owned): self._close(fd)
            self.root_fd = self.config_fd = None
            if any(c["rc"] != 0 for c in self.fd_results): self.state = "BLOCKED"; self.published = False
        receipt = self._receipt()
        if self.active is not None:
            self.publication = json.dumps(receipt,sort_keys=True,separators=(",",":"))
        return receipt
    def rollback_unexposed(self):
        permitted = self.state == "ACTIVE_UNEXPOSED" or (self.state == "EXPOSED" and self.hook is not None
                     and ((type(self._restoring) is C26WaitReceipt and self._restoring is self.hook.wait_receipt)
                     or (type(self._restoring) is NormalRestoreBarrier and type(self.hook) is GuardianNormalOwnerHook
                         and self._restoring is self.hook._barrier and self._restoring.receipt is self.hook.wait_receipt)))
        require(permitted and self.active is not None and not self.owned
                and self.fd_results and all(c["rc"] == 0 for c in self.fd_results),"cleanup")
        try:
            self._check_inventory()
            self.root_fd = self._acquire(str(self.root),os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW,"restore-root")
            self.config_fd = self._acquire("config",os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW,"restore-config",self.root_fd)
            for path in (("config/engine.json","config/case.json","config/fixture.json") if self.epoch_config else ("config/case.json","config/fixture.json")):
                e = next((item for item in self.current if item["path"] == path),None)
                if e is not None:
                    if path in self.created:
                        require(all(self.created[path][k] == e[k] for k in ("dev","inode","uid","mode","size")),"cleanup")
                        self._remove_registered(path,e,self.prefix[path])
                    else:
                        require(path == "config/fixture.json" and e == next(item for item in self.baseline if item["path"] == path),"cleanup")
                        self._remove_registered(path,e,self.baseline_bytes)
            self._write_slot("config/fixture.json",self.baseline_bytes); self._check_inventory()
            self.baseline = json.loads(json.dumps(self.current)); self.published = False
        except Exception as error:
            self.state = "BLOCKED"; self.errors.append(dict(stage=self.stage,errno=getattr(error,"errno",None),code=getattr(error,"code","cleanup")))
        finally:
            for fd in list(self.owned): self._close(fd)
            self.root_fd = self.config_fd = None
            if any(c["rc"] != 0 for c in self.fd_results): self.state = "BLOCKED"
        if self.state != "BLOCKED": self.state = "UNEXPOSED"
        receipt = self._receipt()
        if self.state == "UNEXPOSED":
            self.active = None
            if self.epoch_config: self.hook = None
        else: error = Reject("cleanup"); error.writer_receipt = receipt; raise error
        return receipt
    def arm(self, hook):
        require(type(self) is GuardianFixtureWriter and self.state == "ACTIVE_UNEXPOSED" and self.published
                and not self.errors and not self.owned and type(hook) in (GuardianCaptureHook,GuardianNormalOwnerHook) and hook.proc is None
                and hook.token == self.active["ctx"]["caseToken"] and type(hook.generation) is int
                and hook.generation == self.active["generation"] and self.verified.keys() == self.created.keys()
                and len(self.verified) == (3 if self.epoch_config else 2) and self.fd_results and all(c["rc"] == 0 for c in self.fd_results),"cleanup")
        if type(hook) is GuardianNormalOwnerHook:
            require(hook.deadline == self.end and hook.ctx == self.active["ctx"] and hook.fixture_hash ==
                    next(s["sha256"] for s in self.active["slots"] if s["path"] == "config/fixture.json"),"cleanup")
        self._check_inventory(); self.hook = hook; self.state = "EXPOSED"
    def restore_c26(self, hook, record, envelope):
        try:
            require(self.state == "EXPOSED" and hook is self.hook and type(hook) is GuardianCaptureHook
                    and type(hook.wait_receipt) is C26WaitReceipt and hook.wait_receipt.proc is hook.proc,"cleanup")
            require(hook.token == self.active["ctx"]["caseToken"] and hook.generation == self.active["generation"]
                    and json.dumps(hook.publish(record),sort_keys=True,separators=(",",":")) == json.dumps(envelope,sort_keys=True,separators=(",",":")),"cleanup")
            self._restoring = hook.wait_receipt
            return self.rollback_unexposed()
        except Exception as failure:
            self.state = "BLOCKED"; self.errors.append(dict(stage="C26-restore",code=getattr(failure,"code","cleanup")))
            error = Reject("cleanup"); error.writer_receipt = self._receipt(); raise error from None
        finally: self._restoring = None

    def restore_normal(self, hook, record):
        try:
            require(self.state == "EXPOSED" and self.active is not None and hook is self.hook
                    and type(hook) is GuardianNormalOwnerHook and type(hook._barrier) is NormalRestoreBarrier
                    and hook._barrier.hook is hook and hook._barrier.receipt is hook.wait_receipt
                    and hook.ctx == self.active["ctx"] and hook.generation == self.active["generation"]
                    and hook.deadline == self.end,"reap_unproved")
            hook.publish(record)
            self._restoring = hook._barrier
            receipt = self.rollback_unexposed()
            self._normal_completion = hook._barrier
            return receipt
        except Exception as failure:
            self.state = "BLOCKED"; self.errors.append(dict(stage="normal-restore",code=getattr(failure,"code","cleanup")))
            error = Reject("cleanup"); error.writer_receipt = self._receipt(); raise error from None
        finally: self._restoring = None

# Normal-only proof admission; C26 v1 parsing and authority remain separate.
def guardian_normal_encode(value, maximum=16384):
    raw = (json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=True)+"\n").encode("ascii")
    require(0 < len(raw) <= maximum and b"\\" not in raw,"reap_unproved")
    return raw

def guardian_normal_json(raw, maximum):
    def pairs(items):
        result = {}
        for k,v in items:
            require(k not in result,"reap_unproved"); result[k] = v
        return result
    def bad(_): raise Reject("reap_unproved")
    require(type(raw) is bytes and 0 < len(raw) <= maximum and raw.endswith(b"\n")
            and raw.count(b"\n") == 1 and raw.isascii() and b"\\" not in raw,"reap_unproved")
    try: value = json.loads(raw,object_pairs_hook=pairs,parse_float=bad,parse_constant=bad)
    except (ValueError,TypeError,RecursionError): raise Reject("reap_unproved") from None
    nodes = [0]
    schema2 = type(value) is dict and value.get("v") == 2 and type(value.get("v")) is int and value.get("kind") == "c26-effects"
    def bounded(v, depth=0, path=()):
        nodes[0] += 1; require(depth <= 12 and nodes[0] <= 2048,"reap_unproved")
        if type(v) is dict:
            require(len(v) <= 24,"reap_unproved")
            for k,x in v.items(): require(type(k) is str and len(k) <= 256,"reap_unproved"); bounded(x,depth+1,path+(k,))
        elif type(v) is list:
            require(len(v) <= 64,"reap_unproved")
            for i,x in enumerate(v): bounded(x,depth+1,path+(i,))
        elif type(v) is str:
            hex_field = schema2 and path == ("effects","fdManifest","E","registeredRaw")
            require(len(v) <= (1024 if hex_field else 256) and all(32 <= ord(c) <= 126 for c in v),"reap_unproved")
            if hex_field: require(len(v) > 0 and len(v)%2 == 0 and re.fullmatch(r"[0-9a-f]+",v),"reap_unproved")
        else: require(v is None or type(v) in (int,bool),"reap_unproved")
    bounded(value); require(guardian_normal_encode(value,maximum) == raw,"reap_unproved"); return value

def guardian_normal_envelope(raw, ctx, cases, generation, fixture_hash, s_pid, b_pid, uid):
    err = "reap_unproved"
    integer = lambda n,a,z: type(n) is int and a <= n < z
    def keys(v,k): require(type(v) is dict and set(v) == set(k.split()),err)
    def birth(v):
        keys(v,"pid parent uid group session seconds micros status")
        require(all(integer(v[k],2,1<<31) for k in ("pid","parent","group","session"))
                and integer(v["uid"],0,1<<32) and v["uid"] == uid and integer(v["seconds"],1,1<<64)
                and integer(v["micros"],0,1000000) and integer(v["status"],0,1<<32),err)
    def closes(v, expected=None):
        require(type(v) is list and 0 < len(v) <= 64,err)
        for c in v:
            keys(c,"fd rc errno"); require(integer(c["fd"],0,1<<31) and type(c["rc"]) is int and c["rc"] == 0
                                           and type(c["errno"]) is int and c["errno"] == 0,err)
        fds = [c["fd"] for c in v]; require(len(set(fds)) == len(fds) and (expected is None or set(fds) == set(expected)),err)
    def drain(v):
        keys(v,"fds eof bytes closes"); require(type(v["fds"]) is list and len(v["fds"]) == 2
            and all(integer(n,0,1<<31) for n in v["fds"]) and len(set(v["fds"])) == 2
            and type(v["eof"]) is list and len(v["eof"]) == 2 and all(type(n) is int for n in v["eof"])
            and set(v["eof"]) == set(v["fds"]) and type(v["bytes"]) is list and len(v["bytes"]) == 2
            and all(integer(n,0,65537) for n in v["bytes"]),err); closes(v["closes"],v["fds"])
    def resources(v):
        require(type(v) is list and 0 < len(v) <= 64,err)
        for r in v:
            keys(r,"kind rc"); require(type(r["kind"]) is str and re.fullmatch(r'[!#-\[\]-~]{1,64}',r["kind"])
                                         and type(r["rc"]) is int and r["rc"] == 0,err)
    def wait(v,pid):
        keys(v,"kind pid status"); require(v["kind"] == "direct_wait" and integer(v["pid"],2,1<<31)
            and v["pid"] == pid and integer(v["status"],-(1<<31),1<<31),err)
    faults = {"none","invalid_fixture","identity","profile","denial","spawn","readiness","overflow","timeout","cancelled","cleanup","reap_unproved"}
    value = guardian_normal_json(raw,16384)
    integrated = ctx.get("schedule") == GUARDIAN_SCHEDULE
    keys(value,"v kind run generation caseIndex caseName contextHash fixtureHash s outcome error children engine resources errors disposition runtimeEligible terminal registeredEngine"+(" engineConfigHash controlChild" if integrated else ""))
    guardian_case_contexts(cases,ctx["packageToken"],ctx["consumedNonces"],ctx,ctx.get("schedule"))
    index = ctx["caseIndex"]; case = cases[index]
    require(type(value["v"]) is int and value["v"] == (2 if integrated else 1) and value["kind"] == "normal-owner" and value["run"] == ctx["caseToken"]
            and integer(value["generation"],1,4) and value["generation"] == generation
            and integer(value["caseIndex"],0,70) and value["caseIndex"] == index and value["caseName"] == case["name"]
            and value["contextHash"] == digest(guardian_normal_encode(ctx)) and value["fixtureHash"] == fixture_hash
            and re.fullmatch(r"[0-9a-f]{64}",fixture_hash) and value["outcome"] == "passed" and value["error"] == "none"
            and value["errors"] == [] and value["disposition"] == "normal-owner-candidate" and value["runtimeEligible"] is False,err)
    birth(value["s"]); supervisor = value["s"]
    require(supervisor["pid"] == supervisor["group"] == supervisor["session"] == s_pid and supervisor["parent"] == b_pid,err)
    c15 = integrated and index in (34,35); early_g = integrated and index == 60
    roles = {"G","H","echo"} if case["engine"] else {"G","H"} if c15 else {"helper"}
    if integrated: require(type(value["engineConfigHash"]) is str and re.fullmatch(r"[0-9a-f]{64}",value["engineConfigHash"]),err)
    children = value["children"]; require(type(children) is list and len(children) == len(roles),err)
    owned = {}
    for c in children:
        keys(c,"role birth wait drain resources"); require(c["role"] in ("G","H","echo","helper") and c["role"] not in owned,err)
        birth(c["birth"]); require(c["birth"]["parent"] == s_pid and c["birth"]["session"] == s_pid
            and c["birth"]["group"] == (c["birth"]["pid"] if c["role"] == "G" or c["role"] == "helper" and early_g else s_pid),err)
        wait(c["wait"],c["birth"]["pid"]); drain(c["drain"]); resources(c["resources"]); owned[c["role"]] = c
    require(set(owned) == roles
            and len({c["birth"]["pid"] for c in children}) == len(children),err); closes(value["resources"])
    closed = {c["fd"]:c for c in value["resources"]}
    require(all(closed.get(c["fd"]) == c for child in children for c in child["drain"]["closes"]),err)
    require(len({fd for child in children for fd in child["drain"]["fds"]}) == 2*len(children),err)
    terminal, registered, engine = value["terminal"],value["registeredEngine"],value["engine"]
    if integrated and value["controlChild"] is not None:
        require(index in (18,19,20,61),err); child = value["controlChild"]; keys(child,"birth wait drain writers resources")
        birth(child["birth"]); parent = owned["helper"]["birth"]; require(child["birth"]["parent"] == parent["pid"] and child["birth"]["group"] == parent["group"] and child["birth"]["session"] == parent["session"],err)
        wait(child["wait"],child["birth"]["pid"]); drain(child["drain"]); closes(child["writers"],[7,8]); resources(child["resources"])
    elif integrated: require(index not in (18,19,20,61),err)
    if not case["engine"] and not c15:
        require(terminal is registered is engine is None and (integrated or case["action"] not in ("fork","double-fork","setsid","setpgid","inherited-read","inherited-write","inherited-network")),err); return value
    g = owned["G"]["birth"]; require(g["group"] == g["pid"],err)
    if registered is not None:
        birth(registered); require(registered["parent"] == g["pid"] and registered["group"] == g["group"]
                                   and registered["session"] == g["session"],err)
    if terminal is None:
        require(case["action"] == "guardian-kill" and registered is not None and owned["G"]["wait"]["status"] != 0,err)
        keys(engine,"kind birth heldLeader samples"); require(engine["kind"] == "os_orphan" and engine["birth"] == registered and engine["heldLeader"] == g,err)
        samples = engine["samples"]; require(type(samples) is list and len(samples) == 2,err)
        for x in samples:
            keys(x,"at_ms pid proc_result proc_errno pgid_result pgid_errno")
            require(integer(x["at_ms"],0,1<<53) and integer(x["pid"],2,1<<31) and x["pid"] == registered["pid"]
                and all(type(x[k]) is int for k in ("proc_result","proc_errno","pgid_result","pgid_errno"))
                and (x["proc_result"],x["proc_errno"],x["pgid_result"],x["pgid_errno"]) == (0,errno.ESRCH,-1,errno.ESRCH),err)
        require(samples[1]["at_ms"] >= samples[0]["at_ms"]+10,err); return value
    keys(terminal,"v kind run generation guardian engine error inherited output"+(" controlInputHash" if integrated else ""))
    require(type(terminal["v"]) is int and terminal["v"] == (2 if integrated else 1) and terminal["kind"] == "normal-terminal" and terminal["run"] == value["run"]
            and type(terminal["generation"]) is int and terminal["generation"] == generation and terminal["error"] in faults,err)
    birth(terminal["guardian"]); require(all(terminal["guardian"][k] == g[k] for k in g if k != "status") and owned["G"]["wait"]["status"] == 0,err)
    guardian_normal_encode(terminal,8192); closes(terminal["inherited"],[3,4,6,7,8]); drain(terminal["output"])
    if integrated:
        if c15:
            expected = ('{"v":1,"v":1,"run":"'+value["run"]+'","generation":'+str(generation)+',"op":"start"}\n').encode() if index == 34 else ('{"v":1,"run":"'+value["run"]+'","generation":'+str(generation+1)+',"op":"start"}\n').encode()
            require(terminal["engine"] is registered is engine is value["controlChild"] is None and terminal["error"] == "invalid_fixture"
                    and terminal["controlInputHash"] == digest(expected) and terminal["output"]["bytes"] == [0,0],err); return value
        require(terminal["controlInputHash"] is None,err)
    e = terminal["engine"]
    if e is None:
        require(case["action"] == "cancel-before" and registered is engine is None,err); return value
    keys(e,"birth wait drain writers resources"); birth(e["birth"]); require(e["birth"] == registered and registered is not None,err)
    wait(e["wait"],registered["pid"]); drain(e["drain"]); closes(e["writers"],[7,8]); resources(e["resources"])
    require(e["drain"] == terminal["output"] and e["writers"] == [c for c in terminal["inherited"] if c["fd"] in (7,8)],err)
    keys(engine,"kind pid terminalHash"); require(engine["kind"] == "direct_terminal" and type(engine["pid"]) is int
        and engine["pid"] == registered["pid"] and engine["terminalHash"] == digest(guardian_normal_encode(terminal,8192)),err)
    return value

# Pinned trusted producer receipts; never evidence of historical sandbox denial.
class PublicationWaitReceipt:
    def __init__(self, hook, proc, status, authority):
        require(type(hook) is GuardianPublicationHook and authority is hook._authority
                and proc is hook.proc and type(status) is int and status == proc.returncode == 0,"reap_unproved")
        self.hook,self.proc,self.status,self._authority = hook,proc,status,authority

class GuardianPublicationHook:
    def __init__(self, controller, phase, argv, env, deadline):
        require(type(controller) is GuardianPublicationController and phase in ("compiler","renderer")
                and controller.state == ("COMPILING" if phase == "compiler" else "RENDERING")
                and type(deadline) in (int,float) and math.isfinite(deadline) and deadline > time.monotonic(),"cleanup")
        self.controller,self.phase,self.deadline = controller,phase,deadline
        self.argv,self.env,self.root = tuple(argv),dict(env),controller.root
        self._binding = digest(json.dumps([list(argv),env,str(self.root),deadline,controller.frozen_digest],sort_keys=True,separators=(",",":")).encode())
        self.proc = None; self.pass_fds = (); self.wait_receipt = None; self._actual_wait = None; self._authority = object()
        self._streams = (); self._selector = None; self._eof = set(); self._closed = {}; self.close_errors = []
        self.fd_closed_proved = False; self._record = None; self._record_bytes = None; self._output = None; self._published = False
    def environment(self, env):
        require(env == self.env,"reap_unproved"); return dict(env)
    def bind_selector(self, selector):
        require(self._selector is None,"reap_unproved"); self._selector = selector
    def bind(self, proc):
        require(self.proc is None,"reap_unproved"); self.proc = proc
        require(type(proc.pid) is int and proc.pid > 1 and signal.getsignal(signal.SIGCHLD) == signal.SIG_DFL
                and os.getpgid(proc.pid) == os.getsid(proc.pid) == proc.pid,"reap_unproved")
    def bind_outputs(self, streams, selector):
        require(self.proc is not None and not self._streams and tuple(streams) == (self.proc.stdout,self.proc.stderr)
                and selector is self._selector and all(s is not None for s in streams) and streams[0] is not streams[1],"reap_unproved")
        self._streams = tuple(streams)
    def observed_eof(self, stream):
        require(stream in self._streams and stream not in self._eof,"reap_unproved"); self._eof.add(stream)
    def tick(self): require(time.monotonic() < self.deadline,"timeout")
    def before_reap(self): require(len(self._eof) == 2,"reap_unproved")
    def record_wait(self, proc, status):
        require(self.wait_receipt is None,"reap_unproved"); self.before_reap()
        self.wait_receipt = PublicationWaitReceipt(self,proc,status,self._authority)
        self._actual_wait = self.wait_receipt
    def close_object(self, obj):
        require((obj in self._streams or obj is self._selector) and id(obj) not in self._closed,"cleanup")
        self._closed[id(obj)] = -1
        try:
            require(obj.close() is None and (obj.get_map() is None if obj is self._selector else obj.closed is True),"cleanup")
            self._closed[id(obj)] = 0
        except Exception as error: self.close_errors.append(type(error).__name__[:64])
    def close(self):
        self.fd_closed_proved = len(self._streams) == 2 and len(self._closed) == 3 and all(v == 0 for v in self._closed.values()) and not self.close_errors
    def publish(self, record, stdout, stderr):
        require(not self._published and self.controller.hook is self and type(self.wait_receipt) is PublicationWaitReceipt
                and self.wait_receipt is self._actual_wait and self.wait_receipt.hook is self and self.wait_receipt.proc is self.proc and self.wait_receipt._authority is self._authority
                and self.wait_receipt.status == self.proc.returncode == 0 and self.fd_closed_proved and len(self._eof) == 2
                and all(record.get(k) is True for k in ("reaped","drained","fd_closed")) and type(record.get("exit")) is int
                and record["exit"] == 0 and record["primary_error"] == "none"
                and type(stdout) is bytes and type(stderr) is bytes and max(len(stdout),len(stderr)) <= 65536,"reap_unproved")
        self._record,self._record_bytes,self._output = record,guardian_publication_record_bytes(record),(bytes(stdout),bytes(stderr))
        self._published = True
        return dict(phase=self.phase,commandHash=digest(self._record_bytes),stdoutHash=digest(stdout),stderrHash=digest(stderr),binding=self._binding,runtimeEligible=False)
    def consume(self, phase):
        require(self._binding == digest(json.dumps([list(self.argv),self.env,str(self.root),self.deadline,self.controller.frozen_digest],sort_keys=True,separators=(",",":")).encode()),"reap_unproved")
        require(self.controller.hook is self and self.phase == phase and self._published
                and self._record_bytes == guardian_publication_record_bytes(self._record) and self.wait_receipt is self._actual_wait and self.wait_receipt.hook is self
                and self.wait_receipt.proc is self.proc and self.wait_receipt._authority is self._authority
                and self.wait_receipt.status == self.proc.returncode == 0 and self.fd_closed_proved,"reap_unproved")
        self._published = False; self._consumed = True; return self._output


def guardian_publication_snapshot(root, end):
    items = inventory(root,sorted(p.name for p in root.iterdir()),end,entry_cap=128,strict=True)
    links = {}
    for e in items:
        checkpoint(end)
        if e["type"] != "regular": continue
        p = root/e["path"]; before = p.lstat()
        require((before.st_dev,before.st_ino,before.st_uid,before.st_mode,before.st_size) == tuple(e[k] for k in ("dev","inode","uid","mode","size"))
                and type(before.st_nlink) is int and before.st_nlink == 1,"cleanup")
        fd = os.open(p,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
        primary = None
        try: require(os.fstat(fd) == before and p.lstat() == before,"cleanup")
        except Exception as error: primary = error; raise
        finally:
            try: os.close(fd)
            except Exception:
                if primary is None: raise Reject("cleanup") from None
        links[e["path"]] = dict(dev=e["dev"],inode=e["inode"],nlink=1)
    repeated = inventory(root,sorted(p.name for p in root.iterdir()),end,entry_cap=128,strict=True)
    require(repeated == items,"cleanup")
    for path,link in links.items():
        checkpoint(end); final = (root/path).lstat()
        require((final.st_dev,final.st_ino,final.st_nlink) == (link["dev"],link["inode"],1),"cleanup")
    return dict(entries=items,links=links)


def guardian_compiler_transition(before, after, root, uid):
    require(type(before) is dict and type(after) is dict and set(before) == set(after) == {"entries","links"},"cleanup")
    # Reuse only the strict pure structural validator; no generic publication adoption.
    def validate(snapshot):
        entries = guardian_fixture_slot_transition(snapshot["entries"],snapshot["entries"],{},root,uid)
        require(len(entries) <= 128 and len({e["path"] for e in entries}) == len(entries)
                and all(len(e["path"].encode("utf-8")) <= 1024 for e in entries),"cleanup")
        regulars = {e["path"]:e for e in entries if e["type"] == "regular"}
        require(type(snapshot["links"]) is dict and set(snapshot["links"]) == set(regulars),"cleanup")
        for p,e in regulars.items():
            link = snapshot["links"][p]
            require(type(link) is dict and set(link) == {"dev","inode","nlink"}
                    and all(type(v) is int for v in link.values()) and link == dict(dev=e["dev"],inode=e["inode"],nlink=1)
                    and e["size"] <= 33554432,"cleanup")
        require(sum(e["size"] for e in regulars.values()) <= 134217728,"overflow")
        return {e["path"]:e for e in entries}
    old,new = validate(before),validate(after)
    require("bin/guardian" not in old and all(new.get(p) == e for p,e in old.items())
            and {"tmp","module-cache","bin"} <= set(old)
            and not any(p.startswith(("tmp/","module-cache/")) for p in old),"cleanup")
    added = set(new)-set(old)
    require("bin/guardian" in added,"cleanup")
    pins = {a["path"]:a for e in new.values() for a in e["ancestors"]}
    for e in new.values():
        if e["type"] == "directory":
            absolute = str(root/e["path"])
            fact = dict(path=absolute,**{k:e[k] for k in ("dev","inode","uid","mode")})
            require(absolute not in pins or pins[absolute] == fact,"cleanup"); pins[absolute] = fact
    identities = set()
    for p in added:
        e = new[p]; key = e["dev"],e["inode"]
        require(key not in identities and not any(key == (o["dev"],o["inode"]) for o in old.values()),"cleanup"); identities.add(key)
        require(p == "bin/guardian" or p.startswith(("tmp/","module-cache/")),"unplanned-publication")
        require(all(pins.get(a["path"]) == a for a in e["ancestors"]),"cleanup")
        permissions = (0o700,) if e["type"] == "directory" or p == "bin/guardian" else (0o600,)
        require(e["mode"] in tuple((stat.S_IFDIR if e["type"] == "directory" else stat.S_IFREG)|permission for permission in permissions),"cleanup")
    require(new["bin/guardian"]["type"] == "regular" and new["bin/guardian"]["size"] > 0,"cleanup")
    return after


def guardian_current_symbols(value):
    namespaces = dict(fdType={"socket","pipe","vnode"},family={"inet"},type={"stream"},protocol={"tcp"},kind={"tcp"},state={"listen","established"},vflag={"ipv4"})
    require(type(value) is dict and set(value) == set(namespaces),"identity")
    for namespace,keys in namespaces.items():
        fields = value[namespace]
        require(type(fields) is dict and set(fields) == keys and all(type(n) is int and 0 <= n < 1<<32 for n in fields.values())
                and len(set(fields.values())) == len(fields),"identity")
    flag = value["vflag"]["ipv4"]; require(flag > 0 and flag & (flag-1) == 0,"identity")
    return (json.dumps(value,sort_keys=True,separators=(",",":"))+"\n").encode()


def guardian_publication_manifest(raw, ctx, cases, generation, fixture_hash, context_hash, root, epoch_config=False):
    require(type(raw) is bytes and 0 < len(raw) <= 65536 and raw.endswith(b"\n"),"profile")
    def pairs(items):
        obj = {}
        for k,v in items: require(k not in obj,"profile"); obj[k] = v
        return obj
    try: obj = json.loads(raw,object_pairs_hook=pairs)
    except (ValueError,UnicodeError,RecursionError): raise Reject("profile") from None
    require(type(epoch_config) is bool and type(obj) is dict and set(obj) == {"schema","kind","root","caseToken","generation","index","fixtureSha256","contextSha256","templates","probes"} | ({"tool","toolCloses","currentSymbols"} if epoch_config else set())
            and raw == (json.dumps(obj,sort_keys=True,separators=(",",":"),ensure_ascii=True)+"\n").encode("ascii")
            and type(obj["schema"]) is int and obj["schema"] == (2 if epoch_config else 1) and obj["kind"] == ("guardian-publication-v2" if epoch_config else "guardian-publication-v1")
            and obj["root"] == str(root) and obj["caseToken"] == ctx["caseToken"]
            and type(obj["generation"]) is int and obj["generation"] == generation
            and type(obj["index"]) is int and obj["index"] == ctx["caseIndex"]
            and obj["fixtureSha256"] == fixture_hash and obj["contextSha256"] == context_hash,"profile")
    templates = obj["templates"]
    require(type(templates) is dict and set(templates) == {"engineConfig","guardian","host","echo","engine","helper"},"profile")
    for name,text in templates.items():
        require(type(text) is str and text.isascii() and "\0" not in text and 0 < len(text.encode()) <= (32768 if name == "engineConfig" else 8192),"profile")
    probes = [dict(index=i,name=c["name"]) for i,c in enumerate(cases) if not c["engine"]]
    require(len(probes) == 52 and type(obj["probes"]) is list and obj["probes"] == probes
            and all(type(p) is dict and set(p) == {"index","name"} and type(p["index"]) is int for p in obj["probes"]),"profile")
    if epoch_config:
        sandbox_tool_metadata(obj["tool"]); guardian_current_symbols(obj["currentSymbols"])
        require(type(obj["toolCloses"]) is list and 0 < len(obj["toolCloses"]) <= 64,"cleanup")
        for close in obj["toolCloses"]:
            require(type(close) is dict and set(close) == {"fd","rc","errno"} and all(type(n) is int for n in close.values())
                    and close["fd"] >= 0 and close["rc"] == close["errno"] == 0,"cleanup")
        require(len({c["fd"] for c in obj["toolCloses"]}) == len(obj["toolCloses"]),"cleanup")
    return obj


class GuardianPublicationIO:
    clock = staticmethod(time.monotonic); getuid = staticmethod(os.getuid)
    open = staticmethod(os.open); close = staticmethod(os.close); stat = staticmethod(os.stat); fstat = staticmethod(os.fstat)
    read = staticmethod(os.read); write = staticmethod(os.write); fsync = staticmethod(os.fsync); unlink = staticmethod(os.unlink)
    fchmod = staticmethod(os.fchmod)
    snapshot = staticmethod(guardian_publication_snapshot)
    def check(self,end): require(self.clock() < end,"timeout")
    def identity(self,info,uid,kind="regular"):
        values = {k:getattr(info,"st_"+a) for k,a in (("dev","dev"),("inode","ino"),("uid","uid"),("mode","mode"),("size","size"),("nlink","nlink"))}
        require(all(type(v) is int and 0 <= v < 1<<64 for v in values.values()) and values["inode"] > 0
                and values["uid"] == uid and values["mode"] == (stat.S_IFDIR|0o700 if kind == "directory" else stat.S_IFREG|0o600)
                and (values["nlink"] > 0 if kind == "directory" else values["nlink"] == 1 and values["size"] <= 32768),"cleanup")
        return values
    def publish(self,root,plan,end,epoch_config=False):
        require(type(epoch_config) is bool and type(plan) is dict and len(plan) == (56 if epoch_config else 57)
                and (not epoch_config or "config/engine.json" not in plan),"profile")
        uid = self.getuid(); owned = {}; created = {}; events = []; errors = []; primary = None
        def close(fd):
            owned.pop(fd)
            try: require(self.close(fd) is None,"cleanup"); events.append(dict(op="close",fd=fd,rc=0))
            except Exception as error: events.append(dict(op="close",fd=fd,rc=-1)); errors.append(type(error).__name__[:64])
        baseline = self.snapshot(root,end)
        pins = {a["path"]:a for e in baseline["entries"] for a in e["ancestors"]}
        def check_ancestors():
            for path,pin in pins.items():
                self.check(end); st = self.stat(path,follow_symlinks=False)
                require(all(getattr(st,"st_"+{"inode":"ino"}.get(k,k)) == pin[k] for k in ("dev","inode","uid","mode")),"cleanup")
        try:
            for path,raw in plan.items():
                self.check(end); require(type(raw) is bytes and 0 < len(raw) <= (32768 if path == "config/engine.json" else 8192),"profile")
                require(path == "config/engine.json" or path.startswith("profiles/") and Path(path).name == path[len("profiles/"):],"profile")
                check_ancestors()
                parent = root/Path(path).parent
                pin = next(e for e in baseline["entries"] if e["path"] == str(Path(path).parent))
                pfd = self.open(parent,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW); owned[pfd] = str(parent)
                observed = self.identity(self.fstat(pfd),uid,"directory")
                require(all(observed[k] == pin[k] for k in ("dev","inode","uid","mode"))
                        and self.identity(self.stat(parent,follow_symlinks=False),uid,"directory") == observed,"cleanup")
                name = Path(path).name
                fd = self.open(name,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600,dir_fd=pfd); owned[fd] = path
                created[path] = None
                identity = self.identity(self.fstat(fd),uid); require(identity["size"] == 0,"cleanup")
                created[path] = identity; events.append(dict(op="acquire",path=path,fd=fd))
                offset = 0
                while offset < len(raw):
                    self.check(end); n = self.write(fd,raw[offset:]); require(type(n) is int and 0 < n <= len(raw)-offset,"cleanup"); offset += n
                self.check(end); require(self.fsync(fd) is None,"cleanup")
                final = self.identity(self.fstat(fd),uid)
                require(all(final[k] == identity[k] for k in ("dev","inode","uid","mode","nlink")) and final["size"] == len(raw),"cleanup")
                created[path] = final; close(fd); require(not errors,"cleanup")
                fd = self.open(name,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK,dir_fd=pfd); owned[fd] = path
                require(self.identity(self.fstat(fd),uid) == final,"cleanup")
                data = bytearray()
                while True:
                    self.check(end); chunk = self.read(fd,min(4096,len(raw)+1-len(data)))
                    require(type(chunk) is bytes and len(data)+len(chunk) <= len(raw),"cleanup")
                    if not chunk: break
                    data.extend(chunk)
                require(bytes(data) == raw and self.identity(self.fstat(fd),uid) == final
                        and self.identity(self.stat(name,dir_fd=pfd,follow_symlinks=False),uid) == final,"cleanup")
                close(fd); close(pfd); require(not errors,"cleanup")
            after = self.snapshot(root,end)
            expected = []
            for path,raw in plan.items():
                e = next(e for e in after["entries"] if e["path"] == path)
                require(all(e[k] == created[path][k] for k in ("dev","inode","uid","mode","size")) and e["sha256"] == digest(raw),"cleanup")
                expected.append({k:e[k] for k in ("path","type","size","sha256","uid","mode","ancestors")})
            guardian_inventory_transition(baseline["entries"],after["entries"],expected)
        except Exception as error: primary = getattr(error,"code","cleanup")
        finally:
            for fd in list(owned): close(fd)
        if primary is not None or errors:
            for path,pin in reversed(list(created.items())):
                try:
                    self.check(end); check_ancestors(); require(pin is not None,"cleanup"); p = root/path
                    info = self.identity(self.stat(p,follow_symlinks=False),uid)
                    require(all(info[k] == pin[k] for k in ("dev","inode","uid","mode","nlink")),"cleanup")
                    require(self.unlink(p) is None,"cleanup"); events.append(dict(op="rollback",path=path))
                except Exception as error: errors.append(type(error).__name__[:64])
            failure = Reject(primary or "cleanup"); failure.publication_evidence = dict(primary=primary,cleanup=errors[:128],events=events,runtimeEligible=False); raise failure
        return dict(manifest=digest(json.dumps(after,sort_keys=True,separators=(",",":")).encode()),events=events,runtimeEligible=False),after


class GuardianPublicationController:
    def __init__(self,root,env,sources,identity,package_end,io=None,platform=None):
        self.root,self.env,self.package_end = Path(root),dict(env),package_end
        self.io = GuardianPublicationIO() if io is None else io
        require(type(self.io) is GuardianPublicationIO and self.root.is_absolute() and str(self.root) == str(root)
                and re.fullmatch(r"easynet-qb-guardian-[0-9a-f]{32}",self.root.name) and self.root.parent == Path("/private/tmp"),"cleanup")
        require(type(sources) is dict and set(sources) == {"Lifecycle.swift","Guardian.swift","GuardianTests.swift"}
                and all(type(v) is str and re.fullmatch(r"[0-9a-f]{64}",v) for v in sources.values())
                and type(identity) is dict and set(identity) == {"path","hash_path","version","sha256","size"}
                and identity["path"] == str(SWIFT) and type(identity["hash_path"]) is str
                and Path(identity["hash_path"]).is_absolute() and Path(identity["hash_path"]).is_relative_to(DEV)
                and type(identity["sha256"]) is str and re.fullmatch(r"[0-9a-f]{64}",identity["sha256"])
                and type(identity["size"]) is int and 0 < identity["size"] <= 512*1024*1024
                and type(identity["version"]) is str and 0 < len(identity["version"].encode()) <= 2048,"identity")
        expected = dict(HOME=str(self.root/"work"),TMPDIR=str(self.root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV),SDKROOT=str(SDK))
        require(self.env == expected,"identity")
        self.sources = dict(sources); self.identity = json.loads(json.dumps(identity))
        require(type(package_end) in (int,float) and math.isfinite(package_end) and self.io.clock() < package_end,"timeout")
        self.frozen_digest = digest(json.dumps([sources,identity,self.env,str(self.root)],sort_keys=True,separators=(",",":")).encode())
        self._package_end = package_end
        self.hook = None; self.state = "NEW"; self.before = None; self.compiler_manifest = None; self.published = None; self.template_inputs = None; self.binary_identity = None
        self.compiler_resources = []; self._compiler_hook = None; self._compiler_manifest_bytes = None; self._handed_off = False
        self.platform = None if platform is None else json.dumps(platform,sort_keys=True,separators=(",",":"))
        self._tool_first = None; self._tool_current = None; self._tool_manifest = None; self._tool_hook = None
        self._symbol_first = self._symbol_current = self._first_observation = self._current_observation = None
        self._published_profile_pins = None
    def _hook(self,phase,argv,env,end,budget):
        require(self.package_end == self._package_end and type(end) in (int,float) and math.isfinite(end) and self.io.clock() < end <= min(self.package_end,self.io.clock()+budget),"timeout")
        self.hook = GuardianPublicationHook(self,phase,argv,env,end); return self.hook
    def compile(self,records,cancel,end):
        require(self.state == "NEW","unplanned-publication"); self.state = "COMPILING"
        try:
            self.before = self.io.snapshot(self.root,end-4)
            guardian_compiler_transition_preflight(self.before,self.root,self.io.getuid())
            require(self.frozen_digest == digest(json.dumps([self.sources,self.identity,self.env,str(self.root)],sort_keys=True,separators=(",",":")).encode()),"identity")
            source_entries = {e["path"]:e for e in self.before["entries"]}
            require(all(source_entries.get("src/"+name,{}).get("sha256") == value for name,value in self.sources.items()),"identity")
            argv = [str(SWIFT),"-parse-as-library","-emit-executable","-swift-version","6","-Onone","-target","arm64-apple-macosx15.0","-sdk",str(SDK),"-module-cache-path",str(self.root/"module-cache"),"-module-name","EasyNetGuardianLab","-framework","Foundation","-framework","Security"]
            argv += [str(self.root/"src"/name) for name in ("Lifecycle.swift","Guardian.swift","GuardianTests.swift")]+["-o",str(self.root/"bin/guardian")]
            hook = self._hook("compiler",argv,self.env,end,120)
            capture(argv,self.root,self.env,self.package_end,120,records,cancel,hook,publication_end=end)
            hook.consume("compiler")
            output = self.root/"bin/guardian"; before = self.io.stat(output,follow_symlinks=False)
            require(stat.S_ISREG(before.st_mode) and before.st_uid == self.io.getuid() and before.st_nlink == 1
                    and stat.S_IMODE(before.st_mode) in (0o600,0o700),"cleanup")
            if stat.S_IMODE(before.st_mode) == 0o600:
                fd = self.io.open(output,os.O_RDONLY|os.O_NOFOLLOW)
                require(type(fd) is int and fd >= 0,"cleanup")
                primary = None; close_result = None; stage = "fstat-before"
                try:
                    require(self.io.fstat(fd) == before,"cleanup"); self.io.check(end)
                    stage = "fchmod"; require(self.io.fchmod(fd,0o700) is None,"cleanup")
                    stage = "fstat-after"; after = self.io.fstat(fd)
                    stage = "post-identity"
                    require((after.st_dev,after.st_ino,after.st_uid,after.st_size,after.st_nlink) == (before.st_dev,before.st_ino,before.st_uid,before.st_size,before.st_nlink)
                            and after.st_mode == stat.S_IFREG|0o700 and self.io.stat(output,follow_symlinks=False) == after,"cleanup")
                except Exception as error: primary = error
                finally:
                    # Invalidate the acquired descriptor before its sole close attempt.
                    acquired,fd = fd,None
                    try:
                        result = self.io.close(acquired)
                        close_result = dict(fd=acquired,rc=0 if result is None else -1,errno=0,ordinaryError=False)
                    except Exception as error:
                        number = getattr(error,"errno",None)
                        close_result = dict(fd=acquired,rc=-1,errno=number if type(number) is int else None,ordinaryError=True)
                    self.compiler_resources.append(close_result)
                if primary is not None or close_result["rc"] != 0:
                    failure = Reject(getattr(primary,"code","cleanup"))
                    failure.compiler_resource_evidence = dict(primary=None if primary is None else dict(
                        code=getattr(primary,"code","cleanup"),exception=type(primary).__name__[:64],stage=stage,
                        errno=getattr(primary,"errno",None) if type(getattr(primary,"errno",None)) is int else None),closes=list(self.compiler_resources),runtimeEligible=False)
                    raise failure from None
            self.compiler_manifest = guardian_compiler_transition(self.before,self.io.snapshot(self.root,end),self.root,self.io.getuid())
            self.binary_identity = json.dumps(next(e for e in self.compiler_manifest["entries"] if e["path"] == "bin/guardian"),sort_keys=True,separators=(",",":"))
            self._compiler_hook = hook
            self._compiler_manifest_bytes = json.dumps(self.compiler_manifest,sort_keys=True,separators=(",",":"))
            self.state = "COMPILED"; return self.compiler_manifest
        except Exception: self.state = "BLOCKED"; raise
    def compiler_inventories(self):
        hook = self._compiler_hook
        require(self.state == "COMPILED" and not self._handed_off and type(hook) is GuardianPublicationHook
                and hook is self.hook and hook.controller is self and hook.phase == "compiler"
                and hook.wait_receipt is hook._actual_wait and type(hook.wait_receipt) is PublicationWaitReceipt
                and hook.wait_receipt.proc is hook.proc and hook.wait_receipt.status == hook.proc.returncode == 0
                and hook.fd_closed_proved and not hook._published
                and hook._record_bytes == guardian_publication_record_bytes(hook._record)
                and self._compiler_manifest_bytes == json.dumps(self.compiler_manifest,sort_keys=True,separators=(",",":")),"reap_unproved")
        strict = json.loads(self._compiler_manifest_bytes)["entries"]
        legacy = [{k:e[k] for k in (("path","inode","type","size","sha256") if e["type"] == "regular" else ("path","inode","type"))} for e in strict]
        self._handed_off = True; return strict,legacy
    def render_and_publish(self,writer,ctx,index,generation,end,records,cancel):
        require(type(writer) is GuardianFixtureWriter and writer.root == self.root and writer.state == "ACTIVE_UNEXPOSED"
                and writer.active is not None and writer.published and writer.active["ctx"] == ctx,"cleanup")
        fixture_slot = next(s for s in writer.active["slots"] if s["path"] == "config/fixture.json")
        context_slot = next(s for s in writer.active["slots"] if s["path"] == "config/case.json")
        fixture = json.loads(bytes.fromhex(fixture_slot["bytes"]))
        binary = next((e for e in writer.baseline if e["path"] == "bin/guardian"),None)
        require(self.binary_identity is not None and json.dumps(binary,sort_keys=True,separators=(",",":")) == self.binary_identity,"identity")
        writer._check_inventory()
        relevant = (str(self.root),fixture["socks_port"],fixture["echo_port"],digest(self.binary_identity.encode()))
        cached = self.state == "PUBLISHED"
        if cached:
            require(relevant == self.template_inputs,"profile")
            if not writer.epoch_config: return self.published
        require(self.state in ("COMPILED","PUBLISHED"),"cleanup"); self.state = "RENDERING"
        try:
            self._publication_cases = writer.cases
            destinations = guardian_publication_paths(writer.cases,writer.epoch_config)
            current = self.io.snapshot(self.root,end-4)
            require(cached or not set(destinations) & {e["path"] for e in current["entries"]},"profile")
            env = dict(self.env); env.pop("SDKROOT")
            argv = [str(self.root/"bin/guardian"),"--prepare",str(self.root),ctx["caseToken"],str(generation),str(index),str(end)]
            render_end = min(end,self.io.clock()+14)
            argv[-1] = str(render_end)
            hook = self._hook("renderer",argv,env,render_end,14)
            lease = writer.begin_publication_read(self,hook)
            capture(argv,self.root,env,self.package_end,14,records,cancel,hook,publication_end=render_end)
            stdout,stderr = hook.consume("renderer"); require(not stderr,"profile")
            manifest = guardian_publication_manifest(stdout,ctx,writer.cases,generation,fixture_slot["sha256"],context_slot["sha256"],self.root,writer.epoch_config)
            writer.finish_publication_read(self,hook,lease)
            if writer.epoch_config:
                tool_bytes = json.dumps(manifest["tool"],sort_keys=True,separators=(",",":")).encode()
                require(self._tool_first is None or tool_bytes == self._tool_first,"identity")
                symbol_bytes = guardian_current_symbols(manifest["currentSymbols"])
                require(self._symbol_first is None or symbol_bytes == self._symbol_first,"identity")
                observation = (stdout,digest(stdout),hook,hook.wait_receipt,ctx,index,generation,fixture_slot["sha256"],context_slot["sha256"],binary)
                if self._tool_first is None:
                    self._tool_first = tool_bytes; self._symbol_first = symbol_bytes; self._first_observation = observation
                self._symbol_current = symbol_bytes; self._current_observation = observation
                self._tool_current = tool_bytes; self._tool_manifest = stdout; self._tool_hook = hook
                self._tool_receipt = hook.wait_receipt; self._tool_record = hook._record_bytes
                self.admit_tool(manifest["tool"])
            plan = {path:manifest["templates"][key].encode("ascii") for path,key in destinations.items()}
            if cached:
                pinned = {e["path"]:e for e in current["entries"]}
                require(all(pinned[p]["size"] == len(raw) and pinned[p]["sha256"] == digest(raw) for p,raw in plan.items()),"profile")
            else:
                self.published,after = self.io.publish(self.root,plan,end,epoch_config=writer.epoch_config)
                additions = [e for e in after["entries"] if e["path"] in plan]
                writer.baseline += json.loads(json.dumps(additions)); writer.current += json.loads(json.dumps(additions))
                writer.pins.update({a["path"]:a for e in additions for a in e["ancestors"]})
            if writer.epoch_config:
                profile_pins = {e["path"]:e for e in writer.baseline if e["path"].startswith("profiles/")}
                encoded_pins = json.dumps(profile_pins,sort_keys=True,separators=(",",":"))
                require(self._published_profile_pins is None or self._published_profile_pins == encoded_pins,"profile")
                self._published_profile_pins = encoded_pins
            if writer.epoch_config: writer.install_engine_config(manifest["templates"]["engineConfig"].encode("ascii"),self,hook)
            self.template_inputs = relevant; self.state = "PUBLISHED"
            writer._enable_pooled_receipt(self, hook)
            return self.published
        except Exception:
            self.state = "BLOCKED"; writer.state = "BLOCKED"; raise
    def effect_authority(self,case):
        self.admit_tool(json.loads(self._tool_current))
        ctx = self._current_observation[4]; index = ctx["caseIndex"]
        require(case == self._publication_cases[index] and self.state == "PUBLISHED" and self._published_profile_pins is not None,"profile")
        manifest = json.loads(self._tool_manifest); pins = json.loads(self._published_profile_pins)
        paths = guardian_publication_paths(self._publication_cases,True); root = str(self.root)
        roles = ["guardian","host-shim"] if index in (34,35) else ["guardian","host-shim","echo"] if case["action"] == "cancel-before" else ["guardian","host-shim","engine","echo"] if case["engine"] else ["helper"]
        result = {}; named = [root+"/config/case.json",root+"/config/fixture.json"]
        for role in roles:
            path = "profiles/probe-"+case["name"]+".sb" if role == "helper" else "profiles/"+{"guardian":"guardian","host-shim":"host","engine":"engine","echo":"echo"}[role]+".sb"
            template = paths[path]; raw = manifest["templates"][template].encode("ascii"); pin = pins[path]
            require(pin["sha256"] == digest(raw) and pin["size"] == len(raw),"profile")
            guardian = role == "guardian" or role == "helper" and index in (18,19,20,61)
            engine = role == "engine"; helper = role == "helper" and not guardian
            reads = [root+("/bin/sing-box" if engine else "/bin/guardian"),root+"/config/engine.json","/dev/null","/usr/lib","/System/Library/Frameworks"]
            if guardian: reads += ["/usr/bin/sandbox-exec",root+"/bin/sing-box",root+"/profiles/engine.sb"]
            if not engine: reads += named
            writes = [root+("/work/guardian/engine" if engine or helper else "/work/guardian")] if engine or helper or guardian else []
            execs = ["/usr/bin/sandbox-exec",root+"/bin/sing-box"] if guardian else [root+"/bin/sing-box"] if engine else []
            result[role] = dict(hash=pin["sha256"],reads=reads,writes=writes,execs=execs)
        require(type(self.template_inputs) is tuple and self.template_inputs[0] == root,"identity")
        socks,echo = self.template_inputs[1:3]
        config = json.loads(manifest["templates"]["engineConfig"])
        require(config["inbounds"][0]["listen"] == "127.0.0.1" and config["inbounds"][0]["listen_port"] == socks,"identity")
        return dict(profiles=result,endpoints=("7f000001"+socks.to_bytes(2,"big").hex(),"7f000001"+echo.to_bytes(2,"big").hex()))
    def admit_platform(self,candidate):
        require(self.platform is not None and type(candidate) is dict and all(candidate.get(k) == v for k,v in BASE.items())
                and json.dumps(candidate,sort_keys=True,separators=(",",":")) == self.platform,"identity")
        return candidate
    def admit_tool(self, candidate):
        hook = self._tool_hook
        require(type(hook) is GuardianPublicationHook and hook is self.hook and hook.controller is self
                and hook.phase == "renderer" and type(self._tool_receipt) is PublicationWaitReceipt
                and self._tool_receipt is hook.wait_receipt is hook._actual_wait
                and self._tool_receipt.proc is hook.proc and self._tool_receipt.status == hook.proc.returncode == 0
                and hook.fd_closed_proved and len(hook._eof) == 2 and hook._consumed and not hook._published
                and self._tool_record == hook._record_bytes == guardian_publication_record_bytes(hook._record)
                and hook._output[0] is self._tool_manifest,"reap_unproved")
        require(self.frozen_digest == digest(json.dumps([self.sources,self.identity,self.env,str(self.root)],sort_keys=True,separators=(",",":")).encode()),"identity")
        for observation in (self._first_observation,self._current_observation):
            require(type(observation) is tuple and len(observation) == 10,"reap_unproved")
            raw,raw_hash,held,receipt,ctx,index,generation,fixture_hash,context_hash,binary = observation
            require(type(raw) is bytes and raw is held._output[0] and digest(raw) == raw_hash
                    and type(held) is GuardianPublicationHook and held.controller is self and held.phase == "renderer"
                    and type(receipt) is PublicationWaitReceipt and receipt is held.wait_receipt is held._actual_wait
                    and receipt.proc is held.proc and receipt.status == held.proc.returncode == 0 and held.fd_closed_proved
                    and len(held._eof) == 2 and held._consumed and not held._published
                    and held._record_bytes == guardian_publication_record_bytes(held._record)
                    and json.dumps(binary,sort_keys=True,separators=(",",":")) == self.binary_identity,"reap_unproved")
            observed = guardian_publication_manifest(raw,ctx,self._publication_cases,generation,fixture_hash,context_hash,self.root,True)
            require(self._tool_first == json.dumps(observed["tool"],sort_keys=True,separators=(",",":")).encode()
                    and self._symbol_first == guardian_current_symbols(observed["currentSymbols"]),"identity")
        observed = json.loads(self._tool_manifest)
        require(self._current_observation[0] is self._tool_manifest and self._tool_first == self._tool_current
                and self._symbol_first == self._symbol_current and type(candidate) is dict,"identity")
        sandbox_tool_metadata(candidate)
        require(json.dumps(candidate,sort_keys=True,separators=(",",":")).encode() == self._tool_current,"identity")
        return observed["tool"]



def guardian_compiler_transition_preflight(snapshot,root,uid):
    entries = guardian_fixture_slot_transition(snapshot["entries"],snapshot["entries"],{},root,uid)
    paths = {e["path"]:e for e in entries}
    require({"bin","tmp","module-cache"} <= set(paths) and "bin/guardian" not in paths
            and all(paths[p]["type"] == "directory" and paths[p]["mode"] == stat.S_IFDIR|0o700 for p in ("bin","tmp","module-cache"))
            and not any(p.startswith(("tmp/","module-cache/")) for p in paths),"unplanned-publication")
    require(set(snapshot["links"]) == {e["path"] for e in entries if e["type"] == "regular"},"cleanup")
    for e in entries:
        if e["type"] == "regular":
            link = snapshot["links"][e["path"]]
            require(type(link) is dict and set(link) == {"dev","inode","nlink"} and all(type(v) is int for v in link.values())
                    and link == dict(dev=e["dev"],inode=e["inode"],nlink=1),"cleanup")


def guardian_publication_paths(cases, epoch_config=False):
    require(type(epoch_config) is bool,"profile")
    result = {"config/engine.json":"engineConfig","profiles/guardian.sb":"guardian","profiles/host.sb":"host","profiles/echo.sb":"echo","profiles/engine.sb":"engine"}
    result.update({"profiles/probe-"+c["name"]+".sb":"helper" for c in cases if not c["engine"]})
    if epoch_config:
        result.pop("config/engine.json")
        for i,c in enumerate(cases):
            if c["action"].startswith("inherited-") or c["action"] == "early-engine": result["profiles/probe-"+c["name"]+".sb"] = "guardian"
    require(len(result) == (56 if epoch_config else 57),"profile"); return result

def guardian_publication_record_bytes(record):
    return json.dumps({k:v for k,v in record.items() if k != "publication"},sort_keys=True,separators=(",",":")).encode()


class NormalOwnerWaitReceipt:
    def __init__(self, hook, proc, status, authority):
        require(type(hook) is GuardianNormalOwnerHook and authority is hook._authority and proc is hook.proc
                and type(status) is int and status == proc.returncode == 0,"reap_unproved")
        self.hook, self.proc, self.status, self._authority = hook,proc,status,authority

class NormalRestoreBarrier:
    def __init__(self, hook, receipt, raw, authority):
        require(type(hook) is GuardianNormalOwnerHook and authority is hook._authority
                and receipt is hook.wait_receipt and type(receipt) is NormalOwnerWaitReceipt
                and raw is hook._raw and hook.fd_closed_proved,"reap_unproved")
        self.hook, self.receipt, self.raw, self._authority = hook,receipt,raw,authority

class GuardianNormalOwnerHook:
    def __init__(self, ctx, cases, generation, fixture_hash, deadline, publication_controller=None, engine_config_hash=None):
        self.publication_controller,self.engine_config_hash = publication_controller,engine_config_hash
        guardian_case_contexts(cases,ctx["packageToken"],ctx["consumedNonces"],ctx,ctx.get("schedule"))
        require(type(generation) is int and 1 <= generation <= 3 and type(deadline) in (int,float)
                and math.isfinite(deadline) and deadline > time.monotonic(),"cleanup")
        self.ctx = json.loads(json.dumps(ctx)); self.cases = json.loads(json.dumps(cases)); self.generation = generation
        self.token,self.fixture_hash,self.deadline = ctx["caseToken"],fixture_hash,deadline
        self.proc = None; self.pass_fds = (); self.wait_receipt = None; self._authority = object()
        self._streams = (); self._selector = None; self._eof = set(); self._closed = {}; self._raw = None
        self._record = None; self._record_bytes = None; self._stdout = None; self._barrier = None; self.close_errors = []
        self.fd_closed_proved = False; self.b_pid = self.uid = None
    def environment(self, env):
        root = "/private/tmp/easynet-qb-guardian-"+self.ctx["packageToken"]
        expected = dict(HOME=root+"/work",TMPDIR=root+"/tmp",PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
        require(env == expected and not any(k.startswith("EASYNET_C26_") for k in env),"reap_unproved"); return dict(env)
    def bind(self, proc):
        require(self.proc is None,"reap_unproved"); self.proc = proc
        self.b_pid,self.uid = os.getpid(),os.getuid()
        require(type(proc.pid) is int and proc.pid > 1 and type(self.b_pid) is int and self.b_pid > 1
                and type(self.uid) is int and 0 <= self.uid < 1<<32 and signal.getsignal(signal.SIGCHLD) == signal.SIG_DFL
                and os.getpgid(proc.pid) == os.getsid(proc.pid) == proc.pid,"reap_unproved")
    def bind_selector(self, selector):
        require(self._selector is None,"reap_unproved"); self._selector = selector
    def bind_outputs(self, streams, selector):
        require(self.proc is not None and not self._streams and tuple(streams) == (self.proc.stdout,self.proc.stderr)
                and selector is self._selector and all(s is not None for s in streams) and streams[0] is not streams[1],"reap_unproved")
        self._streams = tuple(streams); self._selector = selector
    def tick(self): require(time.monotonic() < self.deadline,"timeout")
    def observed_eof(self, stream):
        require(stream in self._streams and stream not in self._eof,"reap_unproved"); self._eof.add(stream)
    def before_reap(self): require(len(self._eof) == 2,"reap_unproved")
    def record_wait(self, proc, status):
        require(self.wait_receipt is None,"reap_unproved"); self.before_reap()
        self.wait_receipt = NormalOwnerWaitReceipt(self,proc,status,self._authority)
    def close_object(self, obj):
        require(obj in self._streams or obj is self._selector,"reap_unproved")
        require(id(obj) not in self._closed,"reap_unproved"); self._closed[id(obj)] = None
        try:
            result = obj.close(); require(result is None and (obj.get_map() is None if obj is self._selector else obj.closed is True),"cleanup")
            self._closed[id(obj)] = 0
        except Exception as error:
            self._closed[id(obj)] = -1; self.close_errors.append(dict(kind="selector" if obj is self._selector else "stream",exception=type(error).__name__,errno=getattr(error,"errno",None)))
    def close(self):
        self.fd_closed_proved = len(self._streams) == 2 and self._selector is not None and len(self._closed) == 3 and all(v == 0 for v in self._closed.values()) and not self.close_errors
    def publish(self, record, stdout=None):
        require(type(self.wait_receipt) is NormalOwnerWaitReceipt and self.wait_receipt.proc is self.proc
                and self.wait_receipt.hook is self and self.fd_closed_proved and len(self._eof) == 2
                and all(record.get(k) is True for k in ("reaped","drained","fd_closed")) and record.get("exit") == 0
                and record.get("primary_error") == "none", "reap_unproved")
        if self._raw is not None:
            require(record is self._record and (stdout is None or stdout == self._stdout)
                    and self._record_bytes == guardian_normal_record_bytes(record),"reap_unproved")
            return guardian_normal_json(self._raw,16384)
        require(type(stdout) is bytes and 0 < len(stdout) <= 65536,"reap_unproved")
        # PackageRecord may retain its historical escaped path encoding. Reject duplicate keys/extra stdout before selecting the normal field.
        def pairs(items):
            obj = {}
            for k,v in items: require(k not in obj,"reap_unproved"); obj[k] = v
            return obj
        try: package = json.loads(stdout,object_pairs_hook=pairs)
        except (ValueError,TypeError,UnicodeError,RecursionError): raise Reject("reap_unproved") from None
        require(type(package) is dict and set(package) == {"schema","result","tool","cases","expandedCases","error","gaps","externalEffects","normal_owner"} | ({"qualificationGaps"} if self.ctx.get("schedule") == GUARDIAN_SCHEDULE else set())
                and type(package["schema"]) is int and package["schema"] == (2 if self.ctx.get("schedule") == GUARDIAN_SCHEDULE else 1) and package["result"] == "passed"
                and package["error"] == "none" and type(package["cases"]) is list and len(package["cases"]) == 1
                and package["expandedCases"] == [c["name"] for c in self.cases],"reap_unproved")
        case = package["cases"][0]; expected = self.cases[self.ctx["caseIndex"]]
        require(type(case) is dict and all(case.get(k) == v for k,v in dict(row=expected["row"],name=expected["name"],run=self.token,generation=self.generation,result="passed",error="none").items())
                and type(case.get("generation")) is int,"reap_unproved")
        raw = guardian_normal_encode(package["normal_owner"])
        value = guardian_normal_envelope(raw,self.ctx,self.cases,self.generation,self.fixture_hash,self.proc.pid,self.b_pid,self.uid)
        if self.ctx.get("schedule") == GUARDIAN_SCHEDULE:
            require(value["engineConfigHash"] == self.engine_config_hash,"invalid_fixture")
            guardian_record(stdout.decode(),expected,self.token,record,[c["name"] for c in self.cases],self.publication_controller,self.deadline)
        self._raw,self._stdout,self._record = raw,bytes(stdout),record
        self._record_bytes = guardian_normal_record_bytes(record)
        self._barrier = NormalRestoreBarrier(self,self.wait_receipt,self._raw,self._authority)
        return value

def guardian_normal_record_bytes(record):
    return json.dumps({k:v for k,v in record.items() if k not in ("normal_owner","fixture_writer")},sort_keys=True,separators=(",",":")).encode()

class GuardianFixtureEpochRunner:
    def __init__(self, writer, package_end):
        require(type(writer) is GuardianFixtureWriter and writer.state == "UNEXPOSED" and writer.active is None
                and not writer.owned and not writer.ledger and writer.publication is None and type(package_end) in (int,float)
                and math.isfinite(package_end) and package_end > time.monotonic(),"cleanup")
        self.writer,self.package_end,self._writer = writer,package_end,writer
        self._package_end = package_end
        self._plan = guardian_epoch_schedule(writer.cases,writer.schedule); self.closures = []
        self._authority = object(); self._completion = None; self._epochs = 0; self._blocked = False; self._births = {}
        writer._epoch_runner = self
    def _deadline(self, end):
        instant = time.monotonic()
        require(not self._blocked and self.writer is self._writer and type(end) in (int,float) and math.isfinite(end)
                and self.package_end == self._package_end and instant < end <= min(self._package_end,instant+15)
                and self.writer.state == "UNEXPOSED" and self.writer.active is None and not self.writer.owned
                and self.writer._epoch_runner is self,"cleanup")
        if self._epochs:
            kind,proof = self.closures[-1]
            if kind == "normal":
                require(type(proof) is NormalRestoreBarrier and proof is self._completion is self.writer._normal_completion
                        and proof.hook._barrier is proof,"cleanup")
            elif kind == "c26":
                require(type(proof) is C26WaitReceipt and proof is self._completion is self.writer._c26_completion
                        and proof is self._c26_hook.wait_receipt and proof.proc is self._c26_hook.proc,"cleanup")
            else:
                require(kind == "b-unexposed" and type(proof) is GuardianBRestoreReceipt and proof is self._completion
                        and proof is self.writer._b_completion and proof.runner is self and proof.authority is self._authority
                        and proof.inventory == self.writer.baseline and proof.record is self._refusal_record,"cleanup")
        else: require(self._completion is None and self.writer._normal_completion is None and not self.writer.ledger,"cleanup")
        self.writer.end = end
    def _fresh(self, index, generation, envelope):
        case = self.writer.cases[index]
        if case["action"] not in ("restart","crash-restart"): return
        birth = envelope["registeredEngine"]; require(type(birth) is dict,"reap_unproved")
        previous = self._births.get(index)
        require((generation == 1 and previous is None) or (previous is not None and previous[0] == generation-1
                and tuple(birth[k] for k in ("pid","uid","group","session","seconds","micros")) != previous[1]),"reap_unproved")
        self._births[index] = generation,tuple(birth[k] for k in ("pid","uid","group","session","seconds","micros"))
    def _check_engine(self,index,end,records,cancel,controller):
        if not self.writer.epoch_config or not self.writer.cases[index]["engine"]: return
        require(type(controller) is GuardianPublicationController,"producer-blocked"); controller.admit_tool(json.loads(controller._tool_current))
        root = self.writer.root; fixture = json.loads(bytes.fromhex(self.writer.active["slots"][0]["bytes"]))
        parameters = ["SELF="+str(root/"bin/sing-box"),"CONFIG="+str(root/"config/engine.json"),"WORK="+str(root/"work/guardian/engine"),
                      "BIND=127.0.0.1:"+str(fixture["socks_port"]),"CONNECT=127.0.0.1:"+str(fixture["echo_port"])]
        argv = ["/usr/bin/sandbox-exec"]+[v for p in parameters for v in ("-D",p)]+["-f",str(root/"profiles/engine.sb"),str(root/"bin/sing-box"),"check","-c",str(root/"config/engine.json"),"-D",str(root/"work/guardian/engine"),"--disable-color"]
        env = dict(HOME=str(root/"work"),TMPDIR=str(root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
        count = len(records); capture(argv,root,env,min(self.package_end,end),14,records,cancel)
        require(len(records) == count+1 and records[-1]["exit"] == 0 and all(records[-1][k] is True for k in ("drained","reaped","fd_closed")),"cleanup")
        self._check_record = records[-1]; self.writer._check_inventory()

    def run(self, index, generation, fixture, end, records, cancel, publication_controller=None):
        require(type(index) is int and type(generation) is int and 0 <= index < 70 and 1 <= generation <= 3
                and self._epochs < len(self._plan) and self.writer.cases[index]["action"] != "supervisor-death","cleanup")
        try:
            self._deadline(end)
            ctx = guardian_case_contexts(self.writer.cases,self.writer.package,self.writer.ledger,schedule=self.writer.schedule)[index]
            require(guardian_epoch_schedule(self.writer.cases,self.writer.schedule)[len(self.writer.ledger)] == (index,generation),"invalid_fixture")
            receipt = self.writer.prepare(ctx,index,generation,fixture)
            require(self.writer.state == "ACTIVE_UNEXPOSED" and self.writer.published,"cleanup")
            if publication_controller is not None:
                require(type(publication_controller) is GuardianPublicationController,"cleanup")
                publication_controller.render_and_publish(self.writer,ctx,index,generation,end,records,cancel)
            fixture_hash = next(s["sha256"] for s in self.writer.active["slots"] if s["path"] == "config/fixture.json")
            self._check_engine(index,end,records,cancel,publication_controller)
            hook = GuardianNormalOwnerHook(ctx,self.writer.cases,generation,fixture_hash,end,publication_controller if self.writer.epoch_config else None,
                self.writer.active["slots"][2]["sha256"] if self.writer.epoch_config else None)
            root = self.writer.root
            env = dict(HOME=str(root/"work"),TMPDIR=str(root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
            capture([str(root/"bin/guardian"),"supervisor",str(root),ctx["caseToken"],str(generation),str(index),str(end)],root,env,self.package_end,15,records,cancel,hook,self.writer,normal_end=end)
            envelope = hook.publish(records[-1]); self._fresh(index,generation,envelope)
            require(self.writer.state == "UNEXPOSED" and self.writer.active is None and self.writer._normal_completion is hook._barrier,"cleanup")
            self._completion = hook._barrier; self.closures.append(("normal",hook._barrier)); self._epochs += 1
            return dict(epoch=self._epochs,index=index,generation=generation,nonce=self.writer.ledger[-1],owner=envelope,
                        restartComplete=self.writer.cases[index]["action"] in ("restart","crash-restart") and generation == 3,runtimeEligible=False)
        except Exception as error:
            self._blocked = True; self.writer.state = "BLOCKED"
            self.writer.errors.append(dict(stage="normal-epoch",code=getattr(error,"code","cleanup")))
            raise

    def _prepare_integrated(self,index,generation,fixture,end,records,cancel,controller):
        require(self.writer.schedule == GUARDIAN_SCHEDULE and self._epochs < len(self._plan)
                and self._plan[self._epochs] == (index,generation),"invalid_fixture")
        self._deadline(end)
        ctx = guardian_case_contexts(self.writer.cases,self.writer.package,self.writer.ledger,schedule=self.writer.schedule)[index]
        self.writer.prepare(ctx,index,generation,fixture)
        require(self.writer.state == "ACTIVE_UNEXPOSED" and self.writer.published,"cleanup")
        require(type(controller) is GuardianPublicationController,"cleanup")
        controller.render_and_publish(self.writer,ctx,index,generation,end,records,cancel)
        require(len(self.writer.active["slots"]) == 3 and not self.writer.owned,"cleanup")
        return ctx
    def run_c26(self,index,generation,fixture,end,records,cancel,publication_controller=None):
        require(type(index) is int and type(generation) is int and 0 <= index < 70
                and self.writer.cases[index]["action"] == "supervisor-death","cleanup")
        try:
            ctx = self._prepare_integrated(index,generation,fixture,end,records,cancel,publication_controller)
            self._check_engine(index,end,records,cancel,publication_controller)
            hook = GuardianCaptureHook(ctx["caseToken"],generation,end,(ctx,self.writer.cases,self.writer.active["slots"][0]["sha256"],
                self.writer.active["slots"][1]["sha256"],self.writer.active["slots"][2]["sha256"],publication_controller)); root = self.writer.root
            env = dict(HOME=str(root/"work"),TMPDIR=str(root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
            capture([str(root/"bin/guardian"),"supervisor",str(root),ctx["caseToken"],str(generation),str(index),str(end)],
                    root,env,self.package_end,15,records,cancel,hook,self.writer)
            record = records[-1]; envelope = hook.publish(record)
            require(record.get("fixture_writer",{}).get("state") == "UNEXPOSED","reap_unproved")
            require(type(hook.wait_receipt) is C26WaitReceipt and self.writer.state == "UNEXPOSED" and self.writer.active is None,"reap_unproved")
            self._c26_hook = hook; self.writer._c26_completion = hook.wait_receipt; self._completion = hook.wait_receipt
            self.closures.append(("c26",hook.wait_receipt)); self._epochs += 1
            return dict(epoch=self._epochs,index=index,generation=generation,nonce=self.writer.ledger[-1],owner=envelope,
                        effects=hook.effects,prelossHash=hook.preloss_hash,runtimeEligible=False)
        except Exception as error:
            self._blocked = True; self.writer.state = "BLOCKED"
            self.writer.errors.append(dict(stage="c26-epoch",code=getattr(error,"code","cleanup"))); raise
    def run_refusal(self,index,generation,fixture,end,records,cancel,publication_controller=None):
        require(type(index) is int and type(generation) is int and 0 <= index < 70 and self.writer.cases[index]["action"] in
                ("wrong-tool","wrong-platform","wrong-profile","wrong-engine","symlink","root-replacement","environment","argv",
                 "source-limit","report-limit","manifest-limit","bad-config"),"cleanup")
        try:
            ctx = self._prepare_integrated(index,generation,fixture,end,records,cancel,publication_controller)
            record = guardian_b_refusal(self.writer,publication_controller,index,generation,end,records,cancel,self.package_end)
            require(self.writer.state == "ACTIVE_UNEXPOSED" and self.writer.hook is None and not self.writer.owned,"cleanup")
            restore = self.writer.rollback_unexposed()
            proof = GuardianBRestoreReceipt(self,record,restore,self._authority)
            self.writer._b_completion = proof; self._completion = proof; self._refusal_record = record
            self.closures.append(("b-unexposed",proof)); self._epochs += 1
            return dict(epoch=self._epochs,index=index,generation=generation,nonce=self.writer.ledger[-1],owner=record,runtimeEligible=False)
        except Exception as error:
            self._blocked = True; self.writer.state = "BLOCKED"
            self.writer.errors.append(dict(stage="b-refusal",code=getattr(error,"code","cleanup"))); raise

def guardian_control_measure(**values):
    fields = {k:None for k in ("rc","errno","count","sha256","birth","identity","argvHash","envHash","stage","bytes","at_ms")}
    require(set(values) <= set(fields),"identity"); fields.update(values); return fields


def guardian_control_evidence(action,kind,stage,raw,expected,observed,subject=None,child=None):
    require(type(raw) is bytes and kind in ("owned-mutation","boundary-injection","injected-api","held-topology","inherited-child"),"identity")
    value = dict(action=action,kind=kind,stage=stage,inputHash=digest(raw),expected=expected,observed=observed,subject=subject,child=child)
    require(len(json.dumps(value,sort_keys=True,separators=(",",":")).encode()) <= 4096,"overflow")
    return value


def guardian_launch_admission(argv,env,root,ctx,generation,index,end):
    expected_argv = [str(root/"bin/guardian"),"supervisor",str(root),ctx["caseToken"],str(generation),str(index),str(end)]
    expected_env = dict(HOME=str(root/"work"),TMPDIR=str(root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
    require(type(argv) is list and argv == expected_argv and type(env) is dict and env == expected_env,"identity")
    return argv,env


def guardian_b_refusal(writer,controller,index,generation,end,records,cancel,whole):
    require(type(writer) is GuardianFixtureWriter and writer.epoch_config and writer.state == "ACTIVE_UNEXPOSED"
            and writer.active is not None and len(writer.active["slots"]) == 3 and writer.hook is None and not writer.owned
            and type(controller) is GuardianPublicationController and controller.state == "PUBLISHED","cleanup")
    action = writer.cases[index]["action"]; ctx = writer.active["ctx"]; writer._check_inventory()
    before = json.loads(json.dumps(writer.current)); record = None; raw = b""; close_results = []
    expected = guardian_control_measure(); observed = guardian_control_measure(); kind = "boundary-injection"; failure = None
    def encoded(value): return json.dumps(value,sort_keys=True,separators=(",",":")).encode()
    def refuse(call,code):
        try: call()
        except Reject as error:
            require(error.code == code,"identity"); return error.code
        raise Reject("denial")
    if action == "wrong-tool":
        original = controller.admit_tool(json.loads(controller._tool_current)); candidate = json.loads(controller._tool_current)
        candidate["sha256"] = ("0" if candidate["sha256"][0] != "0" else "1")+candidate["sha256"][1:]
        raw = encoded(candidate); expected = guardian_control_measure(sha256=digest(encoded(original)),stage="identity")
        observed = guardian_control_measure(sha256=digest(raw),stage=refuse(lambda:controller.admit_tool(candidate),"identity"))
    elif action == "wrong-platform":
        require(controller.platform is not None,"producer-blocked")
        original = json.loads(controller.platform); candidate = dict(original); candidate["os"] = "unsupported"
        raw = encoded(candidate); expected = guardian_control_measure(sha256=digest(encoded(original)),stage="identity")
        observed = guardian_control_measure(sha256=digest(raw),stage=refuse(lambda:controller.admit_platform(candidate),"identity"))
    elif action == "wrong-profile":
        original = next(e for e in writer.baseline if e["path"] == "profiles/guardian.sb")
        candidate = dict(original); candidate["sha256"] = ("0" if original["sha256"][0] != "0" else "1")+original["sha256"][1:]
        raw = encoded(candidate); expected = guardian_control_measure(sha256=digest(encoded(original)),stage="profile")
        def admission(): require(encoded(candidate) == encoded(original),"profile")
        observed = guardian_control_measure(sha256=digest(raw),stage=refuse(admission,"profile"))
    elif action == "wrong-engine":
        inert = b"owned finite inert engine identity control\n"; expected_hash = digest(inert)
        candidate = ("0" if expected_hash[0] != "0" else "1")+expected_hash[1:]; raw = candidate.encode()
        expected = guardian_control_measure(sha256=expected_hash,stage="identity")
        def admission(): require(candidate == digest(inert),"identity")
        observed = guardian_control_measure(sha256=candidate,stage=refuse(admission,"identity"))
    elif action in ("environment","argv"):
        argv = [str(writer.root/"bin/guardian"),"supervisor",str(writer.root),ctx["caseToken"],str(generation),str(index),str(end)]
        env = dict(HOME=str(writer.root/"work"),TMPDIR=str(writer.root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
        guardian_launch_admission(argv,env,writer.root,ctx,generation,index,end)
        expected = guardian_control_measure(argvHash=digest(encoded(argv)),envHash=digest(encoded(env)),stage="identity")
        if action == "environment": env["DYLD_INSERT_LIBRARIES"] = ""
        else: argv.append("-C")
        raw = encoded([argv,env])
        observed = guardian_control_measure(argvHash=digest(encoded(argv)),envHash=digest(encoded(env)),
            stage=refuse(lambda:guardian_launch_admission(argv,env,writer.root,ctx,generation,index,end),"identity"))
    elif action in ("report-limit","manifest-limit"):
        if action == "report-limit":
            value = "x"*65534; raw = (json.dumps(value)+"\n").encode(); limit = 65536
            require(len(raw) == 65537,"identity")
            guardian_normal_encode("x"*65533,65536)
            code = refuse(lambda:guardian_normal_encode(value,65536),"reap_unproved")
        else:
            value = [{} for _ in range(129)]; raw = encoded(value); limit = 128
            guardian_inventory_transition(writer.current,writer.current)
            code = refuse(lambda:guardian_inventory_transition(writer.current,value),"cleanup")
        expected = guardian_control_measure(count=limit,stage="overflow")
        observed = guardian_control_measure(count=len(raw) if action == "report-limit" else len(value),sha256=digest(raw),stage=code)
    elif action in ("symlink","root-replacement","source-limit"):
        kind = "owned-mutation"; root = writer.root
        # Mutation slots are exact, exclusively created and restored; uncertain identity retains both trees.
        if action == "symlink":
            original = root/"config/case.json"; saved = root/"config/case-control.saved"
            pin = original.lstat(); require(stat.S_ISREG(pin.st_mode) and pin.st_uid == writer.uid and pin.st_nlink == 1,"cleanup")
            require(not saved.exists() and not saved.is_symlink(),"cleanup"); os.rename(original,saved)
            link_pin = None
            try:
                os.symlink(str(saved),original); link_pin = original.lstat(); require(stat.S_ISLNK(link_pin.st_mode),"cleanup")
                raw = encoded(dict(path=str(original),target=str(saved),inode=link_pin.st_ino))
                try: writer._check_inventory()
                except (Reject,OSError) as error: failure = getattr(error,"code","source-mismatch")
                require(failure is not None,"denial")
            finally:
                require(link_pin is not None and original.lstat() == link_pin and saved.lstat() == pin,"cleanup")
                original.unlink(); os.rename(saved,original)
        elif action == "root-replacement":
            original = root/"config"; saved = root/"config-control.saved"; pin = original.lstat()
            require(stat.S_ISDIR(pin.st_mode) and pin.st_uid == writer.uid and not saved.exists() and not saved.is_symlink(),"cleanup")
            os.rename(original,saved); replacement = None
            try:
                original.mkdir(mode=0o700); replacement = original.lstat()
                require(replacement.st_ino != pin.st_ino,"cleanup")
                raw = encoded(dict(path=str(original),expectedInode=pin.st_ino,observedInode=replacement.st_ino))
                try: writer._check_inventory()
                except (Reject,OSError) as error: failure = getattr(error,"code","cleanup")
                require(failure is not None,"denial")
            finally:
                require(replacement is not None and original.lstat() == replacement and saved.lstat().st_ino == pin.st_ino,"cleanup")
                original.rmdir(); os.rename(saved,original)
        else:
            path = root/"work/source-limit.swift"; cap = GUARDIAN_FILES[f"{P}/Guardian.swift"]; payload = b"x"*(cap+1)
            fd = os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600); pin = os.fstat(fd); offset = 0
            try:
                while offset < len(payload):
                    checkpoint(end,cancel); count = os.write(fd,payload[offset:]); require(type(count) is int and count > 0,"cleanup"); offset += count
                os.fsync(fd)
            finally:
                acquired,fd = fd,None; number = 0
                try: os.close(acquired)
                except OSError as error: number = error.errno
                close_results.append(dict(fd=acquired,rc=0 if number == 0 else -1,errno=number))
            try:
                require(close_results[-1]["rc"] == 0 and path.lstat().st_ino == pin.st_ino,"cleanup")
                raw = encoded(dict(path=str(path),count=len(payload),sha256=digest(payload),cap=cap))
                failure = refuse(lambda:regular(path,cap,0o600,end),"source-mismatch")
            finally:
                require(path.lstat().st_ino == pin.st_ino and path.lstat().st_uid == writer.uid,"cleanup"); path.unlink()
        require(failure is not None,"denial"); writer._check_inventory()
        expected = guardian_control_measure(stage="identity",count=cap if action == "source-limit" else pin.st_ino)
        observed = guardian_control_measure(sha256=digest(raw),stage=failure,count=cap+1 if action == "source-limit" else link_pin.st_ino if action == "symlink" else replacement.st_ino)
    elif action == "bad-config":
        kind = "owned-mutation"; slot = writer.active["slots"][2]; raw = b"{invalid owned JSON\n"
        try:
            writer.root_fd = writer._acquire(str(writer.root),os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,"bad-root")
            writer.config_fd = writer._acquire("config",os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,"bad-config",writer.root_fd)
            writer._remove_registered(slot["path"],slot["afterIdentity"],bytes.fromhex(slot["bytes"]))
            entry = writer._write_slot(slot["path"],raw)
            slot.update(bytes=raw.hex(),sha256=digest(raw),size=len(raw),afterIdentity=entry)
        finally:
            for fd in list(writer.owned): writer._close(fd)
            writer.root_fd = writer.config_fd = None
        require(all(c["rc"] == 0 for c in writer.fd_results),"cleanup")
        argv = [str(writer.root/"bin/sing-box"),"check","-c",str(writer.root/"config/engine.json"),"-D",str(writer.root/"work/guardian/engine"),"--disable-color"]
        env = dict(HOME=str(writer.root/"work"),TMPDIR=str(writer.root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
        start = len(records)
        try: capture(argv,writer.root,env,whole,14,records,cancel)
        except Reject as error: require(error.code == "tool-unavailable","cleanup")
        require(len(records) == start+1,"cleanup"); record = records[-1]
        require(type(record["exit"]) is int and record["exit"] != 0 and all(record[k] is True for k in ("reaped","drained","fd_closed"))
                and all(type(n) is int and 0 <= n <= 65536 for n in record["bytes"]),"cleanup")
        expected = guardian_control_measure(rc=-1,stage="engine-check")
        observed = guardian_control_measure(rc=record["exit"],count=sum(record["bytes"]),sha256=digest(raw),stage="engine-check")
    else: raise Reject("identity")
    writer._check_inventory(); require(writer.current == before and not writer.owned or action == "bad-config" and not writer.owned,"cleanup")
    evidence = guardian_control_evidence(action,kind,"b-admission",raw,expected,observed)
    result = dict(schema=2,closure="b-unexposed",caseIndex=index,generation=generation,run=ctx["caseToken"],engineSpawns=0,
                fixtureHash=writer.active["slots"][0]["sha256"],contextHash=writer.active["slots"][1]["sha256"],
                engineConfigHash=writer.active["slots"][2]["sha256"],controlEvidence=evidence,fdCloses=close_results,
                effects=dict(scope="CURRENT-plus-owned-denial-controls",profiles={},current={},fdManifest={},
                    files=dict(before={e["path"]:e["sha256"] for e in before if e["type"] == "regular"},after={e["path"]:e["sha256"] for e in writer.current if e["type"] == "regular"}),
                    fdCloses=close_results+[{k:c[k] for k in ("fd","rc","errno")} for c in writer.fd_results],denials=[]),
                before=before,after=json.loads(json.dumps(writer.current)),capture=record,runtimeEligible=False)
    guardian_control_validate(evidence,writer.cases[index],result,ctx,result)
    return result


class GuardianBRestoreReceipt:
    def __init__(self,runner,record,restore,authority):
        require(type(runner) is GuardianFixtureEpochRunner and authority is runner._authority
                and type(record) is dict and record["engineSpawns"] == 0 and record["closure"] == "b-unexposed"
                and runner.writer.state == "UNEXPOSED" and runner.writer.active is None and not runner.writer.owned
                and runner.writer.hook is None and restore["state"] == "UNEXPOSED"
                and all(c["rc"] == 0 for c in runner.writer.fd_results),"cleanup")
        self.runner,self.record,self.restore,self.authority = runner,record,restore,authority
        self.inventory = json.loads(json.dumps(runner.writer.baseline))


def guardian_controls_bytes(value):
    return json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode("ascii")

def guardian_controls_permission(binding, permission):
    err = "producer-blocked"
    require(type(binding) is dict and type(permission) is bytes and 0 < len(permission) <= 8192,err)
    def pairs(items):
        obj = {}
        for k,v in items: require(k not in obj,err); obj[k] = v
        return obj
    try: value = json.loads(permission.decode("ascii"),object_pairs_hook=pairs)
    except (ValueError,UnicodeError,RecursionError): raise Reject(err) from None
    fields = "schema stage feature workflowSha256 sourceManifest contractSha256 matrixSha256 schedule names recipeSha256 targetPredicates toolPolicy seconds guestRemaining"
    require(type(value) is dict and set(value) == set(fields.split()) and guardian_controls_bytes(value) == permission
            and digest(permission) == binding.get("controls_permission_sha256"),err)
    require(all(type(value[k]) is int and value[k] == n for k,n in (("schema",1),("seconds",180),("guestRemaining",1)))
            and type(binding.get("guest_remaining")) is int and binding["guest_remaining"] == 1
            and value["stage"] == "controls" and value["toolPolicy"] == "trusted-vendor-bootstrap",err)
    for k in ("workflowSha256","sourceManifest","contractSha256","matrixSha256","recipeSha256"):
        require(type(value[k]) is str and re.fullmatch(r"[0-9a-f]{64}",value[k]),err)
    require(type(value["feature"]) is str and re.fullmatch(r"[0-9a-f]{40}",value["feature"])
            and value["feature"] == binding.get("feature") and value["workflowSha256"] == binding.get("workflow")
            and value["contractSha256"] == binding.get("controls_contract")
            and value["sourceManifest"] == digest(guardian_controls_bytes(binding.get("sources")))
            and value["matrixSha256"] == GUARDIAN_MATRIX_SHA and value["schedule"] == GUARDIAN_SCHEDULE,err)
    names = value["names"]; target = value["targetPredicates"]
    require(type(names) is list and len(names) == 52 and all(type(n) is str and re.fullmatch(r"[a-z0-9-]{1,64}",n) for n in names)
            and len(set(names)) == 52 and type(target) is dict and set(target) == {"baseline","compiler","sdk"}
            and guardian_controls_bytes(target) == guardian_controls_bytes(binding.get("controls_target_predicates"))
            and guardian_controls_bytes(target["baseline"]) == guardian_controls_bytes(BASE),err)
    for kind,keys,cap in (("compiler","path hash_path version sha256 size",512*1024*1024),
                          ("sdk","path Version CanonicalName MaximumDeploymentTarget sha256 size",256*1024)):
        item = target[kind]; require(type(item) is dict and set(item) == set(keys.split()),err)
        require(type(item["size"]) is int and 0 < item["size"] <= cap and type(item["sha256"]) is str
                and re.fullmatch(r"[0-9a-f]{64}",item["sha256"]),err)
        for key in set(item)-{"size","sha256"}:
            require(type(item[key]) is str and 0 < len(item[key]) <= (2048 if key == "version" else 4096)
                    and item[key].isascii() and all(c == "\n" or 32 <= ord(c) <= 126 for c in item[key]),err)
        require(item["path"] == str(SWIFT if kind == "compiler" else SDK),err)
        if kind == "compiler": require(Path(item["hash_path"]).is_absolute() and Path(item["hash_path"]).is_relative_to(DEV),err)
        else: require(item["CanonicalName"] == "macosx15.5" and all(re.fullmatch(r"[0-9]{1,5}(?:\.[0-9]{1,5}){0,2}",item[k]) for k in ("Version","MaximumDeploymentTarget")),err)
    return value

def guardian_controls_epoch(runner,controller,index,generation,epoch):
    require(type(runner) is GuardianFixtureEpochRunner and type(controller) is GuardianPublicationController
            and type(index) is type(generation) is int and type(epoch) is dict and epoch.get("runtimeEligible") is False,"cleanup")
    writer = runner.writer; case = writer.cases[index]; kind,proof = runner.closures[-1]
    require(not case["engine"] and not runner._blocked and writer.state == "UNEXPOSED" and writer.active is None
            and not writer.owned and proof is runner._completion and epoch["epoch"] == runner._epochs
            and (epoch["index"],epoch["generation"],epoch["nonce"]) == (index,generation,writer.ledger[-1]),"cleanup")
    writer._check_inventory(); require(writer.current == writer.baseline,"cleanup")
    require(set(epoch) == set("epoch index generation nonce owner runtimeEligible".split()) | ({"restartComplete"} if kind == "normal" else set()),"identity")
    ctx = controller._current_observation[4]; authority = controller.effect_authority(case)
    waits = []; drains = []; closes = list(writer.fd_results); resources = []; effects = None
    if kind == "normal":
        require(type(proof) is NormalRestoreBarrier and proof is writer._normal_completion
                and proof.hook._barrier is proof and proof.receipt is proof.hook.wait_receipt,"reap_unproved")
        hook = proof.hook; owner = hook.publish(hook._record)
        require(epoch["owner"] == owner and hook.ctx == ctx and hook.generation == generation,"identity")
        packet = guardian_record(hook._stdout.decode(),case,ctx["caseToken"],hook._record,
                                [c["name"] for c in writer.cases],controller,hook.deadline)
        record = packet["cases"][0]; effects = record["effects"]
        waits.append([proof.receipt.proc.pid,digest(guardian_controls_bytes(owner["s"])),proof.receipt.status])
        drains.append(dict(fds=hook._streams,eof=hook._eof,bytes=hook._record["bytes"]))
        closes += [dict(rc=rc,errno=0) for rc in hook._closed.values()]+owner["resources"]
        held = owner["children"]+([owner["controlChild"]] if owner["controlChild"] is not None else [])
        for child in held:
            waits.append([child["wait"]["pid"],digest(guardian_controls_bytes(child["birth"])),child["wait"]["status"]])
            drains.append(child["drain"]); resources += child["resources"]; closes += child.get("writers",[])
        if owner["controlChild"] is not None: closes += owner["controlChild"]["drain"]["closes"]
    else:
        require(kind == "b-unexposed" and type(proof) is GuardianBRestoreReceipt and proof is writer._b_completion
                and proof.runner is runner and proof.authority is runner._authority and proof.record is runner._refusal_record
                and proof.inventory == writer.baseline and proof.restore["state"] == "UNEXPOSED"
                and epoch["owner"] is proof.record,"cleanup")
        record = proof.record; closes += record["fdCloses"]
    evidence = record["controlEvidence"]
    guardian_control_validate(evidence,case,owner if kind == "normal" else record,ctx,record,authority)
    def measure(value):
        result = {k:v for k,v in value.items() if v is not None}
        for key,keys in (("birth","pid parent uid group session seconds micros status"),("identity","dev ino uid mode size mtime nanos ctime cnanos")):
            if key in result: result[key] = [result[key][k] for k in keys.split()]
        if "bytes" in result:
            raw = bytes.fromhex(result["bytes"]); result["bytes"] = [len(raw),digest(raw)]
        return result
    control = None if evidence is None else dict(kind=evidence["kind"],stage=evidence["stage"],inputHash=evidence["inputHash"],
                                                expected=measure(evidence["expected"]),observed=measure(evidence["observed"]))
    value = dict(index=index,generation=generation,name=case["name"],nonce=epoch["nonce"],closure=kind,
        proofSha256=digest(guardian_controls_bytes(epoch)),effectsSha256=None if effects is None else digest(guardian_controls_bytes(effects)),
        inventories=[digest(guardian_controls_bytes(writer.baseline)),digest(guardian_controls_bytes(writer.current))],wait=waits,
        drain=[sum(len(d[k]) for d in drains) for k in ("fds","eof")]+[sum(d["bytes"][i] for d in drains) for i in (0,1)],
        closes=[len(closes),sum(c["rc"] != 0 for c in closes),sum(c["errno"] != 0 for c in closes)],
        resources=[len(resources),sum(r["rc"] != 0 for r in resources)],control=control,engineSpawns=record["engineSpawns"])
    require(value["engineSpawns"] == 0 and len(guardian_controls_bytes(value)) <= 1536,"overflow")
    return value

def guardian_controls_terminal(payload, cleanup_state, error="none", primary="none"):
    require(cleanup_state == "removed" and error == primary == "none","cleanup")
    payload = dict(payload,result="controls-tested",cleanup=cleanup_state,error=error,primaryError=primary)
    require(len(payload["epochs"]) == payload["epochCount"] == 52,"denial")
    require(len(guardian_controls_bytes({k:v for k,v in payload.items() if k != "epochs"})) <= 12288,"overflow")
    out = dict(schema=2,phase="guardian-control-suite",report=payload,reportSha256=digest(guardian_controls_bytes(payload)))
    require(len(guardian_controls_bytes(out)) <= 65536,"overflow"); return out

def guardian_bootstrap_admit(argv, root, env, budget, guardian_hook, fixture_writer, normal_end, publication_end, retained_stdout):
    require(type(argv) in (list,tuple) and tuple(argv) in GUARDIAN_BOOTSTRAP_ARGV and budget == 14
            and all(v is None for v in (guardian_hook,fixture_writer,normal_end,publication_end,retained_stdout)), "identity")
    require(str(root) == str(Path(root)), "identity"); root = Path(root)
    require(str(root) == "/private/tmp/" + root.name and re.fullmatch(r"easynet-qb-bootstrap-[0-9a-f]{32}",root.name), "identity")
    require(all(not p.is_symlink() for p in (root,*root.parents)) and root.resolve(strict=True) == root, "cleanup")
    info = root.lstat()
    require(info.st_uid == os.getuid() and info.st_mode == stat.S_IFDIR | 0o700, "cleanup")
    require(env == dict(HOME=str(root/"work"),TMPDIR=str(root/"tmp"),PATH="/usr/bin:/bin",
                        LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV)), "identity")
    require(signal.getsignal(signal.SIGCHLD) == signal.SIG_DFL, "cleanup")


def guardian_bootstrap(token, target_predicates, whole, commands, cancel, state):
    root = Path("/private/tmp") / ("easynet-qb-bootstrap-" + token)
    original = expected = None; allocated = False; closed = True; position = 0
    state.update(bootstrap_stage="allocation",bootstrap_command="none",bootstrap_cleanup="not-created")
    detail = dict(bootstrapCapture=dict(record="absent",exit="unobserved",reaped=None,drained=None,fdClosed=None,primary="unknown"),
                  bootstrapCleanupStop="not-entered")
    def note(site=None):
        try:
            if site is not None: detail.setdefault("bootstrapFirstFailure",site)
            if "bootstrapFirstFailure" in detail: state.update(detail)
        except Exception: pass
    def project(count):
        try:
            rec = commands[-1] if len(commands) == count+1 else None
            valid = type(rec) is dict and type(rec.get("command")) is int and rec["command"] == count
            value = dict(record="present" if valid else "absent" if len(commands) == count else "invalid",
                         exit="unobserved",reaped=None,drained=None,fdClosed=None,primary="unknown")
            if valid:
                code = rec.get("exit"); primary = rec.get("primary_error")
                if type(code) is int: value["exit"] = "zero" if code == 0 else "nonzero"
                for key,source in (("reaped","reaped"),("drained","drained"),("fdClosed","fd_closed")):
                    if type(rec.get(source)) is bool: value[key] = rec[source]
                if type(primary) is str and primary in ("none","identity","spawn","cleanup","timeout","cancelled","overflow","tool-unavailable","reap_unproved"):
                    value["primary"] = primary
            detail["bootstrapCapture"] = value
        except Exception: pass
    def strict_original(phase):
        step = "guard"
        try:
            if phase == "final": detail["bootstrapCleanupStop"] = step
            require(original is not None and closed, "cleanup")
            step = "inventory"
            if phase == "final": detail["bootstrapCleanupStop"] = step
            current = inventory(root,sorted(p.name for p in root.iterdir()),whole,entry_cap=128,strict=True)
            step = "compare"
            if phase == "final": detail["bootstrapCleanupStop"] = step
            guardian_inventory_transition(original,current,())
        except (Exception, KeyboardInterrupt):
            note(phase+"-"+step); raise
    try:
        require(re.fullmatch(r"[0-9a-f]{32}",token) and root.parent.resolve() == root.parent
                and not root.parent.is_symlink(), "cleanup")
        state["bootstrap_cleanup"] = "retained"
        root.mkdir(mode=0o700); allocated = True
        info = root.lstat(); owner, inode = info.st_uid, info.st_ino
        require(owner == os.getuid() and info.st_mode == stat.S_IFDIR | 0o700, "cleanup")
        for name in ("work","tmp"): (root/name).mkdir(mode=0o700)
        expected = inventory(root,["work","tmp"],whole-4,entry_cap=128)
        baseline = inventory(root,["work","tmp"],whole-4,entry_cap=128,strict=True)
        require(all(e["mode"] == stat.S_IFDIR | 0o700 for e in baseline), "cleanup"); original = baseline
        env = dict(HOME=str(root/"work"),TMPDIR=str(root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(DEV))
        def run(argv):
            nonlocal position, closed
            require(position < 9 and tuple(argv) == GUARDIAN_BOOTSTRAP_ARGV[position], "identity")
            state["bootstrap_command"] = position; position += 1; count = len(commands); closed = False; failure = None
            try: return capture(argv,root,env,whole,14,commands,cancel,trusted_bootstrap=True)
            except Reject as error:
                failure = error; note("capture")
                if len(commands) == count+1 and commands[-1]["primary_error"] != error.code:
                    state["primary-error"] = commands[-1]["primary_error"]
                raise
            except (Exception, KeyboardInterrupt):
                note("capture"); raise
            finally:
                project(count)
                closed = len(commands) == count+1 and all(commands[-1].get(k) is True for k in ("reaped","drained","fd_closed"))
                # Never replace the first capture failure with an inventory failure.
                try: strict_original("post-capture")
                except Exception:
                    if failure is not None: raise failure
                    raise
        state["bootstrap_stage"] = "baseline"
        observed = dict(zip(("os","build","arch","xcode","sdk_version"),(run(argv) for argv in GUARDIAN_BOOTSTRAP_ARGV[:5])))
        observed.update(image_os=os.environ.get("ImageOS"),image_version=os.environ.get("ImageVersion"))
        state["bootstrap_stage"] = "compiler"
        compiler, sdk = identity(run,observed,whole-4)
        require(position == 9, "identity")
        state.update(bootstrap_stage="sdk-metadata",bootstrap_command="none")
        sdk_metadata = read_sdk_metadata(sdk,whole-4)
        state["bootstrap_stage"] = "target"
        target = dict(baseline=observed,compiler=compiler,sdk=dict(path=str(sdk),**{k:v for k,v in sdk_metadata.items() if k != "sdkroot-qualified"}))
        require(guardian_controls_bytes(target) == guardian_controls_bytes(target_predicates), "identity")
        state["bootstrap_stage"] = "cleanup"
    except (Exception, KeyboardInterrupt) as error:
        note("other")
        state.setdefault("primary-error",getattr(error,"code","internal"))
        raise
    finally:
        if allocated:
            try:
                strict_original("final")
                detail["bootstrapCleanupStop"] = "remove"
                cleanup(root,owner,inode,expected,whole,entry_cap=128)
                detail["bootstrapCleanupStop"] = "absence"
                require(not root.exists() and not root.is_symlink(), "cleanup")
                state["bootstrap_cleanup"] = "removed"
                detail["bootstrapCleanupStop"] = "removed"; note()
            except Exception:
                note("cleanup-absence" if detail["bootstrapCleanupStop"] == "absence" else "cleanup-remove")
                state["bootstrap_cleanup"] = "retained"
                raise Reject("cleanup") from None
    return observed, compiler, sdk, sdk_metadata


def guardian_package(repo, binding, cancel, whole, permission=None):
    out = result(); out.update(phase="guardian-control-suite", cases=[], expanded_cases=[], gaps=[], tool=None)
    root = None; expected = None; decoy = None; decoy_expected = None; pending = None; commands = []; bootstrap_state = {}; qualified = False
    try:
        permit = guardian_controls_permission(binding,permission)
        data = guardian_sources(repo, binding, whole - 4)
        cases = expanded_guardian_cases(data[f"{P}/Guardian.swift"].decode("utf-8"))
        names = [case["name"] for case in cases]; out["expanded_cases"] = names
        require(binding.get("expanded_cases") == names and binding.get("local_mock_reviewed") is True, "identity")
        # Source card grants zero. A future immutable pre-import binding must supply these exact authorizations.
        require(binding.get("guest_remaining") == 1 and binding.get("source_reviewed") is True, "identity")
        control_names = [c["name"] for c in cases if not c["engine"]]
        recipe = dict(sourceManifest=permit["sourceManifest"],matrixSha256=GUARDIAN_MATRIX_SHA,schedule=GUARDIAN_SCHEDULE,
                      profilePaths=sorted(guardian_publication_paths(cases,True)),recipe="Guardian.swift/--prepare/v1")
        require(permit["names"] == control_names and permit["recipeSha256"] == digest(guardian_controls_bytes(recipe))
                and digest(regular(repo / "docs/planning/poc/client-framework/native-hosted-controls-wiring-contract.md",32768,0o644,whole-4)) == permit["contractSha256"],"producer-blocked")
        fixture = binding.get("fixture")
        require(isinstance(fixture, dict) and set(fixture) == {"version", "socks_port", "echo_port", "nonce"}
                and type(fixture["version"]) is int and fixture["version"] == 1
                and type(fixture["socks_port"]) is int and type(fixture["echo_port"]) is int
                and 1024 <= fixture["socks_port"] <= 65534 and 1024 <= fixture["echo_port"] <= 65534
                and fixture["socks_port"] != fixture["echo_port"]
                and re.fullmatch(r"[0-9a-f]{32}", fixture["nonce"]), "invalid_fixture")
        token = uuid.uuid4().hex
        observed, compiler, sdk, sdk_metadata = guardian_bootstrap(token,permit["targetPredicates"],whole,commands,cancel,bootstrap_state)
        qualified = True
        out.update(baseline=observed,sdk_metadata=sdk_metadata)
        target = dict(baseline=observed,compiler=compiler,sdk=dict(path=str(sdk),**{k:v for k,v in sdk_metadata.items() if k != "sdkroot-qualified"}))
        root = Path("/private/tmp") / ("easynet-qb-guardian-" + token)
        require(root.parent.resolve() == root.parent and not root.parent.is_symlink(), "cleanup")
        root.mkdir(mode=0o700); owner, inode = root.stat().st_uid, root.stat().st_ino
        out["run_token"] = token
        for name in ("bin", "config", "profiles", "work", "work/guardian", "work/guardian/engine", "result", "src", "tmp", "module-cache"):
            (root / name).mkdir(mode=0o700)
        def put(path, value):
            fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
            with os.fdopen(fd, "wb") as stream: stream.write(value)
        for name in ("Guardian.swift", "Lifecycle.swift", "Tests/GuardianTests.swift"):
            put(root / "src" / Path(name).name, data[f"{P}/{name}"])
        put(root / "config/fixture.json", json.dumps(fixture, separators=(",", ":")).encode())
        decoy = root.with_name(root.name + "-decoy"); decoy.mkdir(mode=0o700); put(decoy / "read.txt", b"owned decoy\n")
        decoy_owner, decoy_inode = decoy.stat().st_uid, decoy.stat().st_ino
        decoy_expected = inventory(decoy, ["read.txt"], whole - 4)
        expected = inventory(root, sorted(p.name for p in root.iterdir()), whole - 4, entry_cap=128)
        env = {"HOME": str(root / "work"), "TMPDIR": str(root / "tmp"), "PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "DEVELOPER_DIR": str(DEV)}
        frozen = inventory(root, sorted(p.name for p in root.iterdir()), whole - 4, entry_cap=128, strict=True)
        def run(argv, budget=14, hook=None, publications=()):
            nonlocal expected, frozen
            checkpoint(whole - 4, cancel)
            # CORE has no admitted compiler-cache/probe publication set. Refuse before any phase effects.
            require("-module-cache-path" not in argv and not (len(argv) > 1 and argv[1] == "supervisor"), "unplanned-publication")
            require(all(isinstance(item, dict) and set(item) == {"path", "type", "size", "sha256", "uid", "mode", "ancestors"}
                        for item in publications), "unplanned-publication")
            try:
                return capture(argv, root, env, whole, budget, commands, cancel, hook)
            finally:
                rec = commands[-1] if commands else {}
                if all(rec.get(k) is True for k in ("reaped", "drained", "fd_closed")):
                    current = inventory(root, sorted(p.name for p in root.iterdir()), whole - 1,
                                        root / "bin/sing-box" if (root / "bin/sing-box").exists() else None, 128, True)
                    require(expected is not None, "cleanup")
                    frozen = guardian_inventory_transition(frozen, current, publications)
                    # Keep the original cleanup inventory format; admission above is the stricter independent boundary.
                    expected = inventory(root, sorted(p.name for p in root.iterdir()), whole - 1,
                                         root / "bin/sing-box" if (root / "bin/sing-box").exists() else None, 128)
                else:
                    expected = None
        env["SDKROOT"] = str(sdk)
        executable = root / "bin/guardian"
        publication_controller = GuardianPublicationController(root,env,
            {name:digest(data[f"{P}/"+({"GuardianTests.swift":"Tests/GuardianTests.swift"}.get(name,name))])
             for name in ("Lifecycle.swift","Guardian.swift","GuardianTests.swift")},compiler,whole,platform=observed)
        publication_controller.compile(commands,cancel,min(whole-4,time.monotonic()+120))
        frozen,expected = publication_controller.compiler_inventories()
        pure = json.loads(run([str(executable), "--pure-tests"]))
        require(pure.get("schema") == 1 and pure.get("result") == "passed" and pure.get("failed_cases") == [], "pure-test")
        writer = GuardianFixtureWriter(root,cases,token,frozen,(root/"config/fixture.json").read_bytes(),owner,whole,
                                       schedule=GUARDIAN_SCHEDULE)
        runner = GuardianFixtureEpochRunner(writer,whole); epochs = []; completed = {}
        refusal_actions = {"wrong-tool","wrong-platform","wrong-profile","wrong-engine","symlink","root-replacement","environment","argv",
                           "source-limit","report-limit","manifest-limit","bad-config"}
        controls = [(i,g) for i,g in guardian_epoch_schedule(cases,GUARDIAN_SCHEDULE) if not cases[i]["engine"]]
        for index,generation in controls:
            checkpoint(whole-4,cancel); end = min(whole-4,time.monotonic()+15)
            context = guardian_case_contexts(cases,token,writer.ledger,schedule=GUARDIAN_SCHEDULE)[index]
            active_fixture = dict(fixture,nonce=context["generations"][generation-1]["nonce"])
            dispatch = runner.run_refusal if cases[index]["action"] in refusal_actions else runner.run
            value = dispatch(index,generation,active_fixture,end,commands,cancel,publication_controller)
            epochs.append(guardian_controls_epoch(runner,publication_controller,index,generation,value)); completed[index] = True
            require(writer.state == "UNEXPOSED" and writer.active is None and not writer.owned,"cleanup")
        require(len(controls) == len(completed) == 52 and len(epochs) == 52 and not runner._blocked,"denial")
        pending = dict(schema=2,stage="controls",result="pending",error="none",primaryError="none",
            sourceManifest=permit["sourceManifest"],recipeSha256=permit["recipeSha256"],matrixSha256=GUARDIAN_MATRIX_SHA,
            schedule=GUARDIAN_SCHEDULE,target=target,tool=publication_controller.admit_tool(json.loads(publication_controller._tool_current)),
            symbols=json.loads(publication_controller._symbol_current),profiles={e["path"]:e["sha256"] for e in writer.baseline if e["path"].startswith("profiles/")},
            names=control_names,epochCount=len(epochs),epochs=epochs,cleanup="pending",runtimeEligible=False)
        require(set(pending["profiles"]) == set(recipe["profilePaths"]),"profile")
        frozen = writer.baseline
        expected = [{k:e[k] for k in (("path","inode","type","size","sha256") if e["type"] == "regular" else ("path","inode","type"))} for e in frozen]
        out["error"] = "none"
        return out
        # No independently accepted control receipt/runtime engine binding exists under SOURCE.
        # This exact stop remains before archive access; a control report is not an extraction grant.
        require(False,"producer-blocked")
        archive = Path(binding.get("archive_path","")); require(archive.is_absolute(),"identity")
        extract_guardian_engine(archive,root,whole-4,binding)
        extracted = inventory(root,sorted(p.name for p in root.iterdir()),whole-4,root/"bin/sing-box",128,True)
        old = {e["path"]:e for e in writer.baseline}; new = {e["path"]:e for e in extracted}
        require(set(new) == set(old)|{"bin/sing-box"} and all(new[p] == e for p,e in old.items()),"cleanup")
        engine_entry = new["bin/sing-box"]
        require(engine_entry["type"] == "regular" and engine_entry["mode"] == stat.S_IFREG|0o700
                and engine_entry["uid"] == writer.uid and engine_entry["sha256"] == ENGINE_SHA,"identity")
        writer.baseline = json.loads(json.dumps(extracted)); writer.current = json.loads(json.dumps(extracted))
        frozen = writer.baseline
        expected = [{k:e[k] for k in (("path","inode","type","size","sha256") if e["type"] == "regular" else ("path","inode","type"))} for e in frozen]
        version_raw = []
        version = capture([str(root/"bin/sing-box"),"version","--name","--disable-color"],root,env,whole,14,out["commands"],cancel,retained_stdout=version_raw)
        require(version == "1.14.2" and version_raw == [b"1.14.2\n"] and out["commands"][-1]["bytes"] == [7,0],"identity")
        writer._check_inventory()
        for index,generation in guardian_epoch_schedule(cases,GUARDIAN_SCHEDULE)[52:]:
            context = guardian_case_contexts(cases,token,writer.ledger,schedule=GUARDIAN_SCHEDULE)[index]
            active_fixture = dict(fixture,nonce=context["generations"][generation-1]["nonce"]); end = min(whole-4,time.monotonic()+15)
            action = cases[index]["action"]
            dispatch = runner.run_c26 if action == "supervisor-death" else runner.run_refusal if action in refusal_actions else runner.run
            value = dispatch(index,generation,active_fixture,end,out["commands"],cancel,publication_controller)
            epochs.append(value); completed[index] = value
            require(writer.state == "UNEXPOSED" and writer.active is None and not writer.owned,"cleanup")
        require(len(completed) == 70 and len(epochs) == 74 and len(writer.ledger) == 74
                and len({c["row"] for c in cases}) == 32 and sum(c["engine"] for c in cases) == 18,"denial")
        out["cases"] = [completed[i] for i in range(70)]; out["epochs"] = epochs
        out.update(result="tested", error="none", **{"candidate-executed": True})
    except Reject as exc:
        out.update(result="failed", error=exc.code)
    except (Exception, KeyboardInterrupt):
        out.update(result="failed", error="internal")
    finally:
        if bootstrap_state and not qualified:
            out.update(bootstrap_state)
            if bootstrap_state["bootstrap_cleanup"] == "retained": out["cleanup"] = "retained"
        if root is not None:
            try:
                require(expected is not None, "cleanup")
                cleanup(root, owner, inode, expected, whole, root / "bin/sing-box" if (root / "bin/sing-box").exists() else None, 128)
                require(not root.exists() and not root.is_symlink(), "cleanup"); out["cleanup"] = "removed"
            except Exception:
                out.update(result="failed", **{"primary-error": out["error"]}, error="cleanup", cleanup="retained")
        if decoy is not None:
            try:
                require(decoy_expected is not None, "cleanup")
                cleanup(decoy,decoy_owner,decoy_inode,decoy_expected,whole,entry_cap=128)
                require(not decoy.exists() and not decoy.is_symlink(), "cleanup")
            except Exception:
                out.setdefault("primary-error",out["error"])
                out.update(result="failed",error="cleanup",cleanup="retained")
        if pending is not None and out["error"] == "none":
            try: final = guardian_controls_terminal(pending,out["cleanup"]); out.clear(); out.update(final)
            except Reject as exc: out.update(result="failed",error=exc.code)
    return out


def emit(out):
    if out.get("phase") == "guardian-control-suite":
        encoded = json.dumps(out, sort_keys=True, separators=(",", ":"))
        if len(encoded.encode()) > 65536:
            encoded = json.dumps({"schema": 1, "phase": "guardian-control-suite", "result": "failed",
                                  "error": "overflow", "cleanup": out.get("cleanup", "unknown"),
                                  "case_count": len(out.get("cases", [])), "engine": "unqualified"})
        print(encoded)
        return
    encoded = json.dumps(out, sort_keys=True, separators=(",", ":"))
    if len(encoded.encode()) > 16384:
        phase = out.get("phase")
        pure_executed = out.get("pure-test-executed") is True
        predicate = out.get("artifact_predicate")
        if predicate not in ("not-run", "file-preflight", "file-mode-bounds", "header-length",
                             "header-fields", "command-header", "command-length", "build-length",
                             "build-fields", "segment-length", "segment-bounds", "segment-overlap",
                             "section-vm", "section-file", "entry-command", "entry-bounds",
                             "plist-read", "plist-content", "passed"):
            predicate = "not-run"
        mismatches = out.get("artifact_build_mismatches")
        sdk_version = out.get("artifact_sdk_version")
        out = result()
        out["phase"] = phase if phase in ("compile", "driver-jobs", "fixture-compile-test") else "compile"
        out["pure-test-executed"] = pure_executed
        if (isinstance(mismatches, dict) and set(mismatches) == {"platform", "minimum", "sdk", "length"}
                and all(type(value) is bool for value in mismatches.values())):
            out["artifact_build_mismatches"] = mismatches
        if (isinstance(sdk_version, dict) and set(sdk_version) == {"major", "minor", "patch"}
                and all(type(value) is int and 0 <= value <= 255 for value in sdk_version.values())):
            out["artifact_sdk_version"] = {key: sdk_version[key] for key in ("major", "minor", "patch")}
        out["artifact_predicate"] = predicate
        out.update(result="failed", error="overflow", cleanup="unknown")
        encoded = json.dumps(out, sort_keys=True, separators=(",", ":"))
    print(encoded)


def main():
    # Trusted immutable workflow verifies binding/source identity BEFORE this import.
    repo = Path(__file__).absolute().parents[5]
    try:
        binding = json.loads(regular(repo / BINDING_PATH, 16384, 0o644))
        require(binding.get("status") == "frozen", "source-mismatch")
        emit(build(repo, binding))
    except (Exception, KeyboardInterrupt):
        emit(result())


if __name__ == "__main__":
    main()
