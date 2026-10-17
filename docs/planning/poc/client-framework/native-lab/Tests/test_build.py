"""Review before execution. Every subprocess is an inert owned Python fixture."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import plistlib
import signal
import errno
import struct
import stat
import sys
import tempfile
import time
import unittest
from unittest.mock import Mock, patch

spec = importlib.util.spec_from_file_location("native_build", Path(__file__).parents[1] / "build.py")
b = importlib.util.module_from_spec(spec)
spec.loader.exec_module(b)


class BuildTests(unittest.TestCase):
    capture_records = {}
    def setUp(self):
        parent = "/private/tmp" if Path("/private/tmp").exists() else "/tmp"
        self.temp = tempfile.TemporaryDirectory(prefix="easynet-qb-test-", dir=parent)
        self.root = Path(self.temp.name).resolve()
        (self.root / "tmp").mkdir()
        self.records = self.capture_records[self._testMethodName] = []

    def tearDown(self):
        self.temp.cleanup()
        self.assertFalse(self.root.exists())

    def reject(self, code, call, *args):
        with self.assertRaises(b.Reject) as raised:
            call(*args)
        self.assertEqual(raised.exception.code, code)

    def fake(self, program, budget=5):
        source = self.root / "fixture.py"
        source.write_text(program)
        records = []
        try:
            value = b.capture([sys.executable, "-I", "-B", str(source)], self.root,
                              b.environment(self.root), time.monotonic() + 10, budget, records)
            return value, records
        except b.Reject as exc:
            return exc.code, records
        finally:
            self.records.extend(records[:max(0, 2 - len(self.records))])

    def manifest(self):
        entries = {}
        for name in b.FILES:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"inert source\n")
            path.chmod(0o644)
            entries[name] = {"type": "regular", "mode": 0o644,
                             "sha256": b.digest(path.read_bytes()), "size": path.stat().st_size}
        contract = self.root / "docs/planning/poc/client-framework/native-build-contract.md"
        contract.write_bytes(b"accepted fixture contract")
        return {"schema": 1, "feature": "1" * 40, "checkout": "1" * 40,
                "workflow": entries[".github/workflows/g0-client-native-build.yml"]["sha256"],
                "contract": b.digest(contract.read_bytes()), "sources": entries,
                "manifest": b.digest(json.dumps(entries, sort_keys=True, separators=(",", ":")).encode())}

    def binary(self, sectioned=False):
        executable = self.root / "EasyNetNativeLab"
        if sectioned:
            section1 = struct.pack("<16s16sQQ8I", b"__one", b"__TEXT", 0x1000001E0, 16, 480, 0, 0, 0, 0, 0, 0, 0)
            section2 = struct.pack("<16s16sQQ8I", b"__two", b"__TEXT", 0x1000001F0, 16, 496, 0, 0, 0, 0, 0, 0, 0)
            zero = struct.pack("<16s16sQQ8I", b"__zero", b"__BSS", 0x100001100, 64, 9999, 0, 0, 0, 1, 0, 0, 0)
            segment = (struct.pack("<II16sQQQQiiII", 0x19, 232, b"__TEXT", 0x100000000,
                                   4096, 0, 512, 7, 5, 2, 0) + section1 + section2 +
                       struct.pack("<II16sQQQQiiII", 0x19, 152, b"__BSS", 0x100001000,
                                   4096, 512, 0, 3, 3, 1, 0) + zero)
            entry_at, commands, total_size = 480, 432, 512
        else:
            segment = struct.pack("<II16sQQQQiiII", 0x19, 72, b"__TEXT", 0x100000000,
                                  4096, 0, 256, 7, 5, 0, 0)
            entry_at, commands, total_size = 200, 120, 256
        entry = struct.pack("<IIQQ", 0x80000028, 24, entry_at, 0)
        build = struct.pack("<6I", 0x32, 24, 1, 0xF0000, 0xF0500, 0)
        count = 4 if sectioned else 3
        data = struct.pack("<8I", 0xFEEDFACF, 0x100000C, 0, 2, count, commands, 0, 0) + segment + entry + build
        executable.write_bytes(data + bytes(total_size - len(data)))
        executable.chmod(0o700)
        plist = self.root / "Info.plist"
        plist.write_bytes(plistlib.dumps({"CFBundlePackageType": "APPL", "CFBundleExecutable": executable.name,
            "CFBundleIdentifier": "com.example.easynet.native-lab", "CFBundleName": "EasyNet Native Lab",
            "CFBundleVersion": "0.0.1", "CFBundleShortVersionString": "0.0.1",
            "LSMinimumSystemVersion": "15.0"}))
        plist.chmod(0o600)
        return executable, plist

    def test_source_identity_and_tampering(self):
        binding = self.manifest()
        self.assertEqual(set(b.sources(self.root, binding)), set(b.FILES))
        binding["checkout"] = "2" * 40
        self.reject("source-mismatch", b.sources, self.root, binding)
        binding["checkout"] = binding["feature"]
        (self.root / next(iter(b.FILES))).write_bytes(b"changed")
        self.reject("source-mismatch", b.sources, self.root, binding)

    def test_unfrozen_and_extra_manifest(self):
        self.reject("source-mismatch", b.sources, self.root, None)
        binding = self.manifest()
        binding["sources"]["extra"] = {}
        self.reject("source-mismatch", b.sources, self.root, binding)

    def test_links_modes_and_bounds(self):
        target = self.root / "data"
        target.write_bytes(b"abc")
        link = self.root / "link"
        link.symlink_to(target)
        self.reject("source-mismatch", b.regular, link, 8)
        self.reject("source-mismatch", b.regular, target, 2)
        target.chmod(0o600)
        self.reject("source-mismatch", b.regular, target, 8, 0o644)

    def test_environment_is_constructed(self):
        with patch.dict(os.environ, {"DYLD_INSERT_LIBRARIES": "bad", "SSH_AUTH_SOCK": "bad",
                                     "HTTPS_PROXY": "bad", "HOME": "unchanged"}):
            env = b.environment(self.root)
        self.assertEqual(env["HOME"], "unchanged")
        self.assertTrue(set(env) <= {"PATH", "LC_ALL", "DEVELOPER_DIR", "TMPDIR", "HOME", "CODEX_HOME"})

    def test_changed_baseline_rejected_without_locator(self):
        observed = dict(b.BASE, os="26.0")
        def forbidden(_):
            self.fail("locator ran before baseline rejection")
        self.reject("identity", b.identity, forbidden, observed)

    def test_escaped_locator(self):
        self.reject("identity", b.identity, lambda _: "/usr/bin/false", dict(b.BASE))

    def test_bounded_output_success_and_nonzero(self):
        value, records = self.fake("import sys\nprint('ok')\nsys.stderr.write('detail')\n")
        self.assertEqual(value, "ok")
        self.assertEqual(records[0]["bytes"], [3, 6])
        self.assertTrue(all(records[0][key] for key in ("drained", "fd_closed", "reaped")))
        self.assertEqual(records[0]["group_observation"], "not-requested")
        value, records = self.fake("raise SystemExit(7)\n")
        self.assertEqual(value, "tool-unavailable")
        self.assertEqual(records[0]["exit"], 7)

    def test_flood_timeout_and_kill_reap(self):
        value, records = self.fake("import os\nos.write(1, b'x' * 131072)\n")
        if value == "cleanup":
            rec = records[0]
            self.assertEqual((rec["primary_error"], rec["group_stage"], rec["group_errno"]),
                             ("overflow", "identity", "absent"))
            self.assertTrue(all(rec[key] for key in ("drained", "reaped", "fd_closed")))
        else:
            self.assertEqual(value, "overflow")
        self.assertGreater(records[0]["bytes"][0], 65536)
        value, records = self.fake("import signal,time\nsignal.signal(signal.SIGTERM, signal.SIG_IGN)\ntime.sleep(30)\n")
        self.assertEqual(value, "timeout")
        self.assertTrue(records[0]["reaped"] and records[0]["fd_closed"])
        self.assertEqual(records[0]["exit"], -signal.SIGKILL)

    def test_inherited_pipes_are_drained_before_success(self):
        value, records = self.fake("import os,time\npid=os.fork()\nif pid == 0:\n time.sleep(0.2)\n os.write(1,b'child\\n')\n os._exit(0)\nos._exit(0)\n")
        self.assertEqual(value, "child")
        self.assertTrue(records[0]["drained"] and records[0]["reaped"])

    def test_spawn_failure_and_malformed_text(self):
        records = self.records
        self.reject("spawn", b.capture, [str(self.root / "absent")], self.root, {},
                    time.monotonic() + 10, 5, records)
        self.assertTrue(records[0]["fd_closed"])
        value, _ = self.fake("import os\nos.write(1, b'\\xff')\n")
        self.assertEqual(value, "identity")

    def test_artifact_valid_and_rejection_matrix(self):
        executable, plist = self.binary()
        valid = executable.read_bytes()
        self.assertEqual(b.artifact(executable, plist)["size"], len(valid))
        output = b.result()
        self.assertEqual((output["artifact_predicate"], output["artifact_build_mismatches"],
                          output["artifact_sdk_version"]), ("not-run", None, None))
        self.assertEqual(b.artifact(executable, plist, out=output),
                         {"sha256": b.digest(valid), "size": len(valid)})
        self.assertEqual(output["artifact_predicate"], "passed")
        self.assertEqual(output["artifact_build_mismatches"], dict.fromkeys(("platform", "minimum", "sdk", "length"), False))
        self.assertEqual(output["artifact_sdk_version"], {"major": 15, "minor": 5, "patch": 0})
        for encoded, version in ((0, (0, 0, 0)), (0xF0501, (15, 5, 1)),
                                 (0xFFFFFF, (255, 255, 255)), (0x1000000, None)):
            data = bytearray(valid)
            struct.pack_into("<I", data, 144, encoded)
            executable.write_bytes(data)
            self.reject("artifact", b.artifact, executable, plist, float("inf"), output)
            self.assertEqual(output["artifact_predicate"], "build-fields")
            self.assertEqual(output["artifact_build_mismatches"], {"platform": False, "minimum": False, "sdk": True, "length": False})
            self.assertEqual(output["artifact_sdk_version"], None if version is None else dict(zip(("major", "minor", "patch"), version)))
        valid_version = {"major": 15, "minor": 5, "patch": 1}
        for diagnostic, expected in ((valid_version, valid_version), (None, None), ("15.5.1", None),
                ({"major": 15, "minor": 5}, None), ({**valid_version, "extra": 0}, None),
                ({**valid_version, "major": True}, None), ({**valid_version, "minor": -1}, None),
                ({**valid_version, "major": 256}, None)):
            with contextlib.redirect_stdout(io.StringIO()) as stream:
                b.emit({"artifact_sdk_version": diagnostic, "padding": "x" * 16385})
            self.assertLessEqual(len(stream.getvalue().encode()), 16384)
            self.assertEqual(json.loads(stream.getvalue())["artifact_sdk_version"], expected)
        for offset, key, value in ((136, "platform", 2), (140, "minimum", 0), (144, "sdk", 0), (148, "length", 1)):
            data = bytearray(valid)
            struct.pack_into("<I", data, offset, value)
            executable.write_bytes(data)
            self.reject("artifact", b.artifact, executable, plist, float("inf"), output)
            self.assertEqual(output["artifact_build_mismatches"], {field: field == key for field in ("platform", "minimum", "sdk", "length")})
        data = bytearray(valid)
        for offset, value in ((20, 128), (132, 32), (148, 1), (152, 3), (156, 0)):
            struct.pack_into("<I", data, offset, value)
        executable.write_bytes(data)
        self.assertEqual(b.artifact(executable, plist)["sha256"], b.digest(data))
        variants = [(b"", "header-length"), (valid[:40], "header-fields"),
                    (b"\xca\xfe\xba\xbe" + valid[4:], "header-fields")]
        for offset, value in ((4, 0x1000007), (12, 1), (20, 16), (36, 7),
                              (36, 64), (136, 0xE0000), (140, 0xF0400), (144, 1),
                              (112, 9999), (80, 9999), (92, 1), (96, 1)):
            data = bytearray(valid)
            struct.pack_into("<I", data, offset, value)
            predicate = ("header-fields" if offset in (4, 12, 20) else
                         "command-length" if offset == 36 and value == 7 else
                         "segment-length" if offset == 36 else
                         "build-fields" if offset in (136, 140, 144) else
                         "entry-bounds" if offset == 112 else
                         "segment-bounds" if offset in (80, 96) else
                         "entry-bounds" if offset == 92 else "segment-bounds")
            variants.append((data, predicate))
        for data, predicate in variants:
            executable.write_bytes(data)
            output = {"artifact_sdk_version": {"major": 15, "minor": 5, "patch": 1}}
            self.reject("artifact", b.artifact, executable, plist, float("inf"), output)
            self.assertEqual(output["artifact_predicate"], predicate)
            if predicate in ("header-length", "header-fields", "command-length", "segment-length", "segment-bounds"):
                self.assertIsNone(output["artifact_sdk_version"])
        executable.write_bytes(valid)
        plist.write_bytes(b"malformed")
        output = {}
        self.reject("artifact", b.artifact, executable, plist, float("inf"), output)
        self.assertEqual(output["artifact_predicate"], "plist-read")
        plist.write_bytes(plistlib.dumps({}))
        output = {}
        self.reject("artifact", b.artifact, executable, plist, float("inf"), output)
        self.assertEqual(output["artifact_predicate"], "plist-content")
        plist.write_bytes(plistlib.dumps({"CFBundlePackageType": "APPL", "CFBundleExecutable": executable.name,
            "CFBundleIdentifier": "com.example.easynet.native-lab", "CFBundleName": "EasyNet Native Lab",
            "CFBundleVersion": "0.0.1", "CFBundleShortVersionString": "0.0.1",
            "LSMinimumSystemVersion": "15.0"}))
        sectioned, section_plist = self.binary(sectioned=True)
        section_output = {}
        section_valid = sectioned.read_bytes()
        self.assertEqual(b.artifact(sectioned, section_plist, out=section_output),
                         {"sha256": b.digest(section_valid), "size": len(section_valid)})
        self.assertEqual(section_output["artifact_predicate"], "passed")
        section_data = bytearray(sectioned.read_bytes())
        struct.pack_into("<Q", section_data, 136, 0x100001FFC)
        sectioned.write_bytes(section_data)
        section_output = {}
        self.reject("artifact", b.artifact, sectioned, section_plist, float("inf"), section_output)
        self.assertEqual(section_output["artifact_predicate"], "section-vm")
        struct.pack_into("<Q", section_data, 136, 0x1000001E0)
        struct.pack_into("<I", section_data, 152, 510)
        sectioned.write_bytes(section_data)
        section_output = {}
        self.reject("artifact", b.artifact, sectioned, section_plist, float("inf"), section_output)
        self.assertEqual(section_output["artifact_predicate"], "section-file")
        executable.unlink()
        executable.symlink_to(plist)
        output = {}
        self.reject("artifact", b.artifact, executable, plist, float("inf"), output)
        self.assertEqual(output["artifact_predicate"], "file-mode-bounds")

    def test_inventory_and_cleanup_reject_unexpected_or_replaced(self):
        owned = self.root / "owned"
        owned.mkdir(mode=0o700)
        child = owned / "file"
        child.write_bytes(b"owned")
        info = owned.stat()
        expected = b.inventory(owned, ["file"])
        (owned / "extra").write_bytes(b"unexpected")
        self.reject("cleanup", b.cleanup, owned, info.st_uid, info.st_ino, expected)
        (owned / "extra").unlink()
        self.reject("cleanup", b.cleanup, owned, info.st_uid, info.st_ino + 1, expected)
        child.unlink()
        child.symlink_to(self.root / "outside")
        self.reject("cleanup", b.inventory, owned, ["file"])
        child.unlink()
        child.write_bytes(b"owned")
        b.cleanup(owned, info.st_uid, info.st_ino, b.inventory(owned, ["file"]))
        self.assertFalse(owned.exists())

    def test_owned_early_exit_hung_writer_and_cancellation(self):
        fifo = self.root / "owner-control"
        ready = self.root / "owner-ready"
        os.mkfifo(fifo, 0o600)
        started = time.monotonic()
        # Independent live fixture owner holds its own group identity until fixed
        # cleanup command/watchdog. It never signals a remembered/reaped PID.
        program = f"""import os,signal,time
if os.fork():
 os._exit(0)
signal.signal(signal.SIGTERM, signal.SIG_IGN)
control=os.open({str(fifo)!r},os.O_RDONLY|os.O_NONBLOCK)
with open({str(ready)!r},"x") as marker:
 marker.write("ready")
end=time.monotonic()+6
while time.monotonic()<end:
 if os.read(control,16)==b'cleanup':
  os.killpg(os.getpgrp(),signal.SIGKILL)
 time.sleep(0.02)
os.killpg(os.getpgrp(),signal.SIGKILL)
"""
        try:
            value, records = self.fake(program)
            self.assertIn(value, ("timeout", "cleanup"))
            self.assertTrue(records[0]["reaped"] and records[0]["fd_closed"])
            if value == "cleanup":
                self.assertEqual(records[0]["primary_error"], "timeout")
                self.assertEqual((records[0]["group_stage"], records[0]["group_errno"]), ("identity", "absent"))
            else:
                self.assertTrue(records[0]["drained"])
                self.assertEqual(records[0]["group_observation"], "signals-issued-unproven")
        finally:
            try:
                fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
            except OSError as exc:
                if exc.errno != errno.ENXIO:
                    raise
            else:
                try:
                    os.write(fd, b"cleanup")
                finally:
                    os.close(fd)
            self.assertEqual(ready.read_text(), "ready")
            while True:
                self.assertLess(time.monotonic(), started + 7, "fixture exit deadline")
                try:
                    fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
                except OSError as exc:
                    self.assertEqual(exc.errno, errno.ENXIO)
                    break
                os.close(fd)
                self.assertLess(time.monotonic(), started + 7, "fixture reader persisted")
                time.sleep(0.02)
        value, records = self.fake("import os,signal,time\nos.kill(os.getppid(),signal.SIGTERM)\ntime.sleep(30)\n")
        self.assertEqual(value, "cancelled")
        self.assertTrue(records[0]["cancelled"] and records[0]["reaped"])

    def test_term_output_and_wait_ownership_guard(self):
        value, records = self.fake("import os,signal,time\ndef term(*_):\n os.write(2,b'term-output')\n raise SystemExit(0)\nsignal.signal(signal.SIGTERM,term)\ntime.sleep(30)\n")
        self.assertEqual(value, "timeout")
        self.assertGreaterEqual(records[0]["bytes"][1], len(b"term-output"))
        self.assertTrue(records[0]["drained"])
        with patch.object(signal, "getsignal", return_value=signal.SIG_IGN):
            self.reject("cleanup", b.capture, ["never-spawn"], self.root, {},
                        time.monotonic() + 10, 5, [])

    def test_canonical_inventory_adoption_and_multidir_cleanup(self):
        owned = self.root / "tree"
        owned.mkdir()
        for top in reversed(b.TOPS):
            (owned / top).mkdir()
        (owned / "src/fixed").write_bytes(b"fixed")
        fixed = b.inventory(owned, b.TOPS)
        (owned / "module-cache/generated").write_bytes(b"cache")
        adopted = b.adoption(owned, fixed, time.monotonic() + 5)
        self.assertEqual(adopted, b.inventory(owned, list(reversed(b.TOPS))))
        (owned / "result/unexpected").write_bytes(b"bad")
        self.reject("cleanup", b.adoption, owned, adopted, time.monotonic() + 5)
        (owned / "result/unexpected").unlink()
        info = owned.stat()
        b.cleanup(owned, info.st_uid, info.st_ino, adopted)
        self.assertFalse(owned.exists())

    def test_sdk_alias_stream_hash_and_whole_deadline(self):
        developer = self.root / "developer"
        developer.mkdir()
        compiler = developer / "swiftc"
        target = developer / "swift-frontend"
        target.write_bytes(b"vendor-entry")
        compiler.symlink_to(target)
        sdk = developer / "MacOSX15.5.sdk"
        sdk.mkdir()
        alias = developer / "MacOSX.sdk"
        alias.symlink_to(sdk)
        def fake_run(argv):
            if "--find" in argv:
                return str(compiler)
            if "--show-sdk-path" in argv:
                return str(alias)
            self.assertEqual(argv[0], str(compiler))
            if "--version" in argv:
                return "Apple Swift version 6.1.2"
            return " ".join(b.REQUIRED)
        with patch.multiple(b, DEV=developer, SWIFT=compiler, SDK=sdk):
            info, found = b.identity(fake_run, b.BASE)
            self.assertEqual(info["size"], len(b"vendor-entry"))
            self.assertEqual((info["path"], info["hash_path"]), (str(compiler), str(target)))
            self.assertEqual(found, sdk)
            alias.unlink()
            alias.symlink_to(self.root)
            self.reject("identity", b.identity, fake_run, b.BASE)
            alias.unlink()
            sdk.rmdir()
            alias.mkdir()
            sdk.symlink_to(alias)
            _, found = b.identity(fake_run, b.BASE)
            self.assertEqual(found, sdk)
            self.assertNotEqual(found, alias)
            self.assertEqual(found.resolve(strict=True), alias)
            sdk.unlink()
            sdk.symlink_to(self.root)
            self.reject("identity", b.identity, fake_run, b.BASE)
        self.reject("timeout", b.entry_hash, target, time.monotonic() - 1)
        self.reject("timeout", b.sources, self.root, None, time.monotonic() - 1)
        value, records = self.fake("print('ok')\n", budget=4)
        self.assertEqual(value, "timeout")
        self.assertFalse(records[0]["reaped"])

    def test_signal_failure_does_not_skip_direct_child_reap(self):
        streams = []
        for _ in range(2):
            reader, writer = os.pipe()
            os.close(writer)
            streams.append(os.fdopen(reader, "rb"))
        proc = Mock(pid=123, returncode=None, stdout=streams[0], stderr=streams[1])
        proc.wait.side_effect = [b.subprocess.TimeoutExpired("fixture", 1), 0]
        records = self.records
        with patch.object(b.subprocess, "Popen", return_value=proc), \
             patch.object(b.os, "getpgid", return_value=123), \
             patch.object(b.os, "killpg", side_effect=PermissionError):
            self.reject("cleanup", b.capture, ["inert mock"], self.root, {},
                        time.monotonic() + 10, 5, records)
        self.assertEqual(proc.wait.call_count, 2)
        self.assertEqual(records[0]["primary_error"], "timeout")
        self.assertEqual((records[0]["group_stage"], records[0]["group_errno"]), ("term", "other"))
        self.assertTrue(records[0]["reaped"] and records[0]["fd_closed"])
        self.assertTrue(all(stream.closed for stream in streams))

    def test_driver_jobs_parser_and_grant(self):
        logical, canonical = "/qualified SDK", "/canonical SDK"
        expected = {"tool": "frontend", "target": "expected", "sdk": "qualified-logical",
                    "platform_version_present": True}
        prefix = '"/vendor tools/swift-frontend" -target arm64-apple-macosx15.0 -sdk "/qualified SDK" '
        for form in ("-platform_version macos 15.0 15.5", "-Wl,-platform_version,macos,15.0,15.5",
                     "-Xlinker -platform_version -Xlinker macos -Xlinker 15.0 -Xlinker 15.5"):
            self.assertEqual(b.driver_jobs("\n" + prefix + form + "\n", logical, canonical), [expected])
        for tool, flag in (("clang", "-isysroot"), ("ld", "-syslibroot")):
            jobs = b.driver_jobs(f'{tool} --target=other {flag} "{canonical}"', logical, canonical)
            self.assertEqual(jobs, [{"tool": tool, "target": "other", "sdk": "qualified-canonical",
                                     "platform_version_present": False}])
        jobs = b.driver_jobs("unknown --target arm64-apple-macosx15.0 -sdk secret-path -Xlinker harmless", logical, canonical)
        self.assertEqual(jobs[0], {"tool": "other", "target": "expected", "sdk": "other",
                                  "platform_version_present": False})
        self.assertNotIn("secret", json.dumps(jobs))
        self.assertEqual(b.driver_jobs("ld irrelevant-sdk-text", logical, canonical)[0]["sdk"], "absent")
        for path, expected in ((logical, "qualified-logical"), (canonical, "qualified-canonical")):
            self.assertEqual(b.driver_jobs(f'clang --sysroot "{path}"', logical, canonical), [{"tool": "clang",
                "target": "absent", "sdk": expected, "platform_version_present": False}])
        metadata = ("-target-sdk-version", "-target-sdk-name", "-target-variant-sdk-version")
        for extra in [f'{flag} {value}' for flag in metadata for value in ("15.5", '"15.5"')] + [
                '-target-sdk-version 15.5 -target-sdk-name macosx15.5 -target-variant-sdk-version 18.5']:
            plan = f'swift-frontend -target arm64-apple-macosx15.0 -sdk "{logical}" {extra}'
            self.assertEqual(b.driver_jobs(plan, logical, canonical), [{"tool": "frontend", "target": "expected",
                "sdk": "qualified-logical", "platform_version_present": False}])
        malformed = ("", "ld 'broken", "ld \0secret", "ld \ud800", "ld @secret", "ld -filelist secret",
            "ld -Xlinker", "ld -Xfrontend", 'ld -Xlinker ""', 'ld -Xfrontend ""',
            "ld -target", 'ld --target=""', "ld -sdk -next", "ld -sdk=x", "ld -targetx x",
            "ld --target=", "ld -isysroot=/secret", "ld -syslibrootx x", "ld -platform_version=x",
            "ld -target x --target x", "ld -target x --target=y", "ld -sdk x -isysroot x",
            "ld -sdk x -syslibroot y", "ld -platform_version macos 15", "ld -platform_version macos -x 15",
            "ld -Wl,-platform_version,macos,15", "ld -Wl,-platform_version,macos,15,15,extra",
            "ld -Wl,-platform_version,,15,15", "ld -Xlinker -platform_version -Xlinker macos",
            "ld -Xlinker -platform_version macos 15 15", "ld -Wl,-target,x", "ld -Xfrontend -sdk",
            "ld -Xlinker -sdk", "ld -Wp,-syslibroot,x", "ld -Wl,-platform_versionx,macos,15,15",
            "ld -platform_version macos 15 15 -Wl,-platform_version,macos,15,15",
            "\n".join(["ld"] * 9), "ld " + "x " * 512, "ld " + "x" * 4097,
            "ld " + "é" * 2049, "ld " + "x" * 65536)
        metadata_bad = tuple(f'swift-frontend {flag}{suffix}' for flag in metadata for suffix in
            ("", ' ""', " -sdk x", " @x", f" 15 {flag} 15", "x 15", "=15")) + tuple(
            f'{tool} {prefix}{flag}{suffix}' for flag in metadata for tool, prefix, suffix in
            (("swift-frontend", "-Xfrontend ", " 15"), ("swift-frontend", "-Wl,", ",15"),
             ("clang", "", " 15"), ("ld", "", " 15")))
        sysroot_bad = ("clang --sysroot", 'clang --sysroot ""', "clang --sysroot -sdk x", "clang --sysroot @x",
            "clang --sysroot=x", "clang --sysrootx x", "clang -Xlinker --sysroot x", "clang -Wl,--sysroot,x") + tuple(
            f'clang {first} x {second} x' for flag in ("--sysroot", "-sdk", "-isysroot", "-syslibroot")
            for first, second in (("--sysroot", flag), (flag, "--sysroot")))
        for text in malformed + metadata_bad + sysroot_bad:
            with self.subTest(case=text):
                self.reject("plan-format", b.driver_jobs, text, logical, canonical)
        for args in ((None, logical, canonical), ("ld", None, canonical), ("ld", logical, b"sdk")):
            self.reject("plan-format", b.driver_jobs, *args)
        self.assertEqual(len(b.driver_jobs("\n".join(["ld"] * 8), logical, canonical)), 8)
        self.assertEqual(b.driver_jobs("ld " + "x " * 511, logical, canonical)[0]["target"], "absent")
        self.assertEqual(b.driver_jobs("ld " + "é" * 2048, logical, canonical)[0]["sdk"], "absent")
        binding = self.manifest()
        bad_bindings = [(None, "source-mismatch"), ([], "source-mismatch")] + [
            (dict(binding, grant=grant, qualification=qualification, python_verified=True), "identity")
            for grant, qualification in (("one-driver-jobs-only", None), ("one-driver-jobs-only", "wrong"),
                ("one-compile-only", "sdk-driver-jobs-hosted19-v1"), (None, "sdk-driver-jobs-hosted19-v1"))]
        for invalid, code in bad_bindings:
            with patch.object(b, "capture") as capture, patch.object(b.Path, "mkdir") as mkdir:
                out = b.build(self.root, invalid)
            self.assertEqual((out["error"], out["cleanup"], out["commands"]), (code, "not-created", []))
            self.assertIsNone(out["driver_jobs"])
            capture.assert_not_called()
            mkdir.assert_not_called()
        binding.update(grant="one-driver-jobs-only", qualification="sdk-driver-jobs-hosted19-v1", python_verified=True)
        for mutate in (False, True):
            def fake_capture(argv, root, env, whole, budget, records, cancel):
                self.assertTrue(root.is_relative_to(self.root))
                records.append({"reaped": True, "drained": True, "fd_closed": True})
                if budget == 120:
                    self.assertEqual(argv[-1], "-driver-print-jobs")
                    if mutate:
                        (root / "src/Host.swift").write_bytes(b"changed fixed fixture")
                    return f'ld -sdk "{self.root}"'
                return {"-productVersion": b.BASE["os"], "-buildVersion": b.BASE["build"],
                        "-m": b.BASE["arch"], "-version": b.BASE["xcode"],
                        "--show-sdk-version": b.BASE["sdk_version"]}[argv[-1]]
            def owned_path(value):
                return self.root if value == "/private/tmp" else Path(value)
            with patch.object(b, "Path", side_effect=owned_path), \
                 patch.object(b, "identity", return_value=({"path": "inert compiler"}, self.root)), \
                 patch.object(b, "read_sdk_metadata", return_value={"sdkroot-qualified": True}), \
                 patch.object(b, "capture", side_effect=fake_capture) as capture, \
                 patch.object(b, "artifact") as artifact, patch.object(b.subprocess, "Popen") as spawn, \
                 patch.dict(os.environ, ImageOS=b.BASE["image_os"], ImageVersion=b.BASE["image_version"]):
                out = b.build(self.root, binding)
            self.assertEqual(capture.call_count, 6)
            artifact.assert_not_called()
            spawn.assert_not_called()
            self.assertEqual((out["phase"], out["artifact"], out["artifact_predicate"]), ("driver-jobs", None, "not-run"))
            self.assertFalse(out["candidate-executed"])
            self.assertEqual(tuple(out[key] for key in ("gui", "engine", "ne")), ("not-run",) * 3)
            owned = self.root / ("easynet-qb-build-" + out["run_token"])
            if mutate:
                self.assertEqual((out["result"], out["error"], out["cleanup"]), ("failed", "cleanup", "retained"))
                self.assertIsNone(out["driver_jobs"])
                self.assertEqual((owned / "src/Host.swift").read_bytes(), b"changed fixed fixture")
                info = owned.stat()
                b.cleanup(owned, info.st_uid, info.st_ino, b.inventory(owned, b.TOPS))
            else:
                self.assertEqual((out["result"], out["error"], out["cleanup"]), ("planned", "none", "removed"))
                self.assertEqual(out["driver_jobs"], [{"tool": "ld", "target": "absent", "sdk": "qualified-logical",
                                                       "platform_version_present": False}])
            self.assertFalse(owned.exists())

    def test_sdk_metadata_preflight(self):
        dev = self.root / "vendor"
        sdk = dev / "MacOSX15.5.sdk"
        sdk.mkdir(parents=True)
        path = sdk / "SDKSettings.json"
        valid = {"Version": "15.5", "CanonicalName": "macosx15.5",
                 "MaximumDeploymentTarget": "15", "VersionMap": {"macOS_iOSMac": {"15.5": "18.5"}}}
        def write(obj):
            path.write_bytes(json.dumps(obj).encode())
        with patch.object(b, "DEV", dev), patch.object(b, "SDK", sdk), \
             patch.object(b.subprocess, "Popen") as spawn:
            write(valid)
            observed = b.read_sdk_metadata(sdk)
            self.assertEqual(observed, {"sha256": b.digest(path.read_bytes()), "size": path.stat().st_size,
                "Version": "15.5.0", "MaximumDeploymentTarget": "15.0.0",
                "CanonicalName": "macosx15.5", "sdkroot-qualified": True})
            self.assertLess(len(json.dumps(observed)), 1024)
            expanded = dict(valid, Version="015.005.000", MaximumDeploymentTarget="65535.65535.65535",
                VersionMap={"macOS_iOSMac": {"0": "1.2.3"}, "iOSMac_macOS": {"18": "15"},
                            "iOs_example": {"1": "2"}}, unknown={"harmless": [1, 2]})
            write(expanded)
            self.assertEqual(b.read_sdk_metadata(sdk)["Version"], "15.5.0")
            nested = 0
            for _ in range(15):
                nested = [nested]
            write(dict(valid, extra=nested))
            self.assertTrue(b.read_sdk_metadata(sdk)["sdkroot-qualified"])
            write(dict(valid, extra=[0] * 4089))  # Seven schema members plus these elements = 4096.
            self.assertTrue(b.read_sdk_metadata(sdk)["sdkroot-qualified"])
            write(valid)
            path.write_bytes(path.read_bytes().ljust(256 * 1024, b" "))
            self.assertEqual(b.read_sdk_metadata(sdk)["size"], 256 * 1024)
            self.reject("sdk-metadata", b.read_sdk_metadata, Path("relative"))
            for bad in (Path("/"), dev / "absent", self.root, path):
                self.reject("sdk-metadata", b.read_sdk_metadata, bad)
            bad_objects = [[], None, {}]
            for name in ("Version", "CanonicalName", "MaximumDeploymentTarget", "VersionMap"):
                missing = dict(valid)
                del missing[name]
                bad_objects.append(missing)
                for value in (None, [], {}, 15, True):
                    bad_objects.append(dict(valid, **{name: value}))
            for name in ("Version", "MaximumDeploymentTarget"):
                for value in ("", "15.-1", "15.5.0.0", "15.5beta", "15.5 ", "65536", "1e1", "+15"):
                    bad_objects.append(dict(valid, **{name: value}))
            bad_objects.extend([dict(valid, Version="15.0"), dict(valid, MaximumDeploymentTarget="14.9"),
                dict(valid, CanonicalName="MacOSX15.5"), dict(valid, CanonicalName="macosx15.0")])
            for name in ("macOS_iOSMac", "iOSMac_macOS", "iOS_bad"):
                for value in (None, [], "bad", {}, {"15": 18}, {"bad": "18"}, {"15": "18.0.0.0"}):
                    maps = dict(valid["VersionMap"], **{name: value})
                    bad_objects.append(dict(valid, VersionMap=maps))
            bad_objects.extend([dict(valid, VersionMap={}), dict(valid, extra=[0] * 4096),
                dict(valid, extra={str(i): 0 for i in range(4096)})])
            nested = 0
            for _ in range(16):
                nested = [nested]
            bad_objects.append(dict(valid, extra=nested))
            for obj in bad_objects:
                with self.subTest(obj=obj):
                    write(obj)
                    self.reject("sdk-metadata", b.read_sdk_metadata, sdk)
            for raw in (b'{"Version":"15.5","Version":"15.5"}', b'{"x":NaN}', b'{"x":Infinity}',
                        b'{"x":1e999}', b'{"x":{"a":1,"a":2}}', b'\xff', b'{', b' ' * (256 * 1024 + 1)):
                path.write_bytes(raw)
                self.reject("sdk-metadata", b.read_sdk_metadata, sdk)
            path.unlink()
            self.reject("sdk-metadata", b.read_sdk_metadata, sdk)
            path.mkdir()
            self.reject("sdk-metadata", b.read_sdk_metadata, sdk)
            path.rmdir()
            outside = self.root / "outside.json"
            outside.write_text(json.dumps(valid))
            path.symlink_to(outside)
            self.reject("sdk-metadata", b.read_sdk_metadata, sdk)
            path.unlink()
            inside = sdk / "inside.json"
            inside.write_text(json.dumps(valid))
            path.symlink_to(inside)
            self.assertTrue(b.read_sdk_metadata(sdk)["sdkroot-qualified"])
            path.unlink()
            write(valid)
            with patch.object(b.os, "open", side_effect=PermissionError):
                self.reject("sdk-metadata", b.read_sdk_metadata, sdk)
            with patch.object(b.os, "open", side_effect=PermissionError):
                with self.assertRaises(b.Reject) as raised:
                    b.read_sdk_metadata(sdk)
            self.assertEqual(raised.exception.metadata_stage, "open")
            real_open = os.open
            def replace_with_fifo(target, flags):
                self.assertTrue(flags & os.O_NONBLOCK)
                path.unlink()
                os.mkfifo(path, 0o600)
                return real_open(target, flags)
            with patch.object(b.os, "open", side_effect=replace_with_fifo), \
                 patch.object(b.os, "fstat", wraps=os.fstat) as fstat:
                with self.assertRaises(b.Reject) as raised:
                    b.read_sdk_metadata(sdk)
            self.assertEqual((raised.exception.code, raised.exception.metadata_stage), ("sdk-metadata", "stability"))
            self.assertEqual(fstat.call_count, 1)  # Nonblocking open reaches the descriptor refusal.
            path.unlink()
            write(valid)
            for obj, expected_stage in ((dict(valid, Version="15.0"), "version"),
                    (dict(valid, CanonicalName="bad"), "canonical-name"),
                    (dict(valid, MaximumDeploymentTarget="14"), "maximum"),
                    (dict(valid, VersionMap={}), "map"), (dict(valid, extra=[0] * 4096), "limits")):
                write(obj)
                with self.assertRaises(b.Reject) as raised:
                    b.read_sdk_metadata(sdk)
                self.assertEqual(raised.exception.metadata_stage, expected_stage)
            path.write_bytes(b'{"x":NaN}')
            with self.assertRaises(b.Reject) as raised:
                b.read_sdk_metadata(sdk)
            self.assertEqual(raised.exception.metadata_stage, "json")
            with self.assertRaises(b.Reject) as raised:
                b.read_sdk_metadata(Path("relative"))
            self.assertEqual(raised.exception.metadata_stage, "path")
            write(valid)
            actual_fstat = os.fstat
            calls = 0
            def changed(fd):
                nonlocal calls
                calls += 1
                info = actual_fstat(fd)
                if calls == 2:
                    values = list(info)
                    values[6] += 1
                    return os.stat_result(values)
                return info
            with patch.object(b.os, "fstat", side_effect=changed):
                self.reject("sdk-metadata", b.read_sdk_metadata, sdk)
            self.reject("timeout", b.read_sdk_metadata, sdk, time.monotonic() - 1)
            spawn.assert_not_called()

    def test_sdkroot_conditional_compile(self):
        binding = self.manifest()
        executable, plist = self.binary()
        binary, plist_bytes = executable.read_bytes(), plist.read_bytes()
        inputs = b.sources(self.root, binding)
        inputs[f"{b.P}/Info.plist"] = plist_bytes
        binding.update(grant="one-compile-only", qualification="sdk-producer-hosted21-v1", python_verified=True)
        dev = self.root / "vendor"
        sdk = dev / "MacOSX15.5.sdk"
        sdk.mkdir(parents=True)
        settings = sdk / "SDKSettings.json"
        metadata = {"Version": "15.5", "CanonicalName": "macosx15.5", "MaximumDeploymentTarget": "15",
                    "VersionMap": {"macOS_iOSMac": {"15": "18"}}}
        def owned_path(value):
            return self.root if value == "/private/tmp" else Path(value)
        for grant, qualification in (("one-compile-only", None), ("one-compile-only", "wrong"),
                                     (None, "sdk-producer-hosted21-v1"),
                                     ("one-driver-jobs-only", "sdk-producer-hosted21-v1")):
            with patch.object(b, "capture") as capture, patch.object(b.Path, "mkdir") as mkdir:
                out = b.build(self.root, dict(binding, grant=grant, qualification=qualification))
            self.assertEqual((out["error"], out["cleanup"]), ("identity", "not-created"))
            capture.assert_not_called()
            mkdir.assert_not_called()
        for scenario in ("metadata-refused", "sdk15.0", "sdk15.5"):
            settings.write_text(json.dumps(dict(metadata, Version="15.0") if scenario == "metadata-refused" else metadata))
            compiles = []
            def fake_capture(argv, root, env, whole, budget, records, cancel):
                records.append({"reaped": True, "drained": True, "fd_closed": True})
                if budget == 120:
                    compiles.append(list(argv))
                    self.assertEqual(env["SDKROOT"], str(sdk))
                    expected = ["inert compiler", "-parse-as-library", "-emit-executable", "-swift-version", "6", "-Onone",
                        "-target", "arm64-apple-macosx15.0", "-sdk", str(sdk), "-module-cache-path",
                        str(root / "module-cache"), "-module-name", "EasyNetNativeLab", "-framework", "SwiftUI",
                        "-framework", "AppKit", "-framework", "Foundation", str(root / "src/Host.swift"),
                        "-o", str(root / "app/EasyNetNativeLab.app/Contents/MacOS/EasyNetNativeLab")]
                    self.assertEqual(argv, expected)
                    data = bytearray(binary)
                    if scenario == "sdk15.0":
                        struct.pack_into("<I", data, 32 + 72 + 24 + 16, 0xF0000)
                    Path(argv[-1]).write_bytes(data)
                    return ""
                self.assertNotIn("SDKROOT", env)
                return {"-productVersion": b.BASE["os"], "-buildVersion": b.BASE["build"],
                        "-m": b.BASE["arch"], "-version": b.BASE["xcode"],
                        "--show-sdk-version": b.BASE["sdk_version"]}[argv[-1]]
            with patch.object(b, "Path", side_effect=owned_path), patch.object(b, "DEV", dev), \
                 patch.object(b, "SDK", sdk), patch.object(b, "sources", return_value=inputs), \
                 patch.object(b, "identity", return_value=({"path": "inert compiler"}, sdk)), \
                 patch.object(b, "capture", side_effect=fake_capture) as capture, \
                 patch.object(b.subprocess, "Popen") as spawn, \
                 patch.dict(os.environ, ImageOS=b.BASE["image_os"], ImageVersion=b.BASE["image_version"], SDKROOT="hostile"):
                out = b.build(self.root, binding)
            spawn.assert_not_called()
            self.assertEqual(out["cleanup"], "removed")
            self.assertFalse((self.root / ("easynet-qb-build-" + out["run_token"])).exists())
            self.assertFalse(out["candidate-executed"])
            self.assertEqual((len(compiles), capture.call_count), (0, 5) if scenario == "metadata-refused" else (1, 6))
            if scenario == "metadata-refused":
                self.assertEqual((out["error"], out["sdk_metadata_stage"], out["sdk_metadata"]), ("sdk-metadata", "version", None))
            elif scenario == "sdk15.0":
                self.assertEqual((out["error"], out["artifact_predicate"]), ("artifact", "build-fields"))
                self.assertTrue(out["artifact_build_mismatches"]["sdk"])
            else:
                self.assertEqual((out["result"], out["error"], out["artifact_predicate"]), ("compiled", "none", "passed"))
                self.assertEqual(out["artifact_sdk_version"], {"major": 15, "minor": 5, "patch": 0})
                self.assertEqual(out["sdk_metadata_stage"], "qualified")
            self.assertNotIn("hostile", json.dumps(out))
            self.assertNotIn("VersionMap", json.dumps(out))

    def input_manifest(self):
        binding = self.manifest()
        executable, plist = self.binary()
        binary = executable.read_bytes()
        (self.root / f"{b.P}/Info.plist").write_bytes(plist.read_bytes())
        for name, value in (("Lifecycle.swift", b"inert lifecycle"),
                            ("Tests/LifecycleTests.swift", b"inert pure fixture".ljust(10000, b" "))):
            path = self.root / b.P / name
            path.write_bytes(value)
            path.chmod(0o644)
        for name in b.INPUT_FILES:
            path = self.root / name
            binding["sources"][name] = {"type": "regular", "mode": 0o644,
                "sha256": b.digest(path.read_bytes()), "size": path.stat().st_size}
        contract = self.root / b.INPUT_CONTRACT
        contract.write_bytes(b"accepted input fixture contract")
        contract.chmod(0o644)
        binding.update(grant=b.INPUT_PAIR[0], qualification=b.INPUT_PAIR[1], python_verified=True,
            input_contract=b.digest(contract.read_bytes()),
            manifest=b.digest(json.dumps(binding["sources"], sort_keys=True, separators=(",", ":")).encode()))
        return binding, binary

    def input_build(self, binding, binary, text=None, scenario="success", stderr=0):
        calls = []
        valid = {"schema": 1, "result": "passed", "tests": 39, "failed_case": None}
        text = json.dumps(valid) if text is None else text
        def owned_path(value):
            return self.root if value == "/private/tmp" else Path(value)
        def metadata(*_):
            if scenario == "sdk":
                raise b.Reject("sdk-metadata")
            return {"sdkroot-qualified": True}
        def fake_capture(argv, root, env, whole, budget, records, cancel):
            records.append({"reaped": True, "drained": True, "fd_closed": True, "bytes": [0, 0]})
            if budget == 120:
                calls.append(("compile", list(argv)))
                self.assertEqual(env["SDKROOT"], str(self.root))
                self.assertEqual((root / "src/Host.swift").read_bytes(),
                                 (self.root / b.P / "Tests/LifecycleTests.swift").read_bytes())
                self.assertEqual((root / "src/Lifecycle.swift").read_bytes(), b"inert lifecycle")
                self.assertEqual((root / "src/Host.swift").stat().st_mode & 0o777, 0o600)
                self.assertEqual((root / "src/Lifecycle.swift").stat().st_mode & 0o777, 0o600)
                expected = ["inert compiler", "-parse-as-library", "-emit-executable", "-swift-version", "6", "-Onone",
                    "-target", "arm64-apple-macosx15.0", "-sdk", str(self.root), "-module-cache-path",
                    str(root / "module-cache"), "-module-name", "EasyNetNativeLab", "-framework", "SwiftUI",
                    "-framework", "AppKit", "-framework", "Foundation", str(root / "src/Host.swift"),
                    str(root / "src/Lifecycle.swift"), "-o",
                    str(root / "app/EasyNetNativeLab.app/Contents/MacOS/EasyNetNativeLab")]
                self.assertEqual(argv, expected)
                Path(argv[-1]).write_bytes(b"bad artifact" if scenario == "artifact" else binary)
                return ""
            if len(argv) == 1:
                calls.append(("pure", list(argv)))
                self.assertEqual(budget, 14)
                self.assertEqual(env["SDKROOT"], str(self.root))
                self.assertEqual(argv, [str(root / "app/EasyNetNativeLab.app/Contents/MacOS/EasyNetNativeLab")])
                records[-1]["bytes"] = [len(text.encode()), stderr]
                if scenario in ("nonzero", "timeout", "overflow", "spawn", "cancelled"):
                    raise b.Reject("tool-unavailable" if scenario == "nonzero" else scenario)
                if scenario == "cleanup":
                    (root / "src/Host.swift").write_bytes(b"changed staged fixture")
                return text
            self.assertNotIn("SDKROOT", env)
            return {"-productVersion": b.BASE["os"], "-buildVersion": b.BASE["build"],
                "-m": b.BASE["arch"], "-version": b.BASE["xcode"],
                "--show-sdk-version": b.BASE["sdk_version"]}[argv[-1]]
        with patch.object(b, "Path", side_effect=owned_path), \
             patch.object(b, "identity", return_value=({"path": "inert compiler"}, self.root)), \
             patch.object(b, "read_sdk_metadata", side_effect=metadata), \
             patch.object(b, "capture", side_effect=fake_capture) as capture, \
             patch.object(b.subprocess, "Popen") as spawn, \
             patch.dict(os.environ, ImageOS=b.BASE["image_os"], ImageVersion=b.BASE["image_version"], SDKROOT="hostile"):
            out = b.build(self.root, binding)
        spawn.assert_not_called()
        self.assertFalse(out["candidate-executed"])
        self.assertEqual(tuple(out[key] for key in ("gui", "engine", "ne")), ("not-run",) * 3)
        self.assertNotIn("hostile", json.dumps(out))
        self.assertLess(len(json.dumps(out).encode()), 16384)
        return out, calls, capture.call_count

    def test_input_grants_sources_and_preflight(self):
        binding, binary = self.input_manifest()
        self.assertEqual(set(b.sources(self.root, binding)), set(b.INPUT_FILES))
        for grant, qualification in ((b.INPUT_PAIR[0], None), (None, b.INPUT_PAIR[1]),
                ("one-compile-only", b.INPUT_PAIR[1]), (b.INPUT_PAIR[0], "sdk-producer-hosted21-v1")):
            with patch.object(b, "capture") as capture, patch.object(b.Path, "mkdir") as mkdir:
                out = b.build(self.root, dict(binding, grant=grant, qualification=qualification))
            self.assertEqual((out["error"], out["cleanup"]), ("identity", "not-created"))
            capture.assert_not_called()
            mkdir.assert_not_called()
        for bad in (dict(binding, input_contract="0" * 64),
                    dict(binding, grant="one-compile-only", qualification="sdk-producer-hosted21-v1"),
                    dict(binding, sources={k: v for k, v in binding["sources"].items() if k in b.FILES})):
            out, calls, count = self.input_build(bad, binary)
            self.assertEqual((out["error"], out["cleanup"], calls, count), ("source-mismatch", "not-created", [], 0))
        path = self.root / b.P / "Lifecycle.swift"
        path.write_bytes(b"changed source")
        out, calls, count = self.input_build(binding, binary)
        self.assertEqual((out["error"], calls, count), ("source-mismatch", [], 0))
        binding, binary = self.input_manifest()
        out, calls, count = self.input_build(binding, binary, scenario="sdk")
        self.assertEqual((out["error"], out["cleanup"], calls, count), ("sdk-metadata", "removed", [], 5))

    def test_input_exact_compile_and_pure_success(self):
        binding, binary = self.input_manifest()
        out, calls, count = self.input_build(binding, binary)
        self.assertEqual((out["phase"], out["result"], out["error"], out["cleanup"]),
                         ("fixture-compile-test", "tested", "none", "removed"))
        self.assertEqual(([name for name, _ in calls], count), (["compile", "pure"], 7))
        self.assertTrue(out["pure-test-executed"])
        self.assertEqual(out["pure_test"], {"schema": 1, "result": "passed", "tests": 39, "failed_case": None})
        self.assertEqual(out["artifact_predicate"], "passed")
        self.assertFalse((self.root / ("easynet-qb-build-" + out["run_token"])).exists())
        overflow = dict(out, sources={"large": "x" * 20000})
        with contextlib.redirect_stdout(io.StringIO()) as stream:
            b.emit(overflow)
        emitted = json.loads(stream.getvalue())
        self.assertEqual((emitted["phase"], emitted["pure_test"], emitted["pure-test-executed"], emitted["error"]),
                         ("fixture-compile-test", None, True, "overflow"))
        self.assertLess(len(stream.getvalue().encode()), 16384)

    def test_input_records_artifacts_and_cleanup_refusals(self):
        binding, binary = self.input_manifest()
        valid = {"schema": 1, "result": "passed", "tests": 39, "failed_case": None}
        records = ["", "[]", "{}", "null", "{", json.dumps(valid) + "{}",
            '{"schema":1,"schema":1,"result":"passed","tests":39,"failed_case":null}',
            json.dumps(valid).replace("null", "NaN"), json.dumps(valid).replace("null", "1e999"),
            " " * 1025, json.dumps(dict(valid, extra=True))]
        records += [json.dumps(dict(valid, **changes)) for changes in
            ({"schema": True}, {"tests": True}, {"tests": 38}, {"tests": 40}, {"tests": -1},
             {"result": "unknown"}, {"failed_case": "parse"}, {"result": "failed", "failed_case": "unknown"})]
        for text in records:
            with self.subTest(text=text[:80]):
                out, calls, count = self.input_build(binding, binary, text)
                self.assertEqual((out["error"], out["cleanup"], out["pure_test"]), ("pure-test", "removed", None))
                self.assertTrue(out["pure-test-executed"])
                self.assertEqual(([name for name, _ in calls], count), (["compile", "pure"], 7))
        failure = dict(valid, result="failed", tests=0, failed_case="parse")
        out, _, _ = self.input_build(binding, binary, json.dumps(failure))
        self.assertEqual((out["error"], out["pure_test"]), ("pure-test", failure))
        for scenario in ("artifact", "nonzero", "timeout", "overflow", "spawn", "cancelled", "cleanup", "success"):
            out, calls, count = self.input_build(binding, binary, scenario=scenario, stderr=1 if scenario == "success" else 0)
            expected = "pure-test" if scenario in ("success", "nonzero") else scenario
            self.assertEqual(out["error"], expected)
            self.assertEqual(([name for name, _ in calls], count),
                             (["compile"], 6) if scenario == "artifact" else (["compile", "pure"], 7))
            self.assertEqual(out["cleanup"], "retained" if scenario == "cleanup" else "removed")
            self.assertEqual(out["pure-test-executed"], scenario in ("success", "cleanup"))
            if scenario == "cleanup":
                self.assertEqual(out["primary-error"], "cleanup")

    def test_missing_binding_is_finite_and_no_build(self):
        with patch.object(b, "build", side_effect=AssertionError("build must not run")):
            with contextlib.redirect_stdout(io.StringIO()) as stream:
                b.main()
        output = json.loads(stream.getvalue())
        self.assertEqual(output["result"], "rejected")
        self.assertFalse(output["candidate-executed"])
        self.assertLess(len(stream.getvalue()), 16384)

class GuardianBuildTests(unittest.TestCase):
    """All native/tool interactions below are injected, never real target operations."""
    def reject(self, code, call, *args):
        with self.assertRaises(b.Reject) as raised:
            call(*args)
        self.assertEqual(raised.exception.code, code)

    def test_hosted_stage_eligibility_closed(self):
        cases, _, _, _, _ = self.fixture_input_data()
        names = [c["name"] for c in cases if not c["engine"]]
        profiles = {"profiles/probe-"+n+".sb": "a"*64 for n in names}
        profiles.update({"profiles/"+n+".sb": "b"*64 for n in ("guardian", "host", "engine", "echo")})
        accepted = dict(schema=1, stage="controls", sourceManifest="a"*64, targetSha256="b"*64,
                        toolSha256="c"*64, symbolSha256="d"*64, profiles=profiles,
                        matrixSha256=b.GUARDIAN_MATRIX_SHA, schedule=b.GUARDIAN_SCHEDULE, names=names,
                        receiptSha256=None, reviewSha256=None, extract=None)
        call = b.guardian_stage_eligibility; clone = lambda v: json.loads(json.dumps(v))
        with patch.object(b, "streaming_digest", side_effect=AssertionError("archive accessed")), patch.object(b, "regular", side_effect=AssertionError("source accessed")):
            self.assertEqual(call({"hosted_stage": clone(accepted)}, None, accepted), "controls")
            for binding in ({}, {"scope": "candidate-source-only"}, {"hosted_stage": None}):
                self.reject("producer-blocked", call, binding, None, accepted)
            for key, bad in (("stage", "SOURCE"), ("stage", "unknown"), ("stage", True), ("schema", True),
                             ("sourceManifest", "A"*64), ("targetSha256", "e"*64), ("toolSha256", True),
                             ("matrixSha256", "f"*64), ("schedule", None), ("profiles", {}),
                             ("names", names[:-1]), ("names", list(reversed(names))), ("names", [True]+names[1:]),
                             ("receiptSha256", "e"*64), ("reviewSha256", "f"*64), ("extract", {})):
                self.reject("producer-blocked", call, {"hosted_stage": dict(accepted, **{key: bad})}, None, accepted)
            for changed in (dict(accepted, extra=1), {k:v for k,v in accepted.items() if k != "stage"}):
                self.reject("producer-blocked", call, {"hosted_stage": changed}, None, accepted)
            self.reject("producer-blocked", call, {"hosted_stage": accepted}, {}, accepted)
            self.reject("producer-blocked", call, {"hosted_stage": accepted}, None, dict(accepted, extra=1))
            for bad_names in ([names[0]]*52, ["x"*65]+names[1:], ["é"]+names[1:]):
                changed = dict(accepted, names=bad_names)
                self.reject("producer-blocked", call, {"hosted_stage": changed}, None, clone(changed))
            changed = clone(accepted); changed["profiles"][next(iter(profiles))] = True
            self.reject("producer-blocked", call, {"hosted_stage": changed}, None, clone(changed))
            changed = clone(accepted); sha = changed["profiles"].pop(next(iter(profiles)))
            changed["profiles"]["profiles/probe-foreign.sb"] = sha
            self.reject("producer-blocked", call, {"hosted_stage": changed}, None, clone(changed))

    def test_hosted_stage_receipt_independent(self):
        cases, _, _, _, _ = self.fixture_input_data(); names = [c["name"] for c in cases if not c["engine"]]
        profiles = {"profiles/probe-"+n+".sb": "a"*64 for n in names}
        profiles.update({"profiles/"+n+".sb": "b"*64 for n in ("guardian", "host", "engine", "echo")})
        receipt = dict(schema=1, stage="controls", sourceManifest="a"*64, targetSha256="b"*64,
                       toolSha256="c"*64, symbolSha256="d"*64, profiles=profiles,
                       matrixSha256=b.GUARDIAN_MATRIX_SHA, schedule=b.GUARDIAN_SCHEDULE, names=names,
                       epochCount=52, reportSha256="e"*64, cleanup="removed")
        hashed = lambda v: b.digest(json.dumps(v, sort_keys=True, separators=(",", ":")).encode("ascii"))
        extract = dict(archiveSize=b.ARCHIVE_SIZE, archiveSha256=b.ARCHIVE_SHA, binarySize=b.ENGINE_SIZE,
                       binarySha256=b.ENGINE_SHA, memberManifestSha256=hashed(b.MEMBERS), remaining=1)
        accepted = {k:v for k,v in receipt.items() if k not in ("epochCount", "reportSha256", "cleanup")}
        accepted.update(stage="engine", receiptSha256=hashed(receipt), reviewSha256="f"*64, extract=extract)
        clone = lambda v: json.loads(json.dumps(v)); call = b.guardian_stage_eligibility
        with patch.object(b, "streaming_digest", side_effect=AssertionError("archive accessed")), patch.object(b, "regular", side_effect=AssertionError("source accessed")):
            self.assertEqual(call({"hosted_stage": clone(accepted)}, clone(receipt), accepted), "engine")
            for bad in (None, {}, dict(receipt, extra=1), {k:v for k,v in receipt.items() if k != "cleanup"}):
                self.reject("producer-blocked", call, {"hosted_stage": accepted}, bad, accepted)
            for key, bad in (("schema", True), ("stage", "engine"), ("epochCount", True), ("epochCount", 51),
                             ("cleanup", "pending"), ("reportSha256", True), ("reportSha256", "A"*64),
                             ("targetSha256", "e"*64), ("profiles", {}), ("names", list(reversed(names)))):
                changed = dict(receipt, **{key: bad})
                self.reject("producer-blocked", call, {"hosted_stage": accepted}, changed, accepted)
            for key, bad in (("receiptSha256", "0"*64), ("reviewSha256", None), ("reviewSha256", "0"*64), ("extract", None)):
                self.reject("producer-blocked", call, {"hosted_stage": dict(accepted, **{key: bad})}, receipt, accepted)
            for key, bad in (("archiveSize", True), ("binarySize", 1), ("remaining", True), ("remaining", 0),
                             ("archiveSha256", "0"*64), ("binarySha256", "0"*64), ("memberManifestSha256", "0"*64)):
                changed = dict(accepted, extract=dict(extract, **{key: bad}))
                self.reject("producer-blocked", call, {"hosted_stage": changed}, receipt, clone(changed))
            for grant in (dict(extract, extra=1), {k:v for k,v in extract.items() if k != "remaining"}):
                changed = dict(accepted, extract=grant)
                self.reject("producer-blocked", call, {"hosted_stage": changed}, receipt, clone(changed))
            self.reject("producer-blocked", call, {"hosted_stage": accepted}, receipt, None)

    def test_guardian_closed_pair_and_source_grant_refusal(self):
        self.assertEqual(b.GUARDIAN_PAIR, ("one-guardian-control-suite", "native-guardian-hosted-v1"))
        for grant, qualification in [(b.GUARDIAN_PAIR[0], "wrong"), ("wrong", b.GUARDIAN_PAIR[1])]:
            out = b.build_owned(Path("/nonexistent-owned-fixture"), {"grant": grant, "qualification": qualification}, Mock(cancelled=False))
            self.assertEqual(out["error"], "identity")
            self.assertEqual(out["commands"], [])
        self.reject("source-mismatch", b.guardian_sources, Path("/nonexistent-owned-fixture"),
                    {"schema": 1, "status": "frozen", "scope": "candidate-source-only", "guest_remaining": 0}, float("inf"))

    def fixture_input_data(self):
        matrix = (
            'C010,owned-read,read-owned;C010,baseline-decoy-read,baseline-read;C020,owned-write,write-owned;C020,outside-read-denied,read-outside;C020,outside-write-denied,write-outside;C020,baseline-decoy-write,baseline-write;C030,owned-listen,listen-owned;C030,owned-connect,@owned;C030,baseline-sentinel,baseline-connect;C040,runtime-read-exception,read-runtime;'
            'C050,wrong-port-denied,@wrong-port;C050,wrong-ip-denied,@wrong-ip;C060,ipv6-denied,@ipv6;C060,domain-denied,@domain;C070,udp-denied,@udp;C070,dns-denied,@dns;C080,extra-listener-denied,listen-wrong-port;C080,extra-connection-denied,@extra;C090,inherited-read-denied,inherited-read;C090,inherited-write-denied,inherited-write;'
            'C090,inherited-network-denied,inherited-network;C100,injected-fd-closed,injected-fd;C110,extra-exec-denied,extra-exec;C110,profile-replacement-denied,replace-profile;C120,fork-denied,fork;C120,double-fork-denied,double-fork;C120,setsid-denied,setsid;C120,setpgid-denied,setpgid;C130,wrong-tool~,wrong-tool;C130,wrong-platform~,wrong-platform;'
            'C130,wrong-profile~,wrong-profile;C130,wrong-engine-hash~,wrong-engine;C140,symlink~,symlink;C140,root-replacement~,root-replacement;C150,invalid-control~,invalid-control;C150,stale-generation~,stale-generation;C160,environment-injection~,environment;C160,argv-injection~,argv;C171,@stop-cycle-1,cycle;C171,@stop-cycle-2,cycle;'
            'C171,@stop-cycle-3,cycle;C181,duplicate-@one-engine,duplicate;C191,engine-crash-restart,crash-restart;C191,explicit-restart-old-reaped,restart;C201,stale-ready-ignored,stale-ready;C211,cancel-before-spawn,cancel-before;C211,cancel-during-readiness,cancel-ready;C221,malformed-config~,bad-config;C221,occupied-port~,occupied;C230,silent-child-deadline,silence;'
            'C230,absolute-deadline,deadline;C230,flood-count-and-drain,flood;C240,term-ignore-kill-drain,ignore-term;C251,host-normal-eof,host-eof;C251,host-forced-crash,host-crash;C251,window-close-surrogate,window-close;C261,supervisor-lease-eof,lease-eof;C261,supervisor-forced-death,supervisor-death;C271,guardian-kill-os-orphan,guardian-kill;C281,harness-cancel,;'
            'C290,early-guardian-exit-held,early-guardian;C290,early-engine-exit-held,early-engine;C300,birth-mismatch-no-signal,birth-mismatch;C300,unrelated-pid-no-signal,unrelated;C310,signal-error-finite,signal-error;C310,wait-error-finite,wait-error;C310,drain-error-finite,drain-error;C320,source-limit~,source-limit;C320,report-limit~,report-limit;C320,manifest-limit~,manifest-limit;'
)
        matrix = matrix.replace("@", "connect-").replace("~", "-refused").replace("!", "-baseline")
        cases = [dict(row=r[:3], name=n, action=a or n, engine=r[3] == "1") for r, n, a in (v.split(",") for v in matrix.rstrip(";").split(";"))]
        ctx = b.guardian_case_contexts(cases, "a" * 32)[0]
        fixture = dict(version=1, socks_port=1080, echo_port=1081, nonce=ctx["generations"][0]["nonce"])
        raw = (json.dumps(fixture, sort_keys=True, separators=(",", ":")) + "\n").encode()
        chain = [dict(path=p, dev=1, inode=i, uid=u, mode=stat.S_IFDIR | 0o700) for p, i, u in (("/", 1, 0), ("/owned", 2, 7), ("/owned/config", 3, 7))]
        entry = dict(path="config/fixture.json", type="regular", uid=7, mode=stat.S_IFREG | 0o600, inode=4, dev=1, size=len(raw), sha256=b.digest(raw), ancestors=chain)
        return cases, ctx, fixture, [entry], raw

    def test_guardian_case_contexts_pure(self):
        cases, ctx, _, _, _ = self.fixture_input_data()
        contexts_for = b.guardian_case_contexts; eq = self.assertEqual; reject = self.reject
        contexts = contexts_for(cases, "a" * 32); eq(contexts, contexts_for(cases, "a" * 32))
        eq(len({c["caseToken"] for c in contexts}), 70)
        eq(len({g["nonce"] for c in contexts for g in c["generations"]}), 210)
        guard = b.guardian_fixture_replay_guard; ledger = []
        for i in range(70):
            for g in (1, 2, 3):
                current = contexts_for(cases, "a" * 32, ledger)[i]
                nonce = guard(current, cases, i, g, ledger)
                eq(nonce, current["generations"][g-1]["nonce"])
                reject("invalid_fixture", guard, current, cases, i, g, ledger)
        eq(len(ledger), 210)
        for changed in ({**ctx, "schema": True}, {**ctx, "extra": 1}, {**ctx, "caseIndex": True}):
            reject("invalid_fixture", guard, changed, cases, 0, 1, [])
        for index, g in ((True, 1), (0, True), (1, 1), (0, 2), (0, 4)):
            reject("invalid_fixture", guard, ctx, cases, index, g, [])

    def test_guardian_fixture_plans_pure(self):
        eq = self.assertEqual; reject = self.reject
        cases, ctx, fixture, facts, raw = self.fixture_input_data()
        render = b.guardian_fixture_slots; slots = render(ctx, cases, fixture, facts, facts, 7)["slots"]
        eq([s["path"] for s in slots], ["config/fixture.json", "config/case.json"])
        for slot, value in zip(slots, (fixture, ctx)):
            rendered = (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()
            eq((slot["bytes"], slot["sha256"], slot["size"], slot["mode"], slot["afterIdentity"]), (rendered.hex(), b.digest(rendered), len(rendered), 0o600, None))
        for fault in (None, "create", "write", "fsync", "close", "restore"):
            ledger = []; plan = b.guardian_fixture_epoch(ctx, cases, 0, 1, ledger, fixture, facts, facts, 7, fault, True)
            eq(ledger, [fixture["nonce"]]); self.assertTrue(plan["blocked"])
            restore = b.guardian_fixture_restore(plan, raw, cases, facts, facts, 7)
            for value in (plan, restore):
                eq(value["disposition"], "planned-only")
                for key in ("producerQualified", "runtimeEligible"): self.assertIs(value[key], False)
            self.assertIsNone(restore["afterIdentity"]); eq(restore["baselineBytes"], raw.hex())
        for path in ("module-cache/unknown.pcm", "profiles/unknown.sb", "probe.txt", "/escape", "../escape"):
            reject("cleanup", render, ctx, cases, fixture, facts, facts + [{**facts[0], "path": path}], 7)
        changed = json.loads(json.dumps(facts)); changed[0]["ancestors"][-1]["inode"] = True
        reject("cleanup", render, ctx, cases, fixture, changed, changed, 7)
        wrong = json.loads(json.dumps(facts)); wrong[0]["ancestors"][-1]["path"] = "/owned/other"
        reject("cleanup", render, ctx, cases, fixture, wrong, wrong, 7)
        reject("invalid_fixture", render, ctx, cases, fixture, facts, facts, True)

    def test_guardian_matrix_exact_names_and_rows(self):
        source = (Path(__file__).parents[1] / "Guardian.swift").read_text()
        cases = b.expanded_guardian_cases(source)
        self.assertEqual(len(cases), 70)
        self.assertEqual(sum(case["engine"] for case in cases), 18)
        self.assertEqual({case["row"] for case in cases}, {f"C{i:02d}" for i in range(1, 33)})
        for removed in (source.replace('.init(row:"C32",name:"manifest-limit-refused",action:"manifest-limit",engine:false)', ''),
                        source.replace('name:"owned-write"', 'name:"owned-read"')):
            if 'manifest-limit-refused' not in removed:
                self.assertEqual(len(b.expanded_guardian_cases(removed)), 69)
            else:
                self.reject("source-mismatch", b.expanded_guardian_cases, removed)

    def tool(self):
        return {"identityMode": "trusted-vendor-bootstrap", "path": "/usr/bin/sandbox-exec", "requirement": "anchor apple",
                "identifier": "com.apple.sandbox-exec", "cdhash": "ab" * 20, "sha256": "cd" * 32,
                "flags": 1, "platformIdentifier": None,
                "identity": {"uid": 0, "mode": stat.S_IFREG | 0o755, "size": 16384, "dev": 1, "ino": 2,
                             "mtime": 1, "nanos": 0, "ctime": 1, "cnanos": 0}}

    def test_guardian_bootstrap_metadata_refuses_forgery(self):
        self.assertEqual(b.sandbox_tool_metadata(self.tool())["requirement"], "anchor apple")
        for key, value in [("identityMode", "pre-pinned"), ("path", "/tmp/sandbox-exec"), ("requirement", "anchor apple generic"),
                           ("identifier", "a" * 129), ("cdhash", "g" * 40), ("flags", True), ("platformIdentifier", -1)]:
            item = self.tool(); item[key] = value
            self.reject("identity", b.sandbox_tool_metadata, item)
        for key, value in [("uid", 1), ("mode", stat.S_IFREG | 0o777), ("size", 8 * 1024 * 1024 + 1)]:
            item = self.tool(); item["identity"][key] = value
            self.reject("identity", b.sandbox_tool_metadata, item)

    def test_guardian_exact_engine_exception_is_named(self):
        with patch.object(b, "streaming_digest", return_value=b.ENGINE_SHA) as reader:
            self.assertEqual(b.engine_digest(Path("/private/tmp/owned/bin/sing-box"), 9), b.ENGINE_SHA)
            reader.assert_called_once_with(Path("/private/tmp/owned/bin/sing-box"), 83818578, 9, 83818578)
        self.reject("identity", b.engine_digest, Path("/private/tmp/owned/bin/other"), 9)
        with patch.object(b, "streaming_digest", return_value="0" * 64):
            self.reject("identity", b.engine_digest, Path("/private/tmp/owned/bin/sing-box"), 9)

    def test_guardian_streaming_identity_deadline_and_oversize(self):
        before = Mock(st_mode=stat.S_IFREG | 0o600, st_size=4)
        path = Mock()
        path.absolute.return_value = path; path.parents = []; path.is_symlink.return_value = False; path.lstat.return_value = before
        with patch.object(b, "Path", return_value=path), patch.object(b.os, "open", return_value=17), patch.object(b.os, "close") as closed, \
             patch.object(b.os, "fstat", return_value=before), patch.object(b.os, "read", side_effect=[b"abcd", b""]):
            self.assertEqual(b.streaming_digest("owned", 4, time.monotonic() + 1, 4), b.digest(b"abcd"))
            closed.assert_called_once_with(17)
        self.reject("timeout", b.streaming_digest, "not-read", 4, 0, 4)

    def test_guardian_extraction_requires_independent_controls_grant(self):
        archive = Path("/private/tmp/owned/archive.tar.gz"); root = Path("/private/tmp/easynet-qb-guardian-" + "a" * 32)
        for grant in ({}, {"engine_extract": "after-all-controls-passed", "controls_passed": False, "extract_remaining": 1},
                      {"engine_extract": "after-all-controls-passed", "controls_passed": True, "extract_remaining": 0}):
            with patch.object(b, "streaming_digest", side_effect=AssertionError("must refuse before archive read")):
                self.reject("identity", b.extract_guardian_engine, archive, root, time.monotonic() + 1, grant)
        grant = {"engine_extract": "after-all-controls-passed", "controls_passed": True, "extract_remaining": 1}
        with patch.object(b, "streaming_digest", return_value="0" * 64), patch.object(b.os, "open", side_effect=AssertionError("must not open")):
            self.reject("identity", b.extract_guardian_engine, archive, root, time.monotonic() + 1, grant)

    def test_guardian_report_refuses_boolean_only_and_stale(self):
        case = {"row": "C01", "name": "owned-read"}; token = "a" * 32; names = [case["name"]]
        capture = {"bytes": [1, 0], "drained": True, "reaped": True, "fd_closed": True}
        report = {"schema": 1, "result": "passed", "tool": self.tool(), "cases": [{"schema": 1, **case, "run": token,
                  "generation": 1, "result": "passed", "error": "none", "drained": True, "fdClosed": True, "portsReusable": True,
                  "reapOwner": "unproved", "births": [], "fds": [], "bytes": [0, 0]}], "expandedCases": names, "error": "none",
                  "gaps": [], "externalEffects": "trusted-vendor-not-denied"}
        self.reject("identity", b.guardian_record, json.dumps(report), case, token, capture, names)
        report["cases"][0]["run"] = "b" * 32
        self.reject("identity", b.guardian_record, json.dumps(report), case, token, capture, names)
        text = json.dumps(report).replace('"schema": 1,', '"schema": 1,"schema": 1,', 1)
        self.reject("identity", b.guardian_record, text, case, token, capture, names)

    def c26_transcript(self):
        roles = {"S": (111,101,111), "G": (112,111,112), "E": (113,112,112), "H": (114,111,111), "echo": (115,111,111)}
        owners = {r: dict(birth=dict(pid=p,parent=parent,uid=7,group=group,session=111,seconds=2,micros=0,status=0),
                         wait=None,closed=False,absence=False,observations=[],state="registered") for r,(p,parent,group) in roles.items()}
        registration = dict(v=1,run="a"*32,generation=1,kind="registered",owners=owners)
        ready = json.loads(json.dumps(registration)); ready["owners"]["E"]["state"] = "ready"
        terminal = json.loads(json.dumps(registration)); terminal["kind"] = "terminal"
        for owner in terminal["owners"].values(): owner["state"] = "terminal"
        e = terminal["owners"]["E"]; e.update(wait=0,closed=True,observations=[dict(kind="direct_reap",pid=113,status=0,drained=True,bytes=[1,2],close_results=[dict(fd=fd,rc=0) for fd in (7,8,9,10)])])
        for role in ("H","echo"):
            o = terminal["owners"][role]; o.update(closed=True,absence=True,observations=[dict(kind="absence",at_ms=t,pid=o["birth"]["pid"],pidinfo_rc=0,pidinfo_errno=errno.ESRCH,pgid_rc=-1,pgid_errno=errno.ESRCH) for t in (100,110)])
        return registration, ready, terminal

    def test_c26_codec_canonical_and_typed_observations(self):
        registration, ready, terminal = self.c26_transcript()
        for value in (registration, ready, terminal):
            raw = b.c26_encode(value); self.assertEqual(b.c26_frame(raw,"a"*32,1,111,101,7),value)
        bad = [b.c26_encode(registration).replace(b'"v":1',b'"v":true'), b.c26_encode(registration).replace(b'"v":1',b'"v":1.0'),
               b.c26_encode(registration).replace(b'"v":1',b'"v":1e0'), b.c26_encode(registration).replace(b'"v":1',b'"v":1,"v":1'),
               b.c26_encode(registration).replace(b'"v":1',b'"v":1,"extra":0'), b.c26_encode(registration).replace(b'"S":',b'"\\u0053":'),
               b.c26_encode(registration)[:-1], b.c26_encode(registration)+b"\n", b" "*4097, b'{"v":1}\n']
        for raw in bad: self.reject("reap_unproved", b.c26_frame, raw,"a"*32,1,111,101,7)
        for role, field, value in (("S","session",112),("G","group",111),("H","parent",101),("echo","pid",114),("E","seconds",0),("E","micros",1000000),("G","uid",True)):
            changed = json.loads(json.dumps(registration)); changed["owners"][role]["birth"][field] = value
            self.reject("reap_unproved", b.c26_frame, b.c26_encode(changed),"a"*32,1,111,101,7)
        for role, field, value in (("E","wait",1),("E","closed",False),("G","closed",True),("H","absence",False)):
            changed = json.loads(json.dumps(terminal)); changed["owners"][role][field] = value
            self.reject("reap_unproved", b.c26_frame, b.c26_encode(changed),"a"*32,1,111,101,7)
        for field, value in (("pidinfo_rc",1),("pidinfo_errno",errno.EPERM),("pgid_rc",114),("at_ms",105),("pid",999)):
            changed = json.loads(json.dumps(terminal)); changed["owners"]["H"]["observations"][1][field] = value
            self.reject("reap_unproved", b.c26_frame, b.c26_encode(changed),"a"*32,1,111,101,7)
        for field, value in (("drained",False),("bytes",[65537,0]),("status",1),("close_results",[])):
            changed = json.loads(json.dumps(terminal)); changed["owners"]["E"]["observations"][0][field] = value
            self.reject("reap_unproved", b.c26_frame, b.c26_encode(changed),"a"*32,1,111,101,7)
        self.assertEqual(b.digest(b.c26_encode(registration)), "c0708677502d067ae852d5f38f412da7480bfa75c2404bea378201d69a88834e")

    def test_c26_ack_partial_write_ready_and_no_orphan_signals(self):
        registration, ready, terminal = self.c26_transcript()
        with patch.object(b.os,"pipe",side_effect=[(20,21),(22,23),(24,25)]), patch.object(b.os,"set_blocking"), patch.object(b.os,"close"), \
             patch.object(b.os,"getpid",return_value=101), patch.object(b.os,"getuid",return_value=7), \
             patch.object(b.os,"getpgid",return_value=111), patch.object(b.os,"getsid",return_value=111), \
             patch.object(b.signal,"getsignal",return_value=signal.SIG_DFL), patch.object(b.os,"kill") as kill, patch.object(b.os,"killpg") as group, \
             patch.object(b.os,"write",side_effect=[InterruptedError(),BlockingIOError(),1,100000]) as write, patch.object(b.time,"monotonic",return_value=100):
            hook = b.GuardianCaptureHook("a"*32,1,1000); proc = Mock(pid=111,returncode=None); hook.bind(proc)
            hook.accept(hook.reg_r,b.c26_encode(registration)); hook.flush_ack(); hook.flush_ack(); hook.flush_ack()
            self.assertFalse(hook.acked); kill.assert_not_called(); group.assert_not_called()
            self.reject("reap_unproved", hook.accept, hook.reg_r,b.c26_encode(ready))
            write.side_effect = lambda fd,data: len(data); hook.flush_ack(); self.assertTrue(hook.acked)
            hook.accept(hook.reg_r,b.c26_encode(ready)); kill.assert_called_once_with(111,signal.SIGKILL); group.assert_called_once_with(111,signal.SIGTERM)
            self.reject("reap_unproved", hook.accept, hook.reg_r,b.c26_encode(ready))
            self.reject("reap_unproved", hook.accept, hook.reg_r,b.c26_encode(terminal))
            hook.accept(hook.term_r,b.c26_encode(terminal)); self.reject("reap_unproved", hook.accept, hook.term_r,b.c26_encode(terminal))
            proc.wait.assert_not_called(); self.reject("reap_unproved",hook.before_reap); hook.close()

    def test_c26_fragmented_io_partial_eof_limits_and_terminal_order(self):
        registration, ready, terminal = self.c26_transcript(); raw = b.c26_encode(registration)
        with patch.object(b.os,"pipe",side_effect=[(20,21),(22,23),(24,25)]), patch.object(b.os,"set_blocking"), patch.object(b.os,"close"), \
             patch.object(b.os,"getpid",return_value=101), patch.object(b.os,"getuid",return_value=7), patch.object(b.os,"getpgid",return_value=111), \
             patch.object(b.os,"getsid",return_value=111), patch.object(b.signal,"getsignal",return_value=signal.SIG_DFL), \
             patch.object(b.os,"write",side_effect=lambda fd,data:len(data)), patch.object(b.os,"read") as read, patch.object(b.time,"monotonic",return_value=100):
            hook = b.GuardianCaptureHook("a"*32,1,time.monotonic()+15); hook.bind(Mock(pid=111,returncode=None))
            read.side_effect = [InterruptedError(),BlockingIOError(),raw[:10],BlockingIOError(),raw[10:],BlockingIOError()]
            hook.tick(); hook.tick(); self.assertIsNone(hook.registration); hook.tick(); self.assertTrue(hook.acked)
            self.reject("reap_unproved",hook.accept,hook.term_r,b.c26_encode(terminal))
            read.side_effect = [b'{"v":',BlockingIOError(),b""]
            hook.tick(); self.reject("reap_unproved",hook.tick); hook.close()
        with patch.object(b.os,"pipe",side_effect=[(20,21),(22,23),(24,25)]), patch.object(b.os,"set_blocking"), patch.object(b.os,"close"), patch.object(b.os,"read",return_value=b"x"*4096), patch.object(b.time,"monotonic",return_value=100):
            hook = b.GuardianCaptureHook("a"*32,1,time.monotonic()+15); hook.bind(Mock(pid=111,returncode=None))
            self.reject("reap_unproved",hook.tick); hook.close()

    def test_c26_local_absence_and_final_publisher_linkage(self):
        registration, ready, terminal = self.c26_transcript()
        for fault in (None,"positive","permission","wait","close","drain","bool","transcript","samples","negative","bound","receipt","fd"):
            clock = iter([100.0]+[-1.0]*8 if fault=="negative" else [100.0]+[float(1 << 53)/1000]*8 if fault=="bound" else [100.0]*5+[100.011]*4)
            with patch.object(b.os,"pipe",side_effect=[(20,21),(22,23),(24,25)]), patch.object(b.os,"set_blocking"), patch.object(b.os,"close") as close, \
                 patch.object(b.os,"getpid",return_value=101), patch.object(b.os,"getuid",return_value=7), \
                 patch.object(b.os,"getpgid",side_effect=(lambda pid:111) if fault=="positive" else OSError(errno.EPERM if fault=="permission" else errno.ESRCH,"injected")), \
                 patch.object(b.os,"getsid",side_effect=OSError(errno.ESRCH,"injected")), patch.object(b.time,"monotonic",side_effect=lambda:next(clock)), patch.object(b.time,"sleep"):
                hook = b.GuardianCaptureHook("a"*32,1,1000); proc = Mock(pid=111,returncode=None); hook.bind(proc)
                registration, ready, terminal = self.c26_transcript()
                hook.registration, hook.owners, hook.terminal = registration,registration["owners"],terminal
                hook.registration_bytes, hook.terminal_bytes = b.c26_encode(registration), b.c26_encode(terminal)
                hook.ready=hook.killed=hook.acked=True; hook.eof={hook.reg_r,hook.term_r}
                if fault in ("positive","permission","negative","bound"):
                    self.reject("reap_unproved",hook.before_reap); hook.close(); continue
                hook.before_reap(); self.assertTrue(hook.verified)
                if fault=="close": close.side_effect=OSError(errno.EBADF,"injected")
                hook.close(); hook.close(); self.assertEqual(close.call_count,6)
                proc.returncode = None if fault=="wait" else -signal.SIGKILL
                proc.wait.return_value = proc.returncode
                self.reject("reap_unproved",hook.record_wait,Mock(pid=111,returncode=-signal.SIGKILL),-signal.SIGKILL)
                if fault not in ("wait","receipt"): hook.record_wait(proc,proc.wait())
                record=dict(reaped=fault!="wait",drained=fault!="drain",fd_closed=hook.fd_closed_proved,exit=proc.returncode)
                if fault=="bool": proc.returncode=record["exit"]=True
                if fault=="transcript": hook.registration["owners"]["H"]["birth"]["seconds"]=True
                if fault=="samples": hook.absence_samples["G"][0]["at_ms"]=True
                if fault=="fd": hook.close_results[0]["rc"]=False
                if fault in ("wait","close","drain","bool","transcript","samples","receipt","fd"): self.reject("reap_unproved",hook.publish,record)
                else:
                    evidence=hook.publish(record); self.assertIs(evidence["runtimeEligible"],False)
                    self.assertEqual(evidence["B"]["s_wait"],-signal.SIGKILL); self.assertEqual(len(evidence["B"]["fd_results"]),6)
                    self.assertEqual(set(evidence["B"]["absence_samples"]),{"H","echo","G"})
                if fault in ("wait","receipt"): proc.wait.assert_not_called()
                else: proc.wait.assert_called_once_with()

    def test_c26_capture_wait_and_publisher_failures_keep_evidence_unpublished(self):
        for fault in (None,"wait","publisher","nominal"):
            proc = Mock(pid=111,returncode=None); proc.stdout = Mock(closed=False); proc.stderr = Mock(closed=False)
            for stream in (proc.stdout,proc.stderr): stream.close.side_effect = lambda stream=stream:setattr(stream,"closed",True)
            def wait(**_):
                if fault=="wait": raise b.subprocess.TimeoutExpired("owned",0)
                proc.returncode=-signal.SIGKILL; return proc.returncode
            proc.wait.side_effect=wait; selector=Mock(); selector.get_map.return_value={}; records=[]
            with patch.object(b.time,"monotonic",return_value=100), patch.object(b.subprocess,"Popen",return_value=proc), \
                 patch.object(b.selectors,"DefaultSelector",return_value=selector), patch.object(b.os,"set_blocking"), \
                 patch.object(b.os,"pipe",side_effect=[(20,21),(22,23),(24,25)]), patch.object(b.os,"close"), \
                 patch.object(b.os,"read",side_effect=BlockingIOError()), patch.object(b.os,"getpid",return_value=101), patch.object(b.os,"getuid",return_value=7), \
                 patch.object(b.os,"getpgid",return_value=111), patch.object(b.signal,"getsignal",return_value=signal.SIG_DFL), \
                 patch.object(b.os,"kill") as direct, patch.object(b.os,"killpg") as groups:
                hook=b.GuardianCaptureHook("a"*32,1,115); reg,_,terminal=self.c26_transcript()
                hook.registration,hook.owners,hook.terminal=reg,reg["owners"],terminal
                hook.registration_bytes,hook.terminal_bytes=b.c26_encode(reg),b.c26_encode(terminal)
                hook.absence_samples={r:[dict(at_ms=t,pid=reg["owners"][r]["birth"]["pid"],pgid_errno=errno.ESRCH,sid_errno=errno.ESRCH) for t in (100,110)] for r in ("H","echo","G")}
                hook.sample_bytes=json.dumps(hook.absence_samples,sort_keys=True,separators=(",",":")).encode(); hook.verified=True
                hook.ready=hook.killed=hook.acked=hook.group_killed=True; hook.kill_at=100; hook.eof={hook.reg_r,hook.term_r}
                if fault=="publisher": hook.terminal["owners"]["E"]["wait"]=True
                if fault=="nominal": hook.close(); hook=Mock(pass_fds=(),fd_closed_proved=True,verified=True); hook.environment.side_effect=lambda env:env
                if fault is None: b.capture(["/owned/native"],Path("/owned"),{},115,15,records,Mock(cancelled=False),hook)
                else: self.reject("cleanup" if fault=="wait" else "tool-unavailable" if fault=="nominal" else "reap_unproved",b.capture,["/owned/native"],Path("/owned"),{},115,15,records,Mock(cancelled=False),hook)
            self.assertEqual(records[0]["reaped"],fault!="wait"); self.assertTrue(records[0]["fd_closed"])
            self.assertEqual("c26" in records[0],fault is None)
            if fault=="wait": self.assertIsNone(hook.wait_receipt); direct.assert_called_once_with(111,signal.SIGKILL)
            else: proc.wait.assert_called_once(); direct.assert_not_called(); groups.assert_not_called()
            if fault=="nominal": hook.publish.assert_not_called()

    def fixture_writer_data(self):
        cases, ctx, fixture, _, raw = self.fixture_input_data(); root = Path("/private/tmp/easynet-qb-guardian-"+ctx["packageToken"])
        chain = [dict(path=p,dev=1,inode=i,uid=u,mode=stat.S_IFDIR | mode) for p,i,u,mode in
                 (("/",1,0,0o755),("/private",2,0,0o755),("/private/tmp",3,0,0o1777),(str(root),4,7,0o700),(str(root/"config"),5,7,0o700))]
        config = dict(path="config",type="directory",dev=1,inode=5,uid=7,mode=stat.S_IFDIR | 0o700,ancestors=chain[:-1])
        files = []
        for path, inode, data in (("config/fixture.json",6,raw),("config/engine.json",7,b"immutable\n")):
            files.append(dict(path=path,type="regular",dev=1,inode=inode,uid=7,mode=stat.S_IFREG | 0o600,ancestors=chain,size=len(data),sha256=b.digest(data)))
        return root,cases,ctx,fixture,[config]+files,raw

    def fixture_io_mock(self, index=0, generation=1, extras=0):
        root,cases,ctx,fixture,baseline,raw = self.fixture_writer_data()
        contexts=b.guardian_case_contexts(cases,ctx["packageToken"])
        ledger=[g["nonce"] for c in contexts for g in c["generations"]][:index*3+generation-1]
        ctx=b.guardian_case_contexts(cases,ctx["packageToken"],ledger)[index]
        fixture={**fixture,"nonce":ctx["generations"][generation-1]["nonce"]}
        for number in range(extras):
            baseline.append({**baseline[2],"path":"config/immutable-"+str(number),"inode":100+number})
        state = dict(files={e["path"]:{"entry":json.loads(json.dumps(e)),"raw":raw if e["path"].endswith("fixture.json") else b"immutable\n"} for e in baseline if e["type"]=="regular"},
                     handles={},nextfd=40,inode=20,events=[],closes=[],fault=None,counters={},writes=[],snapshot_fault=None,writer=None)
        def event(op):
            state["events"].append(op); state["counters"][op]=state["counters"].get(op,0)+1
            if state["fault"] == (op,state["counters"][op]): raise OSError(errno.EIO,"injected "+op)
            if isinstance(state["fault"],dict) and (op,state["counters"][op]) in state["fault"]:
                raise state["fault"][(op,state["counters"][op])]
        def key(name,dir_fd=None):
            if str(name)==str(root): return ""
            parent=state["handles"][dir_fd]["path"] if dir_fd is not None else None
            self.assertIn(parent,("","config")); self.assertIn(str(name),("config","fixture.json","case.json"))
            return str(name) if parent=="" else "config/"+str(name)
        def metadata(path):
            if path in ("","config"):
                a=baseline[0]["ancestors"][-1] if path=="" else baseline[0]
                return Mock(st_dev=a["dev"],st_ino=a["inode"],st_uid=a["uid"],st_mode=a["mode"],st_nlink=2,st_size=0)
            f=state["files"][path]; e=f["entry"]
            return Mock(st_dev=e["dev"],st_ino=e["inode"],st_uid=e["uid"],st_mode=e["mode"],st_nlink=f.get("nlink",1),st_size=len(f["raw"]))
        def open_file(name,flags,mode,dir_fd=None):
            event("open"); path=key(name,dir_fd)
            if flags & os.O_CREAT:
                self.assertEqual(mode,0o600); self.assertTrue(flags & os.O_EXCL and flags & os.O_NOFOLLOW)
                self.assertTrue(state["writer"].ledger); self.assertNotIn(path,state["files"])
                state["inode"]+=1; e={**baseline[1],"path":path,"inode":state["inode"],"size":0,"sha256":b.digest(b"")}
                state["files"][path]={"entry":e,"raw":b""}
            elif path not in ("","config") and path not in state["files"]: raise FileNotFoundError(errno.ENOENT,"absent")
            fd=state["nextfd"]; state["nextfd"]+=1; state["handles"][fd]=dict(path=path,at=0,flags=flags); return fd
        def fstat(fd): event("fstat"); return metadata(state["handles"][fd]["path"])
        def path_stat(name,dir_fd=None,follow_symlinks=False):
            event("stat"); self.assertFalse(follow_symlinks)
            path="config" if str(name)==str(root/"config") else key(name,dir_fd)
            if path not in ("","config") and path not in state["files"]: raise FileNotFoundError(errno.ENOENT,"absent")
            return metadata(path)
        def chmod(fd,mode): event("fchmod"); state["files"][state["handles"][fd]["path"]]["entry"]["mode"]=stat.S_IFREG | mode
        def write(fd,data):
            event("write"); value=state["writes"].pop(0) if state["writes"] else len(data)
            if isinstance(value,Exception): raise value
            if type(value) is int and 0 < value <= len(data): state["files"][state["handles"][fd]["path"]]["raw"]+=data[:value]
            return value
        def read(fd,cap):
            event("read"); h=state["handles"][fd]; data=state["files"][h["path"]]["raw"][h["at"]:h["at"]+cap]; h["at"]+=len(data); return data
        def close(fd):
            self.assertNotIn(fd,state["closes"]); state["closes"].append(fd); state["handles"].pop(fd)
            event("close")
        def unlink(name,dir_fd=None):
            event("unlink"); self.assertTrue(state["writer"].ledger); del state["files"][key(name,dir_fd)]
        def snapshot(*_):
            event("snapshot"); out=[json.loads(json.dumps(baseline[0]))]
            for path,f in sorted(state["files"].items()): out.append({**f["entry"],"size":len(f["raw"]),"sha256":b.digest(f["raw"])})
            fault=state["snapshot_fault"]
            if fault=="duplicate": out.append(json.loads(json.dumps(out[-1])))
            if fault=="bool": out[-1]["inode"]=True
            if fault=="ancestor": out[-1]["ancestors"]=json.loads(json.dumps(out[-1]["ancestors"])); out[-1]["ancestors"][-1]["inode"]=999
            if fault=="unknown": out.append({**out[-1],"path":"config/unknown"})
            if fault=="immutable": next(e for e in out if e["path"]=="config/engine.json")["sha256"]="0"*64
            return out
        io_adapter=b.GuardianFixtureIO(getuid=lambda:7,open=open_file,fstat=fstat,stat=path_stat,fchmod=chmod,write=write,read=read,
            fsync=lambda fd:event("fsync"),close=close,unlink=unlink,snapshot=snapshot,check=lambda end:b.require(100<end,"timeout"))
        writer=b.GuardianFixtureWriter(root,cases,ctx["packageToken"],baseline,raw,7,115,io_adapter); state["writer"]=writer
        writer.ledger=list(ledger)  # Explicit injected prior history, not an observed IO claim.
        @contextlib.contextmanager
        def channel():
            clock=[100.0]; proc=Mock(pid=111,returncode=None)
            def wait(**_): proc.returncode=-signal.SIGKILL; return proc.returncode
            proc.wait.side_effect=wait
            reg,ready,terminal=self.c26_transcript()
            for frame in (reg,ready,terminal): frame["run"]=ctx["caseToken"]; frame["generation"]=generation
            queues={20:[b.c26_encode(reg),b.c26_encode(ready),b""],22:[BlockingIOError(),b.c26_encode(terminal),b""]}
            def channel_read(fd,_):
                if fd not in queues:return b""
                value=queues[fd].pop(0)
                if isinstance(value,Exception):raise value
                return value
            def observe(pid):
                if pid==111:return 111
                raise OSError(errno.ESRCH,"injected original absence")
            with contextlib.ExitStack() as stack:
                for target,name,value in ((b.os,"pipe",dict(side_effect=[(20,21),(22,23),(24,25)])),(b.os,"set_blocking",dict(return_value=None)),(b.os,"close",dict(return_value=None)),
                     (b.os,"getpid",dict(return_value=101)),(b.os,"getuid",dict(return_value=7)),(b.os,"write",dict(side_effect=lambda fd,data:len(data))),
                     (b.os,"read",dict(side_effect=channel_read)),(b.os,"getpgid",dict(side_effect=observe)),(b.os,"getsid",dict(side_effect=observe)),
                     (b.os,"kill",dict(return_value=None)),(b.os,"killpg",dict(return_value=None)),(b.signal,"getsignal",dict(return_value=signal.SIG_DFL)),
                     (b.time,"monotonic",dict(side_effect=lambda:clock[0])),(b.time,"sleep",dict(side_effect=lambda _:clock.__setitem__(0,clock[0]+0.011)))):
                    stack.enter_context(patch.object(target,name,**value))
                hook=b.GuardianCaptureHook(ctx["caseToken"],generation,115)
                yield hook,proc
                hook.close()
        state["channel"]=channel
        return writer,state,ctx,fixture

    def test_fixture_writer_publish_and_nonce(self):
        writer,state,ctx,fixture=self.fixture_io_mock(); receipt=writer.prepare(ctx,0,1,fixture)
        self.assertTrue(writer.published); self.assertFalse(receipt["runtimeEligible"]); self.assertFalse(receipt["producerQualified"])
        self.assertEqual(writer.ledger,[ctx["generations"][0]["nonce"]]); self.assertFalse(state["handles"])
        self.assertEqual(state["files"]["config/fixture.json"]["raw"],bytes.fromhex(writer.active["slots"][0]["bytes"]))
        self.assertEqual(state["files"]["config/case.json"]["raw"],(json.dumps(ctx,sort_keys=True,separators=(",",":"))+"\n").encode())
        self.assertEqual(state["files"]["config/engine.json"]["raw"],b"immutable\n")
        self.assertTrue(all(e["mode"]==stat.S_IFREG | 0o600 for p,e in writer.expected.items())); self.assertNotEqual(writer.created["config/fixture.json"]["inode"],6)
        self.assertTrue(receipt["fd_results"] and all(c["rc"]==0 for c in receipt["fd_results"]))
        self.reject("cleanup",writer.prepare,ctx,0,1,fixture)
        writer.rollback_unexposed(); self.assertEqual(state["files"]["config/fixture.json"]["raw"],writer.baseline_bytes)
        self.assertNotIn("config/case.json",state["files"]); self.assertEqual(writer.ledger,[ctx["generations"][0]["nonce"]])
        bad=writer.prepare(ctx,0,1,fixture); self.assertEqual(bad["state"],"BLOCKED"); self.assertEqual(len(writer.ledger),1)
        writer,state,ctx,fixture=self.fixture_io_mock(index=69,generation=3)
        self.assertEqual(len(ctx["consumedNonces"]),209)
        receipt=writer.prepare(ctx,69,3,fixture); publication=writer.publication
        self.assertTrue(writer.published); self.assertEqual(receipt["nonceLedger"]["count"],210)
        self.assertNotIn("consumedNonces",receipt["ctx"]); self.assertNotIn("bytes",receipt["slots"][1])
        restored=writer.rollback_unexposed(); self.assertEqual(writer.publication,publication)
        self.assertEqual(restored["publication"],dict(sha256=b.digest(publication.encode()),size=len(publication.encode())))
        self.assertLessEqual(len(json.dumps(restored,sort_keys=True,separators=(",",":")).encode()),32768)
        self.assertEqual(writer.state,"UNEXPOSED"); self.assertEqual(len(writer.ledger),210)

    def test_fixture_writer_partial_io_and_close(self):
        writer,state,ctx,fixture=self.fixture_io_mock(); state["writes"]=[InterruptedError(),1,2]
        self.assertIsNone(writer.prepare(ctx,0,1,fixture)["error"]); self.assertTrue(writer.published)
        for operation,count in (("open",1),("open",2),("open",4),("open",5),("open",6),("fstat",1),("fchmod",1),("write",1),("read",1),("read",3),("fsync",1),("close",1),("close",2),("close",3)):
            writer,state,ctx,fixture=self.fixture_io_mock(); state["fault"]=(operation,count); result=writer.prepare(ctx,0,1,fixture)
            self.assertFalse(writer.published); self.assertTrue(result["error"]); self.assertEqual(len(writer.ledger),1)
            self.assertFalse(state["handles"]); self.assertEqual(len(state["closes"]),len(set(state["closes"])))
            if operation=="close": self.assertEqual(writer.state,"BLOCKED"); self.reject("cleanup",writer.rollback_unexposed)
        for value in (0,-1,True,100000):
            writer,state,ctx,fixture=self.fixture_io_mock(); state["writes"]=[value]
            self.assertTrue(writer.prepare(ctx,0,1,fixture)["error"]); self.assertFalse(writer.published); self.assertFalse(state["handles"])
        writer,state,ctx,fixture=self.fixture_io_mock(); writer.io.open=lambda *args,**kwargs:True
        self.assertTrue(writer.prepare(ctx,0,1,fixture)["error"]); self.assertFalse(state["closes"])
        writer,state,ctx,fixture=self.fixture_io_mock(); close=writer.io.close
        def invalid_close(fd): close(fd); return True
        writer.io.close=invalid_close; self.assertEqual(writer.prepare(ctx,0,1,fixture)["state"],"BLOCKED")
        self.assertTrue(any(c["rc"]==-1 for c in writer.fd_results)); self.reject("cleanup",writer.rollback_unexposed)
        for failure in ({("close",1):RuntimeError("early")},{("close",3):ValueError("later")},
                        {("write",1):OSError(errno.EIO,"write"),("close",2):RuntimeError("close")},
                        {("read",3):OSError(errno.EIO,"read"),("close",3):ValueError("close")}):
            writer,state,ctx,fixture=self.fixture_io_mock(); state["fault"]=failure
            receipt=writer.prepare(ctx,0,1,fixture)
            self.assertEqual(writer.state,"BLOCKED"); self.assertFalse(writer.published); self.assertFalse(state["handles"])
            self.assertGreaterEqual(len(state["closes"]),3); self.assertEqual(len(state["closes"]),len(set(state["closes"])))
            self.assertEqual(len(writer.fd_results),len(state["closes"]))
            self.assertTrue(any(e["stage"]=="close" for e in receipt["errors"]))
            for op in ("write","read"):
                if any(key[0]==op for key in failure):
                    self.assertTrue(any(e["stage"].startswith(op+":") and e["errno"]==errno.EIO for e in receipt["errors"]))
            count=state["events"].count("unlink"); self.reject("cleanup",writer.rollback_unexposed)
            self.assertEqual(state["events"].count("unlink"),count)

    def test_fixture_writer_identity_and_inventory_refusals(self):
        for fault in ("duplicate","bool","ancestor","unknown","immutable"):
            writer,state,ctx,fixture=self.fixture_io_mock(); state["snapshot_fault"]=fault
            result=writer.prepare(ctx,0,1,fixture); self.assertTrue(result["error"]); self.assertNotIn("unlink",state["events"])
            self.assertEqual(len(writer.ledger),1); self.assertFalse(writer.published)
        for field,value in (("inode",True),("uid",8),("mode",stat.S_IFLNK | 0o600)):
            writer,state,ctx,fixture=self.fixture_io_mock(); state["files"]["config/fixture.json"]["entry"][field]=value
            self.assertTrue(writer.prepare(ctx,0,1,fixture)["error"]); self.assertNotIn("unlink",state["events"])
        writer,state,ctx,fixture=self.fixture_io_mock(); state["files"]["config/fixture.json"]["nlink"]=2
        self.assertTrue(writer.prepare(ctx,0,1,fixture)["error"]); self.assertNotIn("unlink",state["events"])
        writer,state,ctx,fixture=self.fixture_io_mock(); writer.prepare(ctx,0,1,fixture)
        state["files"]["config/fixture.json"]["entry"]["inode"]+=1; count=state["events"].count("unlink")
        self.reject("cleanup",writer.rollback_unexposed); self.assertEqual(state["events"].count("unlink"),count); self.assertEqual(writer.state,"BLOCKED")

    def test_fixture_writer_unexposed_restore(self):
        for fault in (("open",4),("write",1),("write",2),("fsync",1),("fsync",2),None):
            writer,state,ctx,fixture=self.fixture_io_mock(); state["fault"]=fault; writer.prepare(ctx,0,1,fixture); state["fault"]=None
            old=state["files"].get("config/fixture.json",{}).get("entry",{}).get("inode")
            receipt=writer.rollback_unexposed(); self.assertEqual(writer.state,"UNEXPOSED")
            self.assertEqual(state["files"]["config/fixture.json"]["raw"],writer.baseline_bytes); self.assertNotEqual(state["files"]["config/fixture.json"]["entry"]["inode"],old)
            self.assertNotIn("config/case.json",state["files"]); self.assertEqual(len(writer.ledger),1); self.assertFalse(receipt["runtimeEligible"])
        for fault in ("unknown","immutable","ancestor"):
            writer,state,ctx,fixture=self.fixture_io_mock(); writer.prepare(ctx,0,1,fixture); state["snapshot_fault"]=fault
            count=state["events"].count("unlink"); self.reject("cleanup",writer.rollback_unexposed)
            self.assertEqual(state["events"].count("unlink"),count); self.assertEqual(writer.state,"BLOCKED")

        for operation in ("open","unlink","write","fsync","close"):
            writer,state,ctx,fixture=self.fixture_io_mock(); writer.prepare(ctx,0,1,fixture)
            state["fault"]=(operation,state["counters"].get(operation,0)+1)
            self.reject("cleanup",writer.rollback_unexposed); self.assertEqual(writer.state,"BLOCKED")
            self.assertFalse(state["handles"]); self.assertTrue(writer.publication); self.assertEqual(len(writer.ledger),1)

        # Select the largest admitted bounded fixture using isolated owned models.
        accepted=None
        for extras in range(24):
            writer,state,ctx,fixture=self.fixture_io_mock(extras=extras)
            receipt=writer.prepare(ctx,0,1,fixture)
            if receipt["state"]=="BLOCKED":
                self.assertNotIn("unlink",state["events"]); self.assertNotIn("open",state["events"])
                self.assertEqual(len(writer.ledger),1); self.assertFalse(writer.published)
                self.assertLessEqual(len(json.dumps(receipt).encode()),32768); break
            accepted=(writer,state)
        else: self.fail("receipt preflight failed to bound the inventory")
        self.assertIsNotNone(accepted); writer,state=accepted
        publication=writer.publication; restored=writer.rollback_unexposed()
        self.assertEqual(writer.state,"UNEXPOSED"); self.assertEqual(writer.publication,publication)
        self.assertGreater(len(json.dumps(restored["currentInventory"]).encode()),8000)
        self.assertLessEqual(len(json.dumps(restored,sort_keys=True,separators=(",",":")).encode()),32768)
        writer,state,ctx,fixture=self.fixture_io_mock(); state["writes"]=[1]*130
        receipt=writer.prepare(ctx,0,1,fixture); self.assertFalse(writer.published); self.assertFalse(state["handles"])
        self.assertTrue(receipt["error"]); self.assertLessEqual(len(json.dumps(receipt,sort_keys=True,separators=(",",":")).encode()),32768)
        # Oversized retained metadata after partial IO yields a bounded refusal,
        # retaining both causes internally and via a hash of the complete evidence.
        writer.errors.extend([dict(stage="read:config/case.json",code="cleanup",errno=errno.EIO),dict(stage="close",code="cleanup",errno=None)])
        writer.stages.extend([dict(op="injected-retained-detail",detail="x"*40000)])
        failure=writer._receipt(); self.assertEqual(failure["state"],"BLOCKED")
        self.assertEqual(failure["effects"],"unproved-retained"); self.assertEqual(failure["evidence"]["stage_count"],len(writer.stages))
        self.assertTrue(any(e["stage"].startswith("read:") for e in failure["errors"]))
        self.assertTrue(any(e["stage"]=="close" for e in failure["errors"]))
        self.assertLessEqual(len(json.dumps(failure,sort_keys=True,separators=(",",":")).encode()),32768)

    def test_fixture_writer_exposed_C26_gate(self):
        for fault in (None,"receipt","hook","context","envelope","native","capture"):
            writer,state,ctx,fixture=self.fixture_io_mock(); writer.prepare(ctx,0,1,fixture)
            with state["channel"]() as (hook,proc):
                writer.arm(hook); hook.bind(proc); hook.tick(); hook.tick(); hook.tick(); hook.before_reap()
                record=dict(reaped=True,drained=True,fd_closed=True,exit=-signal.SIGKILL)
                if fault!="receipt": hook.record_wait(proc,proc.wait())
                hook.close(); envelope=hook.publish(record) if fault!="receipt" else {}
                if fault=="context": hook.token="b"*32
                if fault=="envelope": envelope["runtimeEligible"]=True
                if fault=="native": hook.absence_samples["G"][0]["pgid_errno"]=errno.EPERM
                if fault=="capture": record["reaped"]=False
                count=state["events"].count("unlink")
                if fault is None:
                    writer.restore_c26(hook,record,envelope); self.assertEqual(writer.state,"UNEXPOSED")
                    self.assertNotIn("config/case.json",state["files"]); self.reject("cleanup",writer.restore_c26,hook,record,envelope)
                else:
                    self.reject("cleanup",writer.restore_c26,Mock() if fault=="hook" else hook,record,envelope)
                    self.assertEqual(state["events"].count("unlink"),count); self.assertEqual(writer.state,"BLOCKED")
                proc.wait.assert_not_called() if fault=="receipt" else proc.wait.assert_called_once()
        for bad in (None,Mock(token="wrong",generation=1)):
            writer,state,ctx,fixture=self.fixture_io_mock(); writer.prepare(ctx,0,1,fixture)
            self.reject("cleanup",writer.arm,bad); self.assertEqual(writer.state,"ACTIVE_UNEXPOSED")

    def test_fixture_writer_capture_linkage(self):
        for fault in ("root","end","hook-end","missing-hook","wrong-hook"):
            writer,state,ctx,fixture=self.fixture_io_mock(); writer.prepare(ctx,0,1,fixture)
            with state["channel"]() as (hook,proc):
                root=writer.root if fault!="root" else Path("/private/tmp/easynet-qb-guardian-"+"b"*32)
                whole=116 if fault=="end" else 115
                if fault=="hook-end": hook.deadline=116
                actual_hook=None if fault=="missing-hook" else Mock() if fault=="wrong-hook" else hook
                selector=Mock(); selector.get_map.return_value={}; count=state["events"].count("unlink")
                with patch.object(b.subprocess,"Popen") as spawn,patch.object(b.selectors,"DefaultSelector",return_value=selector):
                    self.reject("cleanup",b.capture,["/owned/native"],root,{},whole,16,[],Mock(cancelled=False),actual_hook,writer)
                    spawn.assert_not_called()
                self.assertEqual(writer.state,"ACTIVE_UNEXPOSED"); self.assertEqual(state["events"].count("unlink"),count)
        for fault in (None,"spawn","restore"):
            writer,state,ctx,fixture=self.fixture_io_mock(); writer.prepare(ctx,0,1,fixture)
            with state["channel"]() as (hook,proc):
                for index,name in enumerate(("stdout","stderr")):
                    stream=Mock(closed=False); stream.fileno.return_value=30+index; stream.close.side_effect=lambda stream=stream:setattr(stream,"closed",True); setattr(proc,name,stream)
                selector=Mock(); active={30:Mock(fileobj=proc.stdout,data=0),31:Mock(fileobj=proc.stderr,data=1)}
                selector.get_map.side_effect=lambda:active
                selector.select.side_effect=lambda timeout:[(key,None) for key in active.values()] if hook.eof=={20,22} else []
                selector.unregister.side_effect=lambda stream:active.pop(stream.fileno())
                def spawn(*args,**kwargs):
                    self.assertEqual(writer.state,"EXPOSED")
                    if fault=="spawn": raise OSError(errno.EAGAIN,"injected Popen")
                    if fault=="restore": state["snapshot_fault"]="immutable"
                    return proc
                records=[]
                with patch.object(b.subprocess,"Popen",side_effect=spawn), patch.object(b.selectors,"DefaultSelector",return_value=selector):
                    if fault is None: b.capture(["/owned/native"],writer.root,{},115,15,records,Mock(cancelled=False),hook,writer)
                    else: self.reject("spawn" if fault=="spawn" else "cleanup",b.capture,["/owned/native"],writer.root,{},115,15,records,Mock(cancelled=False),hook,writer)
                if fault=="spawn": self.assertEqual(writer.state,"BLOCKED"); self.assertNotIn("c26",records[0]); self.reject("cleanup",writer.rollback_unexposed)
                elif fault=="restore": self.assertIn("c26",records[0]); self.assertIn("fixture_writer_error",records[0]); self.assertEqual(writer.state,"BLOCKED")
                else: self.assertIn("c26",records[0]); self.assertIn("fixture_writer",records[0]); self.assertEqual(writer.state,"UNEXPOSED"); proc.wait.assert_called_once()

    def test_guardian_c26_missing_registration_and_return_are_unproved(self):
        with patch.object(b.os, "pipe", side_effect=[(10,11),(12,13),(14,15)]), patch.object(b.os, "set_blocking"), patch.object(b.os, "close"):
            hook = b.GuardianCaptureHook("a" * 32, 1, time.monotonic() + 1)
            self.reject("reap_unproved", hook.before_reap)
            self.reject("reap_unproved", hook.parse, b'{"v":1,"run":"wrong","generation":1,"kind":"registered","owners":{}}')
            hook.close()

    def test_guardian_partial_hook_acquisition_and_double_close(self):
        for failure in (1, 2):
            allocated = [(10, 11), (12, 13)][:failure]
            with patch.object(b.os, "pipe", side_effect=allocated + [OSError(errno.EMFILE, "injected")]), \
                 patch.object(b.os, "close") as closed:
                with self.assertRaises(OSError): b.GuardianCaptureHook("a" * 32, 1, time.monotonic() + 1)
                self.assertEqual([call.args[0] for call in closed.call_args_list], [fd for pair in allocated for fd in pair])
        with patch.object(b.os, "pipe", side_effect=[(10,11),(12,13),(14,15)]), \
             patch.object(b.os, "set_blocking", side_effect=OSError(errno.EBADF, "injected")), patch.object(b.os, "close") as closed:
            with self.assertRaises(OSError): b.GuardianCaptureHook("a" * 32, 1, time.monotonic() + 1)
            self.assertEqual(closed.call_count, 6)
        with patch.object(b.os, "pipe", side_effect=[(10,11),(12,13),(14,15)]), patch.object(b.os, "set_blocking"), patch.object(b.os, "close") as closed:
            hook = b.GuardianCaptureHook("a" * 32, 1, time.monotonic() + 1)
            hook.close(); hook.close()
            self.assertEqual(closed.call_count, 6)

    def core_inventory(self):
        chain = [{"path": "/", "dev": 1, "inode": 1, "uid": 0, "mode": stat.S_IFDIR | 0o755},
                 {"path": "/owned", "dev": 1, "inode": 2, "uid": os.getuid(), "mode": stat.S_IFDIR | 0o700}]
        fixed = {"path": "fixed", "inode": 3, "type": "regular", "dev": 1, "uid": os.getuid(), "mode": stat.S_IFREG | 0o600,
                 "sha256": "a" * 64, "size": 12, "ancestors": chain}
        added = {**fixed, "path": "added", "inode": 4, "sha256": "b" * 64, "size": 40}
        publication = {key: value for key, value in added.items() if key not in ("inode", "dev")}
        return fixed, added, publication

    def test_guardian_inventory_does_not_adopt_mutation_or_unknown_effect(self):
        fixed, added, publication = self.core_inventory()
        self.assertEqual(b.guardian_inventory_transition([fixed], [fixed, added], (publication,)), [fixed, added])
        for key, value in (("inode", 8), ("sha256", "c" * 64), ("size", 13), ("uid", os.getuid()+1), ("mode", stat.S_IFREG | 0o640)):
            self.reject("cleanup", b.guardian_inventory_transition, [fixed], [{**fixed, key: value}], ())
        for key, value in (("sha256", "c" * 64), ("size", 41), ("mode", stat.S_IFREG | 0o640)):
            self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, added], ({**publication, key: value},))
        changed = [{**ancestor} for ancestor in fixed["ancestors"]]; changed[-1]["inode"] = 9
        self.reject("cleanup", b.guardian_inventory_transition, [fixed], [{**fixed, "ancestors": changed}], ())
        self.reject("cleanup", b.guardian_inventory_transition, [fixed], [], ())
        self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, added], ())
        self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, fixed], ())
        for path in ("module-cache/unplanned.pcm", "profiles/probe-unplanned.sb", "../escape", "/absolute"):
            self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, {**added, "path": path}], ())

    def test_guardian_hook_bind_close_failure_is_idempotent(self):
        with patch.object(b.os, "pipe", side_effect=[(10,11),(12,13),(14,15)]), patch.object(b.os, "set_blocking"), patch.object(b.os, "close") as closed:
            hook = b.GuardianCaptureHook("a" * 32, 1, time.monotonic()+1)
            closed.side_effect = [OSError(errno.EBADF, "injected"), None, None, None, None, None]
            with self.assertRaises(b.Reject): hook.bind(Mock(pid=123))
            hook.close(); hook.close()
            self.assertEqual([call.args[0] for call in closed.call_args_list].count(11), 1)
            self.assertEqual(closed.call_count, 6)

    def test_guardian_strict_inventory_ancestor_and_mode_observation(self):
        with tempfile.TemporaryDirectory(prefix="core-injected-") as directory:
            root = Path(directory).resolve(); path = root / "fixed"; path.write_bytes(b"owned"); path.chmod(0o600)
            before = b.inventory(root, ["fixed"], strict=True)
            self.assertEqual(before[0]["uid"], os.getuid())
            self.assertEqual(before[0]["mode"], stat.S_IFREG | 0o600)
            self.assertEqual(before[0]["ancestors"][-1]["inode"], root.stat().st_ino)
            path.chmod(0o640); after = b.inventory(root, ["fixed"], strict=True)
            self.reject("cleanup", b.guardian_inventory_transition, before, after, ())
            path.unlink(); path.symlink_to(root)
            self.reject("cleanup", b.inventory, root, ["fixed"], float("inf"), None, 128, True)

    def test_guardian_hook_exception_keeps_direct_cleanup(self):
        proc = Mock(pid=123, returncode=None)
        proc.stdout = Mock(closed=False); proc.stderr = Mock(closed=False)
        proc.stdout.close.side_effect = lambda: setattr(proc.stdout, "closed", True)
        proc.stderr.close.side_effect = lambda: setattr(proc.stderr, "closed", True)
        proc.wait.return_value = -signal.SIGKILL
        selector = Mock(); selector.get_map.return_value = {}
        hook = Mock(pass_fds=(), fd_closed_proved=True); hook.environment.side_effect = lambda env: env
        hook.bind.side_effect = RuntimeError("injected bind failure")
        hook.before_reap.side_effect = b.Reject("reap_unproved")
        records = []
        with patch.object(b.time, "monotonic", return_value=100), \
             patch.object(b.subprocess, "Popen", return_value=proc) as spawn, patch.object(b.selectors, "DefaultSelector", return_value=selector), \
             patch.object(b.os, "getpgid", return_value=123) as group_identity, \
             patch.object(b.os, "killpg", side_effect=OSError(errno.EPERM, "injected")) as group_signal, \
             patch.object(b.os, "kill") as direct, patch.object(b.signal, "getsignal", return_value=signal.SIG_DFL):
            self.reject("timeout", b.capture, ["/owned/native"], Path("/owned"), {}, 101, 1, records, Mock(cancelled=False), hook)
            spawn.assert_not_called(); hook.bind.assert_not_called()
            group_identity.assert_not_called(); group_signal.assert_not_called()
            direct.assert_not_called(); proc.wait.assert_not_called()
            self.assertFalse(records[0]["reaped"]); self.assertTrue(records[0]["fd_closed"])
            hook.close.assert_called_once(); selector.close.assert_called_once()
            for mocked in (spawn, hook, group_identity, group_signal, direct, proc, selector):
                mocked.reset_mock()
            records.clear()
            self.reject("cleanup", b.capture, ["/owned/native"], Path("/owned"), {}, 115, 15, records, Mock(cancelled=False), hook)
            spawn.assert_called_once(); hook.bind.assert_called_once_with(proc)
            group_signal.assert_called_once_with(123, signal.SIGTERM)
            direct.assert_called_once_with(123, signal.SIGKILL)
        self.assertFalse(records[0]["reaped"])
        self.assertTrue(records[0]["fd_closed"])
        proc.wait.assert_not_called()
        hook.close.assert_called_once()

    def test_guardian_hook_tick_and_close_faults_stay_in_cleanup(self):
        for stage in ("tick", "close"):
            proc = Mock(pid=123, returncode=None)
            proc.stdout = Mock(closed=False); proc.stderr = Mock(closed=False)
            proc.stdout.close.side_effect = lambda: setattr(proc.stdout, "closed", True)
            proc.stderr.close.side_effect = lambda: setattr(proc.stderr, "closed", True)
            proc.wait.side_effect = lambda **_: setattr(proc, "returncode", 0)
            selector = Mock(); selector.get_map.return_value = {}
            hook = Mock(pass_fds=(), fd_closed_proved=True); hook.environment.side_effect = lambda env: env
            getattr(hook, stage).side_effect = RuntimeError("injected " + stage)
            if stage == "close": hook.fd_closed_proved = False
            if stage == "tick": hook.before_reap.side_effect = b.Reject("reap_unproved")
            records = []
            with patch.object(b.subprocess, "Popen", return_value=proc), patch.object(b.selectors, "DefaultSelector", return_value=selector), \
                 patch.object(b.os, "getpgid", return_value=123), patch.object(b.os, "set_blocking"), patch.object(b.os, "killpg"), \
                 patch.object(b.os, "kill") as direct, patch.object(b.signal, "getsignal", return_value=signal.SIG_DFL):
                self.reject("cleanup", b.capture, ["/owned/native"], Path("/owned"), {}, time.monotonic()+15, 15, records, Mock(cancelled=False), hook)
                if stage == "tick": direct.assert_called_once_with(123, signal.SIGKILL)
                else: direct.assert_not_called()
            self.assertEqual(records[0]["fd_closed"], stage != "close")
            self.assertEqual(records[0]["reaped"], stage == "close")

    def test_guardian_hook_actual_close_error_refuses_fd_proof(self):
        proc = Mock(pid=123, returncode=None)
        proc.stdout = Mock(closed=False); proc.stderr = Mock(closed=False)
        proc.stdout.close.side_effect = lambda: setattr(proc.stdout, "closed", True)
        proc.stderr.close.side_effect = lambda: setattr(proc.stderr, "closed", True)
        proc.wait.side_effect = lambda **_: setattr(proc, "returncode", 0)
        selector = Mock(); selector.get_map.return_value = {}
        closed = []
        def close_fd(fd):
            closed.append(fd)
            if fd == 12: raise OSError(errno.EBADF, "injected actual close")
        with patch.object(b.os, "pipe", side_effect=[(10,11),(12,13),(14,15)]), patch.object(b.os, "set_blocking"), \
             patch.object(b.os, "close", side_effect=close_fd), patch.object(b.os, "read", side_effect=BlockingIOError()), \
             patch.object(b.subprocess, "Popen", return_value=proc), patch.object(b.selectors, "DefaultSelector", return_value=selector), \
             patch.object(b.os, "getpgid", return_value=123), patch.object(b.signal, "getsignal", return_value=signal.SIG_DFL), \
             patch.object(b.os, "kill") as kill, patch.object(b.os, "killpg") as killpg:
            hook = b.GuardianCaptureHook("a" * 32, 1, time.monotonic()+15)
            # This fixture isolates FD admission; native C26 registration remains a separate blocked unit.
            hook.before_reap = Mock(); records = []
            self.reject("cleanup", b.capture, ["/owned/native"], Path("/owned"), {}, time.monotonic()+15, 15, records, Mock(cancelled=False), hook)
            hook.close(); kill.assert_not_called(); killpg.assert_not_called()
        self.assertEqual(sorted(closed), [10,11,12,13,14,15])
        self.assertEqual(hook.close_errors, [errno.EBADF])
        self.assertFalse(hook.fd_closed_proved); self.assertFalse(records[0]["fd_closed"])
        self.assertTrue(records[0]["reaped"])

    def test_guardian_publication_bool_and_ancestor_refused(self):
        fixed, added, publication = self.core_inventory()
        self.assertEqual(b.guardian_inventory_transition([fixed], [fixed, added], [publication]), [fixed, added])
        for key in ("size", "uid", "mode"):
            self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, added], [{**publication, key: True}])
        for key in ("inode", "dev", "uid", "mode"):
            chain = [{**item} for item in publication["ancestors"]]; chain[-1][key] = True
            self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, added], [{**publication, "ancestors": chain}])
        for value in (None, [], 4, "short"):
            self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, added], [{**publication, "sha256": value}])
        chain = [{**item} for item in publication["ancestors"]]; chain[-1]["path"] = "/other"
        self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, added], [{**publication, "ancestors": chain}])
        chain = [{**item} for item in publication["ancestors"]]; chain[-1]["path"] = "/owned/../other"
        self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, added], [{**publication, "ancestors": chain}])
        self.reject("cleanup", b.guardian_inventory_transition, [fixed], [fixed, {**added, "path": "nested/added"}], [{**publication, "path": "nested/added"}])

    def test_guardian_report_nonempty_gap_and_short_matrix_refuse(self):
        case = {"row": "C01", "name": "owned-read"}; token = "a" * 32
        capture = {"bytes": [1, 0], "drained": True, "reaped": True, "fd_closed": True}
        report = {"schema": 1, "result": "passed", "tool": self.tool(), "cases": [], "expandedCases": [case["name"]],
                  "error": "none", "gaps": ["current-state-inventory-unqualified"], "externalEffects": "trusted-vendor-not-denied"}
        self.reject("identity", b.guardian_record, json.dumps(report), case, token, capture, [case["name"]])
        report["gaps"] = []
        self.reject("identity", b.guardian_record, json.dumps(report), case, token, capture, [case["name"], "missing-mandatory"])
        self.reject("identity", b.guardian_record, json.dumps(report), case, token, capture, [case["name"]])



    def normal_owner_data(self, index=0, generation=1, ctx=None, fixture_hash=None):
        cases, base, fixture, _, raw = self.fixture_input_data()
        if ctx is None:
            contexts=b.guardian_case_contexts(cases,base["packageToken"])
            ledger=[g["nonce"] for c in contexts for g in c["generations"]][:index*3+generation-1]
            ctx=b.guardian_case_contexts(cases,base["packageToken"],ledger)[index]
        fixture={**fixture,"nonce":ctx["generations"][generation-1]["nonce"]}
        fixture_hash=fixture_hash or b.digest(b.guardian_normal_encode(fixture))
        def birth(pid,parent,group,status=1):
            return dict(pid=pid,parent=parent,uid=7,group=group,session=111,seconds=10+generation,micros=2,status=status)
        def close(fd): return dict(fd=fd,rc=0,errno=0)
        def drain(fds): return dict(fds=fds,eof=fds.copy(),bytes=[0,0],closes=[close(fd) for fd in fds])
        def child(role,pid,group,fds): return dict(role=role,birth=birth(pid,111,group),wait=dict(kind="direct_wait",pid=pid,status=0),drain=drain(fds),resources=[dict(kind="spawn-actions",rc=0)])
        s=birth(111,101,111); terminal=None; engine=None; registered=None
        if cases[index]["engine"]:
            children=[child("G",121,121,[20,21]),child("H",122,111,[22,23]),child("echo",123,111,[24,25])]
            if cases[index]["action"] != "cancel-before": registered=birth(131,121,121)
            if cases[index]["action"] == "guardian-kill":
                children[0]["wait"]["status"]=9
                engine=dict(kind="os_orphan",birth=registered,heldLeader=children[0]["birth"],samples=[dict(at_ms=t,pid=131,proc_result=0,proc_errno=errno.ESRCH,pgid_result=-1,pgid_errno=errno.ESRCH) for t in (100,110)])
            else:
                inherited=[close(fd) for fd in (7,8,3,4,6)]; output=drain([9,10])
                e=None if registered is None else dict(birth=registered,wait=dict(kind="direct_wait",pid=131,status=0),drain=output,writers=inherited[:2],resources=[dict(kind="spawn-actions",rc=0)])
                terminal=dict(v=1,kind="normal-terminal",run=ctx["caseToken"],generation=generation,guardian=birth(121,111,121,9),engine=e,error="none",inherited=inherited,output=output)
                if e is not None: engine=dict(kind="direct_terminal",pid=131,terminalHash=b.digest(b.guardian_normal_encode(terminal,8192)))
        else: children=[child("helper",121,111,[20,21])]
        value=dict(v=1,kind="normal-owner",run=ctx["caseToken"],generation=generation,caseIndex=index,caseName=cases[index]["name"],
            contextHash=b.digest(b.guardian_normal_encode(ctx)),fixtureHash=fixture_hash,s=s,outcome="passed",error="none",children=children,
            engine=engine,resources=[close(fd) for c in children for fd in c["drain"]["fds"]],errors=[],disposition="normal-owner-candidate",runtimeEligible=False,
            terminal=terminal,registeredEngine=registered)
        return cases,ctx,fixture,value

    @contextlib.contextmanager
    def normal_capture_fixture(self, fault=None, writer=None, prepare=True, index=0, generation=1, shared=None):
        if writer is None: writer,state,ctx,fixture=self.fixture_io_mock(index,generation)
        else:
            state={} if shared is None else shared; ctx=b.guardian_case_contexts(writer.cases,writer.package,writer.ledger,schedule=writer.schedule)[index]
            _,_,fixture,_,_=self.fixture_input_data(); fixture={**fixture,"nonce":ctx["generations"][generation-1]["nonce"]}
        clock={"clock":100.0} if shared is None else shared; proc=Mock(pid=111,returncode=None); records=[]; active={}; packets={}; selector=Mock(); disposed=[False]
        cleanup_events=[]; group_killed=[False]; timed=fault in ("timeout","timeout-unreapable")
        for i,name in enumerate(("stdout","stderr")):
            stream=Mock(closed=False); stream.fileno.return_value=30+i
            def close(stream=stream,name=name):
                cleanup_events.append((name+"-close",clock["clock"]))
                if fault==name+"-close": raise RuntimeError("injected close")
                stream.closed=True
            stream.close.side_effect=close; setattr(proc,name,stream)
        def wait(**kw):
            cleanup_events.append(("wait",clock["clock"],kw["timeout"],proc))
            if fault in ("wait","timeout-unreapable"): raise b.subprocess.TimeoutExpired("injected",kw["timeout"])
            if fault=="restore": state["snapshot_fault"]="immutable"
            proc.returncode=-signal.SIGKILL if fault=="timeout" else 0; return proc.returncode
        proc.wait.side_effect=wait
        def select(timeout):
            clock["clock"]=round(clock["clock"]+(timeout if timed else 0.01),10)
            if timed and (not group_killed[0] or fault=="timeout-unreapable"): return []
            return [(k,None) for k in list(active.values())]
        selector.register.side_effect=lambda stream,_,index:active.__setitem__(stream.fileno(),Mock(fileobj=stream,data=index))
        selector.unregister.side_effect=lambda stream:active.pop(stream.fileno())
        selector.select.side_effect=select; selector.get_map.side_effect=lambda:None if disposed[0] else active
        def close_selector():
            cleanup_events.append(("selector-close",clock["clock"])); disposed[0]=True
        selector.close.side_effect=close_selector
        if fault=="selector-close": selector.close.side_effect=RuntimeError("injected selector")
        def spawn(*args,**kw):
            disposed[0]=False
            nonlocal proc
            if proc.returncode is not None:
                fresh=Mock(pid=111,returncode=None)
                for i,name in enumerate(("stdout","stderr")):
                    stream=Mock(closed=False); stream.fileno.return_value=30+i
                    stream.close.side_effect=lambda stream=stream:setattr(stream,"closed",True); setattr(fresh,name,stream)
                fresh.wait.side_effect=lambda **kw:(setattr(fresh,"returncode",0) or 0); proc=fresh
            self.assertEqual(writer.state,"EXPOSED"); self.assertEqual(kw["pass_fds"],())
            if fault=="spawn": raise OSError(errno.EAGAIN,"injected spawn")
            hook=writer.hook; c=writer.active["ctx"]; g=writer.active["generation"]
            _,_,_,value=self.normal_owner_data(c["caseIndex"],g,c,hook.fixture_hash)
            if fault=="blocked": value["outcome"]="blocked"
            case=writer.cases[c["caseIndex"]]
            record=dict(row=case["row"],name=case["name"],run=c["caseToken"],generation=g,result="passed",error="none")
            package=dict(schema=1,result="passed",tool={},cases=[record],expandedCases=[x["name"] for x in writer.cases],error="none",gaps=["unqualified"],externalEffects="trusted-vendor-not-denied",normal_owner=value)
            if writer.epoch_config: package=self.integrated_case_packet(writer,hook)
            packet=(json.dumps(package,sort_keys=True,separators=(",",":"))+"\n").encode()
            packets.update({30:[packet,b""],31:[b""]}); return proc
        def read(fd,cap):
            if fault=="no-report" and fd==30: return b""
            cleanup_events.append(("read",clock["clock"],fd))
            q=packets[fd]; chunk=q[0][:cap]; q[0]=q[0][len(chunk):]
            if not q[0]: q.pop(0)
            return chunk
        def group_signal(pid,sig):
            self.assertIsNone(proc.returncode); self.assertEqual(pid,proc.pid)
            cleanup_events.append(("group-signal",clock["clock"],sig,proc))
            if sig==signal.SIGKILL: group_killed[0]=True
        def direct_signal(pid,sig):
            self.assertIsNone(proc.returncode); self.assertEqual(pid,proc.pid)
            cleanup_events.append(("direct-signal",clock["clock"],sig,proc))
        with contextlib.ExitStack() as stack:
            for target,name,value in ((b.os,"getpid",dict(return_value=101)),(b.os,"getuid",dict(return_value=7)),
                (b.os,"getpgid",dict(return_value=111)),(b.os,"getsid",dict(return_value=111)),(b.os,"set_blocking",dict(return_value=None)),
                (b.os,"read",dict(side_effect=read)),(b.os,"kill",dict(side_effect=direct_signal)),(b.os,"killpg",dict(side_effect=group_signal)),
                (b.signal,"getsignal",dict(return_value=signal.SIG_DFL)),(b.time,"monotonic",dict(side_effect=lambda:clock["clock"])),
                (b.subprocess,"Popen",dict(side_effect=spawn)),(b.selectors,"DefaultSelector",dict(return_value=selector))):
                stack.enter_context(patch.object(target,name,**value))
            hook=None
            if prepare:
                writer.prepare(ctx,index,generation,fixture)
                fh=next(s["sha256"] for s in writer.active["slots"] if s["path"]=="config/fixture.json")
                hook=b.GuardianNormalOwnerHook(ctx,writer.cases,generation,fh,115)
            env=dict(HOME=str(writer.root/"work"),TMPDIR=str(writer.root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(b.DEV))
            yield dict(writer=writer,state=state,ctx=ctx,fixture=fixture,hook=hook,proc=proc,selector=selector,records=records,env=env,clock=clock,cleanup_events=cleanup_events)

    def test_normal_owner_schema(self):
        cases,_,_,_=self.normal_owner_data()
        indices=[0]+[next(i for i,c in enumerate(cases) if c["action"]==action) for action in ("cycle","cancel-before","guardian-kill")]
        for index in indices:
            cases,ctx,_,value=self.normal_owner_data(index)
            parse=lambda v:b.guardian_normal_envelope(b.guardian_normal_encode(v),ctx,cases,1,value["fixtureHash"],111,101,7)
            self.assertEqual(parse(value),value)
            for key in ("terminal","registeredEngine","engine","children","resources"):
                changed=json.loads(json.dumps(value)); changed.pop(key)
                self.reject("reap_unproved",parse,changed)
            for key in ("v","generation","caseIndex"):
                changed=json.loads(json.dumps(value)); changed[key]=True; self.reject("reap_unproved",parse,changed)
            changed=json.loads(json.dumps(value)); changed["s"]["status"]=True; self.reject("reap_unproved",parse,changed)
            if value["terminal"] is not None:
                for field in ("pid","parent","uid","group","session","seconds","micros","status"):
                    changed=json.loads(json.dumps(value)); changed["terminal"]["guardian"][field]+=1
                    if field=="status":
                        if changed["engine"] is not None: changed["engine"]["terminalHash"]=b.digest(b.guardian_normal_encode(changed["terminal"],8192))
                        self.assertEqual(parse(changed),changed)
                    else: self.reject("reap_unproved",parse,changed)
                for bad in (True,-1,1<<32):
                    changed=json.loads(json.dumps(value)); changed["terminal"]["guardian"]["status"]=bad; self.reject("reap_unproved",parse,changed)
            self.assertEqual(b.guardian_normal_json(b.guardian_normal_encode("a"*256),16384),"a"*256)
            self.reject("reap_unproved",b.guardian_normal_json,b.guardian_normal_encode("a"*257),16384)
            duplicate=b.guardian_normal_encode(value).replace(b'"v":1',b'"v":1,"v":1')
            self.reject("reap_unproved",b.guardian_normal_json,duplicate,16384)
            changed=json.loads(json.dumps(value)); changed["children"][0]["drain"]["eof"]=[]; self.reject("reap_unproved",parse,changed)
            changed=json.loads(json.dumps(value)); changed["resources"][0]["errno"]=errno.EIO; self.reject("reap_unproved",parse,changed)
            if value["engine"] and value["terminal"] is not None:
                changed=json.loads(json.dumps(value)); changed["engine"]["terminalHash"]="0"*64; self.reject("reap_unproved",parse,changed)
                changed=json.loads(json.dumps(value)); changed["registeredEngine"]["status"]+=1; self.reject("reap_unproved",parse,changed)
            if value["terminal"] is None and cases[index]["engine"]:
                changed=json.loads(json.dumps(value)); changed["children"][0]["wait"]["status"]=0; self.reject("reap_unproved",parse,changed)
                changed=json.loads(json.dumps(value)); changed["engine"]["samples"][1]["at_ms"]=109; self.reject("reap_unproved",parse,changed)

    def test_normal_owner_capture_receipt(self):
        with self.normal_capture_fixture() as x:
            writer,hook=x["writer"],x["hook"]
            text=b.capture([str(writer.root/"bin/guardian"),"supervisor",str(writer.root),hook.token,"1","0","115"],writer.root,x["env"],120,15,x["records"],Mock(cancelled=False),hook,writer,normal_end=115)
            rec=x["records"][0]; self.assertEqual(writer.state,"UNEXPOSED"); self.assertIsInstance(hook.wait_receipt,b.NormalOwnerWaitReceipt)
            self.assertIs(hook.wait_receipt.proc,x["proc"]); self.assertEqual(hook.wait_receipt.status,0); self.assertTrue(hook.fd_closed_proved)
            self.assertEqual(len(hook._closed),3); x["proc"].wait.assert_called_once()
            for stream in (x["proc"].stdout,x["proc"].stderr): stream.close.assert_called_once()
            x["selector"].close.assert_called_once(); self.assertEqual(json.loads(text)["normal_owner"],rec["normal_owner"])
            self.assertEqual(hook.publish(rec),rec["normal_owner"])
            self.reject("reap_unproved",hook.publish,dict(rec)); self.reject("reap_unproved",hook.publish,rec,b"{}\n")
            rec["exit"]=9; self.reject("reap_unproved",hook.publish,rec)

    def test_normal_owner_capture_failures(self):
        for fault in ("spawn","wait","stdout-close","stderr-close","selector-close","no-report","blocked"):
            with self.normal_capture_fixture(fault) as x:
                w,h=x["writer"],x["hook"]
                with self.assertRaises(b.Reject): b.capture([str(w.root/"bin/guardian")],w.root,x["env"],120,15,x["records"],Mock(cancelled=False),h,w,normal_end=115)
                self.assertEqual(w.state,"BLOCKED"); self.assertIsNone(w._normal_completion); self.assertEqual(len(w.ledger),1)
                if fault!="spawn":
                    for stream in (x["proc"].stdout,x["proc"].stderr): stream.close.assert_called_once()
                    x["selector"].close.assert_called_once()
                if fault.endswith("close"): self.assertFalse(h.fd_closed_proved); self.assertTrue(h.close_errors)
                if fault in ("no-report","blocked"): self.assertTrue(x["records"][0]["reaped"])

        for fault in ("timeout","timeout-unreapable"):
            with self.normal_capture_fixture(fault,prepare=False) as x:
                w=x["writer"]; runner=b.GuardianFixtureEpochRunner(w,130)
                with self.assertRaises(b.Reject): runner.run(0,1,x["fixture"],115,x["records"],Mock(cancelled=False))
                rec=x["records"][0]; events=x["cleanup_events"]; group=[e for e in events if e[0]=="group-signal"]
                self.assertEqual([e[2] for e in group],[signal.SIGTERM,signal.SIGKILL])
                self.assertEqual([e[1] for e in group],[111,113]); self.assertTrue(all(e[3] is x["proc"] for e in group))
                direct=[e for e in events if e[0]=="direct-signal"]
                self.assertEqual([(e[1],e[2]) for e in direct],[(113,signal.SIGKILL)])
                waits=[e for e in events if e[0]=="wait"]; self.assertEqual(len(waits),1)
                self.assertIs(waits[0][3],x["proc"]); self.assertLessEqual(waits[0][1]+waits[0][2],115)
                self.assertTrue(all(100<=e[1]<=115 for e in events)); self.assertLessEqual(x["clock"][0],115)
                self.assertEqual(w.state,"BLOCKED"); self.assertEqual(len(w.ledger),1); self.assertIsNone(w._normal_completion)
                self.assertEqual(runner._epochs,0); self.assertIsNone(runner._completion)
                self.assertNotIn("normal_owner",rec); self.assertNotIn("fixture_writer",rec)
                for stream in (x["proc"].stdout,x["proc"].stderr): stream.close.assert_called_once()
                x["selector"].close.assert_called_once(); self.assertTrue(rec["fd_closed"])
                if fault=="timeout":
                    self.assertTrue(rec["reaped"]); self.assertTrue(rec["drained"]); self.assertEqual(rec["ownership"],"released")
                    self.assertEqual(rec["exit"],-signal.SIGKILL); self.assertEqual(rec["primary_error"],"reap_unproved")
                    self.assertLess(waits[0][1],115); self.assertIsNone(w.hook.wait_receipt)
                    self.assertTrue(all(e[1]>=113 for e in events if e[0]=="read"))
                else:
                    self.assertFalse(rec["reaped"]); self.assertFalse(rec["drained"]); self.assertEqual(rec["ownership"],"ambiguous")
                    self.assertIsNone(rec["exit"]); self.assertEqual(waits[0][1:3],(115,0)); self.assertIsNone(w.hook.wait_receipt)
                before=list(x["state"]["events"]); count=len(events)
                with self.assertRaises(b.Reject): runner.run(0,2,x["fixture"],115,x["records"],Mock(cancelled=False))
                self.assertEqual(before,x["state"]["events"]); self.assertEqual(count,len(events)); self.assertEqual(len(w.ledger),1)

    def test_normal_owner_restore_linkage(self):
        with self.normal_capture_fixture() as x:
            w,h=x["writer"],x["hook"]
            self.reject("cleanup",w.rollback_unexposed) if w.state=="EXPOSED" else None
            self.reject("cleanup",w.restore_normal,h,{})
            self.assertEqual(w.state,"BLOCKED"); self.assertIsNone(w._normal_completion)
        with self.normal_capture_fixture("restore") as x:
            w,h=x["writer"],x["hook"]
            # Fault restoration after actual captured S closure, retaining the same nominal receipt.
            with self.assertRaises(b.Reject): b.capture([str(w.root/"bin/guardian")],w.root,x["env"],120,15,x["records"],Mock(cancelled=False),h,w,normal_end=115)
            self.assertEqual(w.state,"BLOCKED"); self.assertTrue(w.errors); self.assertIsNone(w._normal_completion)
            self.assertNotIn("fixture_writer",x["records"][0])

    def test_normal_epoch_order_and_nonce(self):
        with self.normal_capture_fixture(prepare=False) as x:
            w=x["writer"]; runner=b.GuardianFixtureEpochRunner(w,130)
            first=runner.run(0,1,x["fixture"],115,x["records"],Mock(cancelled=False))
            self.assertEqual(first["epoch"],1); self.assertEqual(len(w.ledger),1); self.assertIs(runner._completion,w._normal_completion)
            before=list(x["state"]["events"])
            with self.assertRaises(b.Reject): runner.run(0,1,x["fixture"],115,x["records"],Mock(cancelled=False))
            self.assertEqual(before,x["state"]["events"]); self.assertEqual(len(w.ledger),1); self.assertTrue(runner._blocked)
        with self.normal_capture_fixture(prepare=False) as x:
            w=x["writer"]; runner=b.GuardianFixtureEpochRunner(w,130)
            runner.run(0,1,x["fixture"],115,x["records"],Mock(cancelled=False))
            old=bytes.fromhex(w.baseline_bytes.hex()); first_nonce=w.ledger[-1]
            second=runner.run(0,2,x["fixture"],115,x["records"],Mock(cancelled=False))
            self.assertNotEqual(first_nonce,second["nonce"]); self.assertEqual(len(w.ledger),2)
            self.assertEqual(x["state"]["files"]["config/fixture.json"]["raw"],old)
            self.assertEqual(len(x["records"]),2); self.assertFalse(second["restartComplete"])

    def test_normal_epoch_deadlines(self):
        for end in (100,116,float("inf"),True):
            with self.normal_capture_fixture(prepare=False) as x:
                runner=b.GuardianFixtureEpochRunner(x["writer"],115); before=list(x["state"]["events"])
                with self.assertRaises(b.Reject): runner.run(0,1,x["fixture"],end,x["records"],Mock(cancelled=False))
                self.assertEqual(before,x["state"]["events"]); self.assertFalse(x["records"]); self.assertFalse(x["writer"].ledger)
        with self.normal_capture_fixture() as x:
            w,h=x["writer"],x["hook"]
            self.reject("cleanup",lambda:b.capture([str(w.root/"bin/guardian")],w.root,x["env"],130,15,x["records"],Mock(cancelled=False),h,w,normal_end=116))
            self.assertEqual(w.state,"ACTIVE_UNEXPOSED"); x["proc"].wait.assert_not_called()
        with self.normal_capture_fixture(prepare=False) as x:
            runner=b.GuardianFixtureEpochRunner(x["writer"],115); runner.package_end=130
            self.reject("cleanup",runner._deadline,115); self.assertEqual(x["writer"].end,115)

    def test_normal_epoch_restart_births(self):
        with self.normal_capture_fixture(prepare=False) as x:
            runner=b.GuardianFixtureEpochRunner(x["writer"],130)
            index=next(i for i,c in enumerate(x["writer"].cases) if c["action"]=="restart")
            _,_,_,one=self.normal_owner_data(index,1); runner._fresh(index,1,one)
            two=json.loads(json.dumps(one)); two["registeredEngine"]["status"]+=1
            self.reject("reap_unproved",runner._fresh,index,2,two)
            two["registeredEngine"]["seconds"]+=1; runner._fresh(index,2,two)
            self.reject("reap_unproved",runner._fresh,index,2,two)
            three=json.loads(json.dumps(two)); three["registeredEngine"]["micros"]+=1; runner._fresh(index,3,three)
            self.assertEqual(runner._births[index][0],3)
            # A fresh generation is source-checked; synthetic birth mutations do not qualify native restart.
            self.assertEqual(runner._epochs,0); self.assertFalse(x["records"])

    def test_normal_epoch_partial_failures(self):
        for fault in ("spawn","blocked","stdout-close"):
            with self.normal_capture_fixture(fault,prepare=False) as x:
                w=x["writer"]; runner=b.GuardianFixtureEpochRunner(w,130)
                with self.assertRaises(b.Reject): runner.run(0,1,x["fixture"],115,x["records"],Mock(cancelled=False))
                self.assertEqual(len(w.ledger),1); self.assertEqual(w.state,"BLOCKED"); self.assertTrue(runner._blocked)
                before=list(x["state"]["events"])
                with self.assertRaises(b.Reject): runner.run(0,2,x["fixture"],115,x["records"],Mock(cancelled=False))
                self.assertEqual(before,x["state"]["events"]); self.assertIsNone(runner._completion)
        with self.normal_capture_fixture(prepare=False) as x:
            runner=b.GuardianFixtureEpochRunner(x["writer"],130); runner.writer=Mock()
            self.reject("cleanup",runner._deadline,115); self.assertEqual(x["writer"].state,"UNEXPOSED")


    def publication_data(self, kind="compiler"):
        cases,ctx,fixture,_,raw=self.fixture_input_data(); root=Path("/private/tmp/easynet-qb-guardian-"+ctx["packageToken"])
        chain=[dict(path=p,dev=1,inode=i+1,uid=0 if i<3 else 7,mode=stat.S_IFDIR|0o700) for i,p in enumerate(("/","/private","/private/tmp",str(root)))]
        entries=[]; pins={a["path"]:a for a in chain}; counter=[10]
        def entry(path,raw=None,mode=None):
            counter[0]+=1; parent=root/Path(path).parent; ancestors=[a for a in chain]
            cursor=root
            for part in Path(path).parent.parts:
                cursor=cursor/part; absolute=str(cursor)
                if absolute not in {a["path"] for a in ancestors}: ancestors.append(pins[absolute])
            e=dict(path=path,type="directory" if raw is None else "regular",dev=1,inode=counter[0],uid=7,
                mode=(stat.S_IFDIR|0o700 if raw is None else stat.S_IFREG|0o600) if mode is None else mode,ancestors=ancestors)
            if raw is None: pins[str(root/path)]={"path":str(root/path),**{k:e[k] for k in ("dev","inode","uid","mode")}}
            else: e.update(size=len(raw),sha256=b.digest(raw))
            return e
        for name in ("bin","config","profiles","tmp","module-cache","src","work"): entries.append(entry(name))
        sources={name:b.digest(b"source") for name in ("Lifecycle.swift","Guardian.swift","GuardianTests.swift")}
        for name in sources: entries.append(entry("src/"+name,b"source"))
        before=dict(entries=entries,links={e["path"]:dict(dev=e["dev"],inode=e["inode"],nlink=1) for e in entries if e["type"]=="regular"})
        additions=[entry("bin/guardian",b"binary",stat.S_IFREG|0o700),entry("tmp/log",b"cache"),entry("module-cache/data",b"cache")]
        after=json.loads(json.dumps(before)); after["entries"]+=additions
        after["links"].update({e["path"]:dict(dev=e["dev"],inode=e["inode"],nlink=1) for e in additions})
        templates={k:"candidate-"+k for k in ("engineConfig","guardian","host","echo","engine","helper")}
        manifest=dict(schema=1,kind="guardian-publication-v1",root=str(root),caseToken=ctx["caseToken"],generation=1,index=0,
            fixtureSha256=b.digest(raw),contextSha256=b.digest(b.guardian_normal_encode(ctx)),templates=templates,
            probes=[dict(index=i,name=c["name"]) for i,c in enumerate(cases) if not c["engine"]])
        env=dict(HOME=str(root/"work"),TMPDIR=str(root/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(b.DEV),SDKROOT=str(b.SDK))
        return dict(root=root,cases=cases,ctx=ctx,fixture=fixture,raw=raw,before=before,after=after,entry=entry,pins=pins,
            sources=sources,identity=dict(path=str(b.SWIFT),hash_path=str(b.SWIFT),version="injected compiler",sha256="b"*64,size=10),manifest=manifest,env=env,kind=kind)

    def publication_io_fixture(self, fault=None, shared=None):
        x=self.publication_data(); state=shared if shared is not None else dict(files={},handles={},nextfd=40,inode=100,events=[],closes=[],clock=100.0,fault=fault,counts={})
        self.assertEqual(set(state),set(("files","handles","nextfd","inode","events","closes","clock","fault","counts")))
        directories={e["path"]:e for e in x["before"]["entries"] if e["type"]=="directory"}
        for e in x["before"]["entries"]:
            if e["type"]=="regular": state["files"].setdefault(e["path"],dict(entry=json.loads(json.dumps(e)),raw=b"source"))
        def event(op):
            state["events"].append(op); state["counts"][op]=state["counts"].get(op,0)+1
            if state["fault"]=="deadline" and op=="write": state["clock"]=116
            if state["fault"]==op and state["counts"][op]==1: raise RuntimeError("injected "+op)
        def key(name,dir_fd=None):
            if dir_fd is not None: name=Path(state["handles"][dir_fd]["path"])/str(name)
            p=Path(name); return str(p.relative_to(x["root"])) if p!=x["root"] and x["root"] in p.parents else str(p)
        def metadata(path):
            if path in directories: e=directories[path]; size=0; links=2
            elif path in x["pins"]: e=x["pins"][path]; size=0; links=2
            else:
                if path in ("config/fixture.json","config/case.json","config/engine.json") and path not in state["files"]:
                    raise FileNotFoundError(errno.ENOENT,"owned named slot absent",path)
                item=state["files"][path]; e=item["entry"]; size=len(item["raw"]); links=item.get("links",1)
            info=Mock(st_dev=e["dev"],st_ino=e["inode"],st_uid=e["uid"],st_mode=e["mode"],st_size=size,st_nlink=links)
            info.__eq__=lambda self,other:all(getattr(self,k)==getattr(other,k) for k in ("st_dev","st_ino","st_uid","st_mode","st_size","st_nlink"))
            return info
        def snapshot(root,end):
            event("snapshot"); items=list(directories.values())
            for item in state["files"].values():
                e=json.loads(json.dumps(item["entry"])); e.update(size=len(item["raw"]),sha256=b.digest(item["raw"])); items.append(e)
            return dict(entries=json.loads(json.dumps(items)),links={e["path"]:dict(dev=e["dev"],inode=e["inode"],nlink=state["files"][e["path"]].get("links",1)) for e in items if e["type"]=="regular"})
        def open_file(name,flags,mode=0o600,dir_fd=None):
            event("open"); path=key(name,dir_fd)
            if flags & os.O_CREAT:
                self.assertTrue(flags & os.O_EXCL and flags & os.O_NOFOLLOW); self.assertNotIn(path,state["files"])
                e=x["entry"](path,b""); state["files"][path]=dict(entry=e,raw=b"")
            elif path not in directories and path not in state["files"] and path not in x["pins"]: raise FileNotFoundError(path)
            fd=state["nextfd"]; state["nextfd"]+=1; state["handles"][fd]=dict(path=path,at=0); return fd
        def write(fd,raw):
            event("write"); f=state["files"][state["handles"][fd]["path"]]; n=min(3,len(raw)); f["raw"]+=raw[:n]; return n
        def read(fd,cap):
            event("read"); handle=state["handles"][fd]; raw=state["files"][handle["path"]]["raw"]; at=handle["at"]; data=raw[at:at+cap]; handle["at"]+=len(data); return data
        def close(fd):
            self.assertIn(fd,state["handles"]); state["handles"].pop(fd); state["closes"].append(fd); event("close")
        def unlink(path,dir_fd=None): event("unlink"); del state["files"][key(path,dir_fd)]
        def chmod(fd,mode):
            event("fchmod"); state["files"][state["handles"][fd]["path"]]["entry"]["mode"]=stat.S_IFREG|mode
        api=b.GuardianPublicationIO(); api.clock=lambda:state["clock"]; api.getuid=lambda:7; api.snapshot=snapshot; api.open=open_file
        api.stat=lambda name,dir_fd=None,follow_symlinks=False:(event("stat") or metadata(key(name,dir_fd)))
        api.fstat=lambda fd:(event("fstat") or metadata(state["handles"][fd]["path"]))
        api.read=read; api.write=write; api.close=close; api.fsync=lambda fd:event("fsync"); api.unlink=unlink; api.fchmod=chmod
        x.update(io=api,state=state,snapshot=snapshot,metadata=metadata,directories=directories); return x

    def publication_capture_fixture(self, fault=None, shared=None):
        x=self.publication_io_fixture(shared=shared); clock=x["state"]; proc=Mock(pid=111,returncode=None); selector=Mock(); active={}; disposed=[False]; events=[]
        controller=b.GuardianPublicationController(x["root"],x["env"],x["sources"],x["identity"],130,x["io"])
        controller.state="COMPILING"
        argv=[str(b.SWIFT),"fixed"]
        with patch.object(b.time,"monotonic",side_effect=lambda:clock["clock"]): hook=b.GuardianPublicationHook(controller,"compiler",argv,x["env"],115)
        controller.hook=hook
        for i,name in enumerate(("stdout","stderr")):
            stream=Mock(closed=False); stream.fileno.return_value=30+i
            def close(stream=stream,name=name):
                events.append(name+"-close")
                if fault==name+"-close": raise RuntimeError("injected stream")
                stream.closed=True
            stream.close.side_effect=close; setattr(proc,name,stream)
        def wait(**kw):
            events.append("wait")
            if fault=="wait": raise b.subprocess.TimeoutExpired("injected",kw["timeout"])
            proc.returncode=9 if fault in ("nonzero","timeout") else 0; return proc.returncode
        proc.wait.side_effect=wait
        selector.register.side_effect=lambda stream,_,i:active.__setitem__(stream.fileno(),Mock(fileobj=stream,data=i))
        selector.unregister.side_effect=lambda stream:active.pop(stream.fileno())
        def select(timeout):
            clock["clock"]=round(clock["clock"]+timeout,10)
            if fault=="timeout": return []
            return [(k,None) for k in list(active.values())]
        selector.select.side_effect=select; selector.get_map.side_effect=lambda:None if disposed[0] else active
        def close_selector():
            events.append("selector-close"); disposed[0]=True
            if fault=="selector-close": raise RuntimeError("injected selector")
        selector.close.side_effect=close_selector
        patches=[patch.object(b.time,"monotonic",side_effect=lambda:clock["clock"]),patch.object(b.selectors,"DefaultSelector",return_value=selector),
            patch.object(b.subprocess,"Popen",side_effect=OSError(errno.EAGAIN,"spawn") if fault=="spawn" else None,return_value=proc),
            patch.object(b.os,"getpgid",return_value=111),patch.object(b.os,"getsid",return_value=111),patch.object(b.signal,"getsignal",return_value=signal.SIG_DFL),
            patch.object(b.os,"set_blocking",side_effect=RuntimeError("setup") if fault=="setup" else None),patch.object(b.os,"read",return_value=b""),
            patch.object(b.os,"killpg",side_effect=lambda *args:events.append("group-signal")),patch.object(b.os,"kill",side_effect=lambda *args:events.append("direct-signal"))]
        x.update(controller=controller,hook=hook,argv=argv,proc=proc,selector=selector,events=events,patches=patches,records=[]); return x

    def test_publication_capture_receipt(self):
        x=self.publication_capture_fixture()
        with contextlib.ExitStack() as stack:
            for p in x["patches"]: stack.enter_context(p)
            b.capture(x["argv"],x["root"],x["env"],130,120,x["records"],Mock(cancelled=False),x["hook"],publication_end=115)
            h=x["hook"]; self.assertIs(h.wait_receipt.proc,x["proc"])
            receipt=h.wait_receipt; copied=b.PublicationWaitReceipt.__new__(b.PublicationWaitReceipt); copied.__dict__.update(receipt.__dict__)
            h.wait_receipt=copied; self.reject("reap_unproved",h.consume,"compiler"); h.wait_receipt=receipt
            self.assertEqual(h.consume("compiler"),(b"",b""))
            self.reject("reap_unproved",h.consume,"compiler")
        self.assertEqual(x["events"], ["wait","stdout-close","stderr-close","selector-close"])
        x=self.publication_capture_fixture()
        with contextlib.ExitStack() as stack:
            for p in x["patches"]: stack.enter_context(p)
            self.reject("cleanup",lambda:b.capture(x["argv"],x["root"],x["env"],130,120,[],Mock(cancelled=False),x["hook"],publication_end=114))
            x["proc"].wait.assert_not_called()
            self.reject("reap_unproved",b.PublicationWaitReceipt,x["hook"],Mock(returncode=0),0,x["hook"]._authority)

    def test_compiler_publication_namespace(self):
        x=self.publication_data(); transition=b.guardian_compiler_transition
        self.assertEqual(transition(x["before"],x["after"],x["root"],7),x["after"])
        for fault in ("mutation","outside","parent","link","bool","mode","special","missing","size"):
            after=json.loads(json.dumps(x["after"])); output=next(e for e in after["entries"] if e["path"]=="bin/guardian")
            if fault=="mutation": after["entries"][0]["inode"]+=1
            if fault=="outside": output["path"]="bin/other"
            if fault=="parent": output["ancestors"][-1]["path"]=str(x["root"] / "profiles")
            if fault=="link": after["links"]["bin/guardian"]["nlink"]=2
            if fault=="bool": output["inode"]=True
            if fault=="mode": output["mode"]=stat.S_IFREG|0o755
            if fault=="special": output["mode"]=stat.S_IFIFO|0o600
            if fault=="missing": after["entries"].remove(output)
            if fault=="size": output["size"]=33554433
            with self.assertRaises(b.Reject): transition(x["before"],after,x["root"],7)
        before=json.loads(json.dumps(x["before"])); before["entries"].append(x["after"]["entries"][-1])
        self.reject("unplanned-publication",b.guardian_compiler_transition_preflight,before,x["root"],7)

        nested=json.loads(json.dumps(x["after"]))
        additions=[x["entry"]("module-cache/one"),x["entry"]("module-cache/one/two"),x["entry"]("module-cache/one/two/data",b"nested")]
        nested["entries"]+=additions
        nested["links"][additions[-1]["path"]]=dict(dev=1,inode=additions[-1]["inode"],nlink=1)
        self.assertEqual(transition(x["before"],nested,x["root"],7),nested)
        for fault in ("cache-exec","tmp-exec","parent","parent-link","inode-bool","link-bool","duplicate","hardlink"):
            bad=json.loads(json.dumps(nested)); leaf=bad["entries"][-1]
            if fault in ("cache-exec","tmp-exec"):
                path="module-cache/data" if fault=="cache-exec" else "tmp/log"
                next(e for e in bad["entries"] if e["path"]==path)["mode"]=stat.S_IFREG|0o700
            if fault=="parent": leaf["ancestors"][-1]["inode"]+=1
            if fault=="parent-link": leaf["ancestors"][-1]["path"]=str(x["root"] / "module-cache/one/other")
            if fault=="inode-bool": bad["entries"][-2]["inode"]=True
            if fault=="link-bool": bad["links"][leaf["path"]]["nlink"]=True
            if fault=="duplicate": bad["entries"].append(json.loads(json.dumps(leaf)))
            if fault=="hardlink": leaf["inode"]=next(e for e in bad["entries"] if e["path"]=="tmp/log")["inode"]; bad["links"][leaf["path"]]["inode"]=leaf["inode"]
            with self.assertRaises(b.Reject): transition(x["before"],bad,x["root"],7)

    def test_compiler_publication_closure(self):
        for fault in ("nonzero","wait","timeout","spawn","setup","stdout-close","selector-close"):
            x=self.publication_capture_fixture(fault)
            with contextlib.ExitStack() as stack:
                for p in x["patches"]: stack.enter_context(p)
                with self.assertRaises(b.Reject): b.capture(x["argv"],x["root"],x["env"],130,120,x["records"],Mock(cancelled=False),x["hook"],publication_end=115)
            self.assertNotIn("publication",x["records"][-1]); self.assertFalse(x["hook"]._published)
            if fault!="spawn": self.assertIn("wait",x["events"]); self.assertEqual(x["events"].count("stdout-close"),1)

    def test_compiler_publication_identity_modes(self):
        live=self.publication_capture_fixture(); live["controller"].state="NEW"
        def compiler_spawn(*args,**kw):
            self.assertEqual(kw["umask"],0o077)
            self.assertEqual(args[0][-2:],["-o",str(live["root"] / "bin/guardian")])
            self.assertIn("-module-cache-path",args[0])
            output=live["entry"]("bin/guardian",b"binary",stat.S_IFREG|0o700)
            live["state"]["files"]["bin/guardian"]=dict(entry=output,raw=b"binary")
            return live["proc"]
        live["patches"][2]=patch.object(b.subprocess,"Popen",side_effect=compiler_spawn)
        with contextlib.ExitStack() as stack:
            for p in live["patches"]: stack.enter_context(p)
            manifest=live["controller"].compile(live["records"],Mock(cancelled=False),115)
            self.assertEqual(live["controller"].state,"COMPILED")
            self.assertEqual(next(e for e in manifest["entries"] if e["path"]=="bin/guardian")["mode"],stat.S_IFREG|0o700)
        self.assertEqual(live["events"],["wait","stdout-close","stderr-close","selector-close"])
        x=self.publication_io_fixture(); controller=b.GuardianPublicationController(x["root"],x["env"],x["sources"],x["identity"],130,x["io"])
        controller.state="COMPILED"
        self.reject("unplanned-publication",controller.compile,[],Mock(cancelled=False),115)
        for change in ({**x["env"],"SUDO_USER":"other"},{**x["env"],"HOME":"/other"}):
            self.reject("identity",b.GuardianPublicationController,x["root"],change,x["sources"],x["identity"],130,x["io"])
        bad=json.loads(json.dumps(x["after"])); bad["entries"][-1]["mode"]=stat.S_IFREG|0o644
        self.reject("cleanup",b.guardian_compiler_transition,x["before"],bad,x["root"],7)
        bad=json.loads(json.dumps(x["after"])); bad["entries"][-1]["inode"]=bad["entries"][-2]["inode"]
        self.reject("cleanup",b.guardian_compiler_transition,x["before"],bad,x["root"],7)

        for fault in (None,"fstat","fchmod","post-identity","close","invalid-close-return","primary-and-close"):
            model=self.publication_capture_fixture(); model["controller"].state="NEW"
            def spawn(*args,**kw):
                self.assertEqual(kw["umask"],0o077)
                e=model["entry"]("bin/guardian",b"binary",stat.S_IFREG|0o600)
                model["state"]["files"][e["path"]]=dict(entry=e,raw=b"binary"); return model["proc"]
            model["patches"][2]=patch.object(b.subprocess,"Popen",side_effect=spawn)
            if fault in ("fstat","fchmod","close"): model["state"]["fault"]=fault
            original_fstat=model["io"].fstat; original_close=model["io"].close; calls=[0]
            def fstat(fd):
                calls[0]+=1
                if fault=="primary-and-close": raise OSError(errno.EPERM,"primary fstat")
                info=original_fstat(fd)
                if fault=="post-identity" and calls[0]==2: info.st_ino+=1
                return info
            def close(fd):
                result=original_close(fd)
                if fault=="primary-and-close": raise RuntimeError("secondary close")
                return False if fault=="invalid-close-return" else result
            model["io"].fstat=fstat; model["io"].close=close
            with contextlib.ExitStack() as stack:
                for p in model["patches"]: stack.enter_context(p)
                stack.enter_context(patch.object(b.os,"getuid",return_value=7))
                if fault is None:
                    manifest=model["controller"].compile(model["records"],Mock(cancelled=False),115)
                    self.assertEqual(next(e for e in manifest["entries"] if e["path"]=="bin/guardian")["mode"],stat.S_IFREG|0o700)
                    frozen,legacy=model["controller"].compiler_inventories()
                    self.assertEqual(frozen,manifest["entries"]); self.assertEqual(len(legacy),len(frozen))
                    self.assertEqual(b.guardian_inventory_transition(frozen,json.loads(json.dumps(frozen))),frozen)
                    unknown=json.loads(json.dumps(frozen)); unknown.append(model["entry"]("tmp/unplanned",b"bad"))
                    self.reject("cleanup",b.guardian_inventory_transition,frozen,unknown)
                    self.reject("reap_unproved",model["controller"].compiler_inventories)
                else:
                    with self.assertRaises(b.Reject) as caught: model["controller"].compile(model["records"],Mock(cancelled=False),115)
                    proof=caught.exception.compiler_resource_evidence
                    self.assertEqual(model["controller"].state,"BLOCKED"); self.assertIsNone(model["controller"].compiler_manifest)
                    self.assertEqual(proof["closes"][0]["rc"],-1 if fault in ("close","invalid-close-return","primary-and-close") else 0)
                    if fault=="primary-and-close":
                        self.assertEqual(proof["primary"]["exception"],"PermissionError"); self.assertEqual(proof["primary"]["errno"],errno.EPERM)
            self.assertEqual(len(model["state"]["closes"]),1); self.assertFalse(model["state"]["handles"])
            self.assertTrue(model["records"][0]["reaped"]); self.assertIs(model["controller"].hook.wait_receipt.proc,model["proc"])
            self.assertEqual(len(model["controller"].compiler_resources),1)

    def test_profile_publication_manifest(self):
        x=self.publication_data("renderer"); manifest=x["manifest"]
        def validate(obj): return b.guardian_publication_manifest((json.dumps(obj,sort_keys=True,separators=(",",":"))+"\n").encode(),x["ctx"],x["cases"],1,manifest["fixtureSha256"],manifest["contextSha256"],x["root"])
        self.assertEqual(validate(manifest),manifest)
        for fault in ("generation","hash","nonce","template","unknown","probe","bool","overflow"):
            obj=json.loads(json.dumps(manifest))
            if fault=="generation": obj["generation"]=2
            if fault=="hash": obj["contextSha256"]="0"*64
            if fault=="nonce": obj["caseToken"]="0"*32
            if fault=="template": obj["templates"]["helper"]=False
            if fault=="unknown": obj["extra"]=1
            if fault=="probe": obj["probes"].pop()
            if fault=="bool": obj["probes"][0]["index"]=False
            if fault=="overflow": obj["templates"]["guardian"]="x"*8193
            self.reject("profile",validate,obj)
        for raw in (json.dumps(manifest).encode()+b"\n",b'{"schema":1,"schema":1}\n'):
            self.reject("profile",b.guardian_publication_manifest,raw,x["ctx"],x["cases"],1,manifest["fixtureSha256"],manifest["contextSha256"],x["root"])

    def test_profile_publication_transaction(self):
        for fault in (None,"open","fstat","write","fsync","read","close","deadline"):
            x=self.publication_io_fixture(fault); plan={p:b"profile\n" for p in b.guardian_publication_paths(x["cases"])}
            with patch.object(b.os,"getuid",return_value=7):
                if fault is None:
                    proof,after=x["io"].publish(x["root"],plan,115); self.assertEqual(len([e for e in after["entries"] if e["path"] in plan]),57)
                    self.assertFalse(proof["runtimeEligible"])
                else:
                    with self.assertRaises(b.Reject) as caught: x["io"].publish(x["root"],plan,115)
                    self.assertFalse(caught.exception.publication_evidence["runtimeEligible"])
            self.assertFalse(x["state"]["handles"]); self.assertEqual(len(x["state"]["closes"]),len(set(x["state"]["closes"])))
            if fault in ("write","fsync","read","close"): self.assertTrue("unlink" in x["state"]["events"])

    def test_probe_prepublication_consumer(self):
        x=self.publication_data("renderer"); plan=b.guardian_publication_paths(x["cases"])
        self.assertEqual(len([p for p in plan if p.startswith("profiles/probe-")]),52)
        self.assertEqual({v for p,v in plan.items() if p.startswith("profiles/probe-")},{"helper"})
        obj=json.loads(json.dumps(x["manifest"])); obj["probes"][0]["name"]="replacement"
        raw=(json.dumps(obj,sort_keys=True,separators=(",",":"))+"\n").encode()
        self.reject("profile",b.guardian_publication_manifest,raw,x["ctx"],x["cases"],1,obj["fixtureSha256"],obj["contextSha256"],x["root"])

    def test_publication_production_order(self):
        for fault in (None,"manifest","slots","renderer-close","partial-publish"):
            x=self.publication_capture_fixture(); controller=x["controller"]; controller.state="NEW"; events=[]; original_capture=b.capture
            fixture_entry=x["entry"]("config/fixture.json",x["raw"])
            x["state"]["files"][fixture_entry["path"]]=dict(entry=fixture_entry,raw=x["raw"])
            def compiler_spawn(*args,**kw):
                e=x["entry"]("bin/guardian",b"binary",stat.S_IFREG|0o700)
                x["state"]["files"][e["path"]]=dict(entry=e,raw=b"binary"); return x["proc"]
            x["patches"][2]=patch.object(b.subprocess,"Popen",side_effect=compiler_spawn)
            with contextlib.ExitStack() as stack:
                for p in x["patches"]: stack.enter_context(p)
                controller.compile(x["records"],Mock(cancelled=False),115)
                frozen,legacy=controller.compiler_inventories()
            self.assertEqual(x["events"],["wait","stdout-close","stderr-close","selector-close"])
            api=x["io"]
            def slot_stat(name,dir_fd=None,follow_symlinks=False):
                try: return api.stat(name,dir_fd=dir_fd,follow_symlinks=follow_symlinks)
                except KeyError as failure:
                    slot=None
                    if dir_fd is not None and x["state"]["handles"].get(dir_fd,{}).get("path")=="config" and str(name) in ("case.json","fixture.json"):
                        slot="config/"+str(name)
                    elif dir_fd is None:
                        slot=next((p for p in ("config/case.json","config/fixture.json") if str(name)==str(x["root"] / p)),None)
                    if slot is not None and failure.args==(slot,) and slot not in x["state"]["files"]:
                        raise FileNotFoundError(errno.ENOENT,"owned input slot absent",slot) from None
                    raise
            def slot_write(fd,raw):
                self.assertIn(fd,writer.owned)
                handle=x["state"]["handles"][fd]; path=handle["path"]
                self.assertIn(path,("config/case.json","config/fixture.json")); self.assertIsInstance(raw,bytes)
                x["state"]["events"].append("write"); x["state"]["counts"]["write"]=x["state"]["counts"].get("write",0)+1
                x["state"]["files"][path]["raw"]+=raw
                return len(raw)
            adapter=b.GuardianFixtureIO(getuid=api.getuid,open=api.open,fstat=api.fstat,stat=slot_stat,fchmod=api.fchmod,
                write=slot_write,read=api.read,close=api.close,fsync=api.fsync,unlink=api.unlink,
                snapshot=lambda root,end:api.snapshot(root,end)["entries"],check=api.check)
            writer=b.GuardianFixtureWriter(x["root"],x["cases"],x["ctx"]["packageToken"],frozen,x["raw"],7,115,adapter)
            renderer=self.publication_capture_fixture(shared=x["state"]); original_write=api.write; profile_writes=[0]
            def publication_write(fd,raw):
                path=x["state"]["handles"][fd]["path"]
                if path in b.guardian_publication_paths(writer.cases):
                    self.assertIn("renderer-closed",events)
                    self.assertIs(controller.hook.wait_receipt.proc,renderer["proc"])
                    if "B-publish" not in events: events.append("B-publish")
                if path.startswith("profiles/"):
                    profile_writes[0]+=1
                    if fault=="partial-publish" and profile_writes[0]==2: raise RuntimeError("partial publication")
                return original_write(fd,raw)
            api.write=publication_write
            def route(*args,**kw):
                hook=args[7]
                if type(hook) is b.GuardianPublicationHook:
                    events.append("renderer-start"); self.assertEqual(writer.state,"RENDER_HELD")
                    self.reject("cleanup",writer.arm,Mock())
                    manifest={**x["manifest"],"fixtureSha256":writer.active["slots"][0]["sha256"],"contextSha256":writer.active["slots"][1]["sha256"]}
                    if fault=="manifest": manifest["caseToken"]="0"*32
                    packet=(json.dumps(manifest,sort_keys=True,separators=(",",":"))+"\n").encode(); packets={30:[packet,b""],31:[b""]}
                    def read(fd,cap):
                        data=packets[fd][0][:cap]; packets[fd][0]=packets[fd][0][len(data):]
                        if not packets[fd][0]: packets[fd].pop(0)
                        return data
                    with contextlib.ExitStack() as stack:
                        for p in renderer["patches"]: stack.enter_context(p)
                        stack.enter_context(patch.object(b.os,"read",side_effect=read))
                        if fault=="renderer-close": renderer["proc"].stdout.close.side_effect=RuntimeError("injected renderer close")
                        result=original_capture(*args,**kw)
                    if fault=="slots": writer.active["slots"][0]["sha256"]="0"*64
                    events.append("renderer-closed"); return result
                events.append("normal-start"); self.assertEqual(controller.state,"PUBLISHED")
                paths=set(b.guardian_publication_paths(writer.cases))
                self.assertEqual(paths & {e["path"] for e in writer.baseline},paths)
                self.assertEqual(paths & {e["path"] for e in writer.current},paths)
                self.assertEqual(len([e for e in controller.published["events"] if e["op"]=="acquire"]),57)
                self.assertFalse(x["state"]["handles"])
                with self.normal_capture_fixture(writer=writer,prepare=False,shared=x["state"]): return original_capture(*args,**kw)
            with patch.object(b.time,"monotonic",side_effect=lambda:x["state"]["clock"]),patch.object(b.os,"getuid",return_value=7):
                runner=b.GuardianFixtureEpochRunner(writer,130)
                with patch.object(b,"capture",side_effect=route):
                    if fault is None:
                        result=runner.run(0,1,x["fixture"],115,[],Mock(cancelled=False),controller)
                        self.assertEqual(result["epoch"],1); self.assertEqual(events,["renderer-start","renderer-closed","B-publish","normal-start"])
                        self.assertEqual(writer.state,"UNEXPOSED"); self.assertFalse(result["runtimeEligible"])
                        paths=set(b.guardian_publication_paths(writer.cases)); actual=api.snapshot(writer.root,115)["entries"]
                        self.assertEqual(paths & {e["path"] for e in actual},paths)
                        self.assertEqual({e["path"] for e in actual},{e["path"] for e in writer.baseline})
                        self.assertNotIn("config/case.json",x["state"]["files"])
                        self.assertEqual(x["state"]["files"]["config/fixture.json"]["raw"],x["raw"])
                        receipt = writer._receipt()
                        packed = receipt["currentInventory"]
                        self.assertEqual(packed["encoding"], "ancestor-pool-v1")
                        self.assertLessEqual(len(json.dumps(receipt, sort_keys=True, separators=(",", ":")).encode()), 32768)
                        def decode(value):
                            expanded = b.guardian_receipt_inventory(value, writer.root, writer.uid)
                            b.require(json.dumps(expanded, sort_keys=True) == json.dumps(writer.current, sort_keys=True), "cleanup")
                            return expanded
                        self.assertEqual(decode(packed), writer.current)
                        # Inventory metadata only: no archive or vendor executable is opened.
                        extracted = json.loads(json.dumps(writer.current))
                        binary_entry = next(e for e in extracted if e["path"] == "bin/guardian")
                        extracted.extend([{**binary_entry, "path": "bin/sing-box", "size": 83818578, "sha256": "d" * 64},
                            {**binary_entry, "path": "bin/LICENSE", "mode": stat.S_IFREG | 0o644, "size": 791, "sha256": "a" * 64}])
                        extracted_packed = b.guardian_receipt_inventory(extracted, writer.root, writer.uid, True, pack=True)
                        self.assertEqual(b.guardian_receipt_inventory(extracted_packed, writer.root, writer.uid, True), extracted)
                        mutations = []
                        for change in (lambda v: v.update(extra=True),
                            lambda v: v["entries"][0].append(None),
                            lambda v: v["entries"][0][6].__setitem__(0, True),
                            lambda v: v["entries"][0][6].__setitem__(0, len(v["ancestors"])),
                            lambda v: v["entries"][0][6].reverse(),
                            lambda v: v["ancestors"].append(v["ancestors"][-1].copy()),
                            lambda v: v["ancestors"][0].__setitem__(2, v["ancestors"][0][2] + 1),
                            lambda v: v["entries"].reverse(),
                            lambda v: v["entries"][0].__setitem__(4, True)):
                            changed = json.loads(json.dumps(packed)); change(changed); mutations.append(changed)
                        for changed in mutations: self.reject("cleanup", decode, changed)
                        changed = json.loads(json.dumps(packed))
                        regular = next(row for row in changed["entries"] if row[1] == "regular")
                        regular[8] = "0" * 64; self.reject("cleanup", decode, changed)
                        # No caller option enables packing without the actual publication receipt.
                        with patch.object(writer, "_receipt_publication", None), patch.object(writer, "state", "UNEXPOSED"):
                            self.assertEqual(writer._receipt()["error"], "overflow")
                        ctx2 = b.guardian_case_contexts(writer.cases, writer.package, writer.ledger)[0]
                        fixture2 = {**x["fixture"], "nonce": ctx2["generations"][1]["nonce"]}
                        result2 = runner.run(0, 2, fixture2, 115, [], Mock(cancelled=False), controller)
                        self.assertEqual(result2["epoch"], 2); self.assertEqual(writer.state, "UNEXPOSED")
                        self.assertEqual(decode(writer._receipt()["currentInventory"]), writer.current)
                    else:
                        with self.assertRaises(b.Reject) as raised: runner.run(0,1,x["fixture"],115,[],Mock(cancelled=False),controller)
                        self.assertEqual(writer.state,"BLOCKED"); self.assertEqual(runner._epochs,0); self.assertNotIn("normal-start",events)
                        if fault != "partial-publish": self.assertFalse(set(b.guardian_publication_paths(writer.cases)) & set(x["state"]["files"]))
                        else:
                            evidence = raised.exception.publication_evidence
                            acquired = [e["path"] for e in evidence["events"] if e["op"] == "acquire"]
                            rolled_back = [e["path"] for e in evidence["events"] if e["op"] == "rollback"]
                            self.assertTrue(acquired); self.assertEqual(rolled_back, list(reversed(acquired)))
                            self.assertEqual(evidence["cleanup"], [])
                            self.assertTrue(all(e["rc"] == 0 for e in evidence["events"] if e["op"] == "close"))
                            self.assertFalse(set(b.guardian_publication_paths(writer.cases)) & set(x["state"]["files"]))
            self.assertEqual(len(writer.ledger), 2 if fault is None else 1)
            self.assertEqual(writer.ledger[0], x["fixture"]["nonce"]); self.assertFalse(x["state"]["handles"])
            self.assertEqual(len(x["state"]["closes"]),len(set(x["state"]["closes"])))

    def integrated_case_packet(self, writer, hook, c26=False):
        ctx=writer.active["ctx"]; index=ctx["caseIndex"]; generation=writer.active["generation"]; case=writer.cases[index]
        model_index=38 if index in (34,35) else index
        _,_,_,owner=self.normal_owner_data(model_index,generation,ctx,hook.fixture_hash if not c26 else writer.active["slots"][0]["sha256"])
        owner.update(v=2,caseIndex=index,caseName=case["name"],engineConfigHash=writer.active["slots"][2]["sha256"],controlChild=None)
        if index in (34,35):
            owner["children"]=owner["children"][:2]; owner["registeredEngine"]=owner["engine"]=None
            owner["resources"]=[dict(fd=fd,rc=0,errno=0) for c in owner["children"] for fd in c["drain"]["fds"]]
            raw=(f'{{"v":1,"v":1,"run":"{ctx["caseToken"]}","generation":1,"op":"start"}}\n' if index==34 else f'{{"v":1,"run":"{ctx["caseToken"]}","generation":2,"op":"start"}}\n').encode()
            owner["terminal"].update(engine=None,error="invalid_fixture",controlInputHash=b.digest(raw))
        if index==60: owner["children"][0]["birth"]["group"]=owner["children"][0]["birth"]["pid"]
        if owner["terminal"] is not None: owner["terminal"].update(v=2,controlInputHash=owner["terminal"].get("controlInputHash"))
        definitions={c["role"]:c for c in owner["children"]}
        if owner["registeredEngine"] is not None:
            owner["registeredEngine"]["seconds"]+=generation
            e=owner["terminal"]["engine"] if owner["terminal"] is not None else dict(birth=owner["registeredEngine"],resources=[])
            e["birth"]=owner["registeredEngine"]; definitions["E"]=e
        if index in (18,19,20,61):
            parent=definitions["helper"]["birth"]; child=dict(parent,pid=131,parent=parent["pid"],seconds=14)
            owner["controlChild"]=dict(birth=child,wait=dict(kind="direct_wait",pid=131,status=0),drain=dict(fds=[40,41],eof=[40,41],bytes=[0,0],closes=[dict(fd=f,rc=0,errno=0) for f in (40,41)]),
                writers=[dict(fd=f,rc=0,errno=0) for f in (7,8)],resources=[dict(kind="child-pipe",rc=0)])
        symbols=self.integrated_symbols(); manifests={}; current={}; ready=case["engine"] and index not in (45,46,48)
        for role,d in definitions.items():
            destinations=list(range(12 if c26 else 11)) if role=="G" else list(range(5 if role=="H" else 4 if role=="echo" else 3))
            launch=[[5 if fd==0 else ((7 if fd==1 else 8 if fd==2 else fd) if role=="E" else fd),100+fd,fd,symbols["fdType"]["vnode" if fd==0 else "pipe"],0,0] for fd in destinations]
            closed=[dict(fd=f,rc=0,errno=0) for f in (7,8)] if role=="G" and "E" in definitions else []
            manifests[role]=dict(birth=d["birth"],launch=launch,nullClose=[5,0,0],closed=closed,registeredRaw=None)
            d["resources"]=[dict(kind=f"map:{row[0]}:{row[1]}:{row[2]}:{'vnode-null' if row[2]==0 else 'pipe'}",rc=0) for row in launch]+[dict(kind="stdin-null:5",rc=0)]
            fds=[dict(fd=row[2],type=row[3]) for row in launch if row[2] not in {c["fd"] for c in closed}]; sockets=[]
            def socket(fd,label,local,remote):
                return dict(fd=fd,generation=1,family=201,type=202,protocol=203,kind=204,state=301 if label=="owned-listener" else 302,vflag=4,localRaw=local,remoteRaw=remote,**{"class":label})
            if role=="echo": sockets.append(socket(4,"owned-listener","7f0000010439","000000000000"))
            if role=="helper" and case["action"]=="listen-owned": sockets.append(socket(3,"owned-listener","7f0000010438","000000000000"))
            if role=="helper" and case["action"]=="connect-owned": sockets.append(socket(3,"echo-outbound","7f0000012af8","7f0000010439"))
            if ready:
                if role=="G": sockets.append(socket(12,"socks-inbound","7f0000012af8","7f0000010438"))
                if role=="E": sockets += [socket(3,"owned-listener","7f0000010438","000000000000"),socket(4,"socks-inbound","7f0000010438","7f0000012af8"),socket(5,"echo-outbound","7f0000012af9","7f0000010439")]
                if role=="echo": sockets.append(socket(5,"echo-inbound","7f0000010439","7f0000012af9"))
            fds += [dict(fd=s["fd"],type=101) for s in sockets]; fds.sort(key=lambda f:f["fd"])
            sample=dict(at_ms=int(b.time.monotonic()*1000)-20,birth=d["birth"],fds=fds,sockets=sockets)
            current[role]=[sample,dict(sample,at_ms=sample["at_ms"]+11)]
        if "E" in manifests:
            status=dict(v=2,run=ctx["caseToken"],generation=generation,state="starting",error="none",birth=definitions["E"]["birth"],reapOwner="unproved",bytes=[0,0],drained=False,exit=None,
                        launch=manifests["E"]["launch"],nullClose=[5,0,0],closed=[[7,0,0],[8,0,0]])
            manifests["E"]["registeredRaw"]=b.guardian_normal_encode(status,512).hex()
        if owner["terminal"] is not None and owner["terminal"]["engine"] is not None:
            owner["engine"]["terminalHash"]=b.digest(b.guardian_normal_encode(owner["terminal"],8192))
        profile_paths={"guardian":"profiles/guardian.sb","host-shim":"profiles/host.sb","engine":"profiles/engine.sb","echo":"profiles/echo.sb","helper":"profiles/probe-"+case["name"]+".sb"}
        roles={"G":"guardian","H":"host-shim","E":"engine","echo":"echo","helper":"helper"}
        profiles=hook.publication_controller.effect_authority(case)["profiles"] if not c26 else writer._model_controller.effect_authority(case)["profiles"]
        effects=dict(scope="CURRENT-plus-owned-denial-controls",profiles=profiles,current=current,files=dict(before={},after={}),fdCloses=owner["resources"],denials=[],fdManifest=manifests)
        if case["action"] in ("read-outside","write-outside","inherited-read","inherited-write","inherited-network","connect-wrong-port","connect-wrong-ip","connect-extra","connect-ipv6","connect-domain","connect-udp","connect-dns","listen-wrong-port"):
            effects["denials"] = [dict(name=case["name"],target=case["action"],rc=-1,errno=errno.EACCES,sentinelBytes=0,beforeHash="a"*64,afterHash="a"*64)]
        control=None
        if case["row"] in ("C09","C15","C20","C22","C29","C30","C31"):
            expected=b.guardian_control_measure(); observed=b.guardian_control_measure(); raw=b.guardian_normal_encode(dict(action=case["action"]))
            kind="injected-api"; child=None; subject=None; stage=case["action"]
            if case["row"]=="C09" or case["action"]=="early-engine":
                kind="inherited-child" if case["row"]=="C09" else "held-topology"; child=owner["controlChild"]; subject=definitions["helper"]["birth"]; stage="direct-child-closure"
                label="denial" if case["row"]=="C09" else "before-readiness"; expected.update(stage=label)
                observed.update(rc=-1 if case["row"]=="C09" else 0,errno=errno.EACCES if case["row"]=="C09" else 0,count=sum(child["drain"]["bytes"]),birth=child["birth"],stage=label)
            elif case["action"]=="early-guardian":
                kind="held-topology"; subject=definitions["helper"]["birth"]; stage="before-registration"; expected.update(stage=stage)
                observed.update(rc=definitions["helper"]["wait"]["status"],count=0,birth=subject,stage="direct-wait")
            elif case["row"]=="C15":
                kind="boundary-injection"; subject=definitions["G"]["birth"]; stage="control-parse"
                raw=(f'{"{"}"v":1,"v":1,"run":"{ctx["caseToken"]}","generation":1,"op":"start"{"}"}\n' if index==34 else f'{"{"}"v":1,"run":"{ctx["caseToken"]}","generation":2,"op":"start"{"}"}\n').encode()
                expected.update(stage="invalid_fixture"); observed.update(count=0,sha256=b.digest(raw),stage="invalid_fixture")
            elif case["row"]=="C20":
                kind="boundary-injection"; subject=owner["registeredEngine"]; stage="status-admission"
                raw=b.guardian_normal_encode(dict(v=2,run=ctx["caseToken"],generation=3,state="ready",error="none",birth=None,reapOwner="unproved",bytes=[0,0],drained=False,exit=None,launch=None,nullClose=None,closed=None),512)
                expected.update(stage="generation-refused"); observed.update(sha256=b.digest(raw),bytes=raw.hex(),stage="generation-refused")
            elif case["action"]=="occupied":
                kind="owned-mutation"; subject=owner["s"]; stage="owned-listener"; port=json.loads(bytes.fromhex(writer.active["slots"][0]["bytes"]))["socks_port"]
                endpoint="7f000001"+port.to_bytes(2,"big").hex(); raw=endpoint.encode()
                expected.update(count=port,stage="before-release"); observed.update(rc=0,count=port,birth=subject,stage="before-release",bytes=raw.hex())
                owner["terminal"]["error"]="readiness"; owner["terminal"]["engine"]["wait"]["status"]=1
                owner["engine"]["terminalHash"]=b.digest(b.guardian_normal_encode(owner["terminal"],8192))
            else:
                subject=definitions["helper"]["birth"]; expected.update(birth=subject,stage=case["action"])
                observed.update(errno=None if case["row"]=="C30" else errno.EIO,count=0,stage="identity" if case["row"]=="C30" else "reap_unproved" if case["action"]=="wait-error" else "cleanup")
                if case["row"]=="C30": observed.update(birth=owner["s"] if case["action"]=="unrelated" else dict(subject,micros=(subject["micros"]+1)%1000000))
            control=b.guardian_control_evidence(case["action"],kind,stage,raw,expected,observed,subject=subject,child=child)
        record=dict(schema=2,row=case["row"],name=case["name"],run=ctx["caseToken"],generation=generation,result="passed",error="none",state="ready" if ready else "idle",
                    births=[d["birth"] for d in definitions.values()],fds=[0,1,2],bytes=[0,0],reapOwner="guardian",drained=True,fdClosed=True,portsReusable=True,
                    profileHashes={r:p["hash"] for r,p in profiles.items()},reads=[],writes=[],execs=[],listeners=[],connections=[],filesBefore={},filesAfter={},outputLowerBound=False,
                    engineSpawns=1 if "E" in definitions else 0,signals=[],gui="not-run",effects=effects,controlEvidence=control)
        if c26:
            self._model_packet=dict(v=2,kind="c26-effects",run=ctx["caseToken"],generation=generation,caseIndex=index,fixtureHash=writer.active["slots"][0]["sha256"],contextHash=writer.active["slots"][1]["sha256"],engineConfigHash=writer.active["slots"][2]["sha256"],effects=effects)
            return self._model_packet
        self._model_packet = dict(schema=2,result="passed",tool=json.loads(hook.publication_controller._tool_current),cases=[record],expandedCases=[c["name"] for c in writer.cases],error="none",gaps=[],qualificationGaps=["synthetic-model-only"],externalEffects="trusted-vendor-not-denied",normal_owner=owner)
        return self._model_packet

    def integrated_model_chain(self, negatives=False, controls_observer=None):
        with patch.object(b.time,"monotonic",return_value=100.0):
            for deadline in (None, True, "115", 0, 100, 116, float("nan"), float("inf")):
                hook = b.GuardianCaptureHook.__new__(b.GuardianCaptureHook); hook.deadline = deadline; hook.close = Mock()
                self.reject("cleanup",b.capture,[],Path("/private/tmp/inert"),{},130,15,[],Mock(cancelled=False),hook)
                hook.close.assert_called_once_with()
        x=self.publication_capture_fixture(); state=x["state"]; api=x["io"]; controller=x["controller"]; controller.state="NEW"; original=b.capture
        snapshot = api.snapshot
        def ordered_snapshot(root, end):
            value = snapshot(root, end)
            value["entries"].sort(key=lambda entry:entry["path"])
            return value
        api.snapshot = ordered_snapshot
        entry=x["entry"]("config/fixture.json",x["raw"]); state["files"][entry["path"]]=dict(entry=entry,raw=x["raw"])
        def compiler(*args,**kw):
            e=x["entry"]("bin/guardian",b"binary",stat.S_IFREG|0o700); state["files"][e["path"]]=dict(entry=e,raw=b"binary"); return x["proc"]
        x["patches"][2]=patch.object(b.subprocess,"Popen",side_effect=compiler)
        with contextlib.ExitStack() as stack:
            for p in x["patches"]: stack.enter_context(p)
            controller.compile([],Mock(cancelled=False),115); frozen,_=controller.compiler_inventories()
        def slot_write(fd, raw):
            self.assertIn(fd, writer.owned)
            path = state["handles"][fd]["path"]
            self.assertIn(path, ("config/case.json", "config/fixture.json", "config/engine.json"))
            state["events"].append("write"); state["counts"]["write"] = state["counts"].get("write", 0) + 1
            state["files"][path]["raw"] += raw
            return len(raw)
        adapter=b.GuardianFixtureIO(getuid=api.getuid,open=api.open,fstat=api.fstat,stat=api.stat,fchmod=api.fchmod,write=slot_write,read=api.read,close=api.close,fsync=api.fsync,unlink=api.unlink,
            snapshot=lambda root,end:api.snapshot(root,end)["entries"],check=api.check)
        controller.platform=json.dumps(b.BASE,sort_keys=True,separators=(",",":"))
        writer=b.GuardianFixtureWriter(x["root"],x["cases"],x["ctx"]["packageToken"],frozen,x["raw"],7,125,adapter,schedule=b.GUARDIAN_SCHEDULE)
        def route(*args,**kw):
            hook=args[7] if len(args)>7 else None
            if type(hook) is b.GuardianNormalOwnerHook:
                with self.normal_capture_fixture(writer=writer,prepare=False,shared=state): return original(*args,**kw)
            fixture=self.publication_capture_fixture(shared=state)
            if type(hook) is b.GuardianPublicationHook:
                ctx=writer.active["ctx"]; manifest=dict(fixture["manifest"],schema=2,kind="guardian-publication-v2",caseToken=ctx["caseToken"],generation=writer.active["generation"],index=ctx["caseIndex"],
                    fixtureSha256=writer.active["slots"][0]["sha256"],contextSha256=writer.active["slots"][1]["sha256"],currentSymbols=self.integrated_symbols(),toolCloses=[dict(fd=19,rc=0,errno=0)])
                manifest["templates"]=dict(manifest["templates"],engineConfig=b.guardian_normal_encode(dict(inbounds=[dict(listen="127.0.0.1",listen_port=json.loads(bytes.fromhex(writer.active["slots"][0]["bytes"]))["socks_port"])]),32768).decode())
                manifest["tool"]=dict(identityMode="trusted-vendor-bootstrap",path="/usr/bin/sandbox-exec",identity=dict(dev=1,ino=2,uid=0,mode=stat.S_IFREG|0o755,size=4,mtime=0,nanos=0,ctime=0,cnanos=0),sha256="a"*64,requirement="anchor apple",identifier="injected",cdhash="ab",flags=0,platformIdentifier=None)
                packet=b.guardian_publication_record_bytes(manifest)+b"\n"; packets={30:[packet,b""],31:[b""]}
            elif hook is None:
                bad=writer.cases[writer.active["ctx"]["caseIndex"]]["action"] == "bad-config"
                packets={30:[b"invalid owned config\n",b""] if bad else [b""],31:[b""]}
                fixture["proc"].wait.side_effect=lambda **kw:(setattr(fixture["proc"],"returncode",1 if bad else 0) or (1 if bad else 0))
            else:
                packet=self.integrated_case_packet(writer,Mock(fixture_hash=writer.active["slots"][0]["sha256"]),c26=True)
                registration,ready,terminal=self.c26_transcript()
                for frame in (registration,ready,terminal):
                    frame["run"]=writer.active["ctx"]["caseToken"]; frame["generation"]=writer.active["generation"]
                    for role,manifest in packet["effects"]["fdManifest"].items(): frame["owners"][role]["birth"]=manifest["birth"]
                    for owner in frame["owners"].values():
                        for observation in owner["observations"]: observation["pid"] = owner["birth"]["pid"]
                    self.assertEqual(b.c26_frame(b.c26_encode(frame),writer.active["ctx"]["caseToken"],writer.active["generation"],111,101,7),frame)
                packets={30:[b.guardian_normal_encode(packet,65536),b""],31:[b""],hook.reg_r:[b.c26_encode(registration),b.c26_encode(ready),b""],hook.term_r:[b.c26_encode(terminal),b""]}
                fixture["proc"].wait.side_effect=lambda **kw:(setattr(fixture["proc"],"returncode",-signal.SIGKILL) or -signal.SIGKILL)
                fixture["patches"][3]=patch.object(b.os,"getpgid",side_effect=lambda pid:111 if pid==111 else (_ for _ in ()).throw(OSError(errno.ESRCH,"owned absent")))
                fixture["patches"][4]=patch.object(b.os,"getsid",side_effect=lambda pid:111 if pid==111 else (_ for _ in ()).throw(OSError(errno.ESRCH,"owned absent")))
            def read(fd,cap):
                if fd==getattr(hook,"term_r",None) and not hook.killed: raise BlockingIOError()
                queue=packets[fd]; raw=queue[0][:cap]; queue[0]=queue[0][len(raw):]
                if not queue[0]: queue.pop(0)
                return raw
            with contextlib.ExitStack() as stack:
                for p in fixture["patches"]: stack.enter_context(p)
                stack.enter_context(patch.object(b.os,"read",side_effect=read))
                return original(*args,**kw)
        def relative(path):
            p=Path(path); return str(p.relative_to(x["root"])) if p!=x["root"] and x["root"] in p.parents else str(p)
        directories=x["directories"]
        def rename(source,target):
            a,z=relative(source),relative(target)
            if a in directories:
                old=directories.pop(a); old["path"]=z; directories[z]=old; x["pins"][str(x["root"]/z)]={"path":str(x["root"]/z),**{k:old[k] for k in ("dev","inode","uid","mode")}}
            else:
                item=state["files"].pop(a); item["entry"]["path"]=z; state["files"][z]=item
        def mkdir(path,*args,**kw):
            name=relative(path); self.assertNotIn(name,directories); directories[name]=x["entry"](name)
        def lstat(path):
            name=relative(path)
            if name not in directories and name not in state["files"] and name not in x["pins"]: raise FileNotFoundError(errno.ENOENT,"owned absent",name)
            return api.stat(path,follow_symlinks=False)
        def symlink(target,path):
            name=relative(path); e=x["entry"](name,b"",stat.S_IFLNK|0o777); state["files"][name]=dict(entry=e,raw=b"")
        def exists(path,*args,**kw):
            try: lstat(path)
            except FileNotFoundError: return False
            return True
        def close(fd):
            if fd in state["handles"]: return api.close(fd)
            self.assertIn(fd,(20,21,22,23,24,25))
        def set_blocking(fd, blocking):
            self.assertIn(fd, (20,21,22,23,24,25)); self.assertIs(blocking, False)
        def os_write(fd, data):
            if fd == 25: return len(data)
            if fd in state["handles"] and state["handles"][fd]["path"] == "work/source-limit.swift":
                state["events"].append("write"); state["counts"]["write"] = state["counts"].get("write",0)+1
                state["files"]["work/source-limit.swift"]["raw"] += data
                return len(data)
            return api.write(fd,data)
        records=[]; outcomes=[]
        with contextlib.ExitStack() as stack:
            for target,name,kw in ((b.time,"monotonic",dict(side_effect=lambda:state["clock"])),(b.time,"sleep",dict(side_effect=lambda _:state.__setitem__("clock",state["clock"]+0.011))),
                (b.os,"getuid",dict(return_value=7)),(b.os,"getpid",dict(return_value=101)),(b.os,"pipe",dict(side_effect=lambda:next(channels))),
                (b.os,"close",dict(side_effect=close)),(b.os,"open",dict(side_effect=api.open)),(b.os,"fstat",dict(side_effect=api.fstat)),(b.os,"fsync",dict(side_effect=api.fsync)),
                (b.os,"write",dict(side_effect=os_write)), (b.os,"read",dict(side_effect=api.read)),(b.os,"rename",dict(side_effect=rename)),(b.os,"symlink",dict(side_effect=symlink))): stack.enter_context(patch.object(target,name,**kw))
            stack.enter_context(patch.object(Path,"lstat",lstat)); stack.enter_context(patch.object(Path,"stat",lambda path,*args,**kw:lstat(path))); stack.enter_context(patch.object(Path,"mkdir",mkdir)); stack.enter_context(patch.object(Path,"rmdir",lambda path:directories.pop(relative(path))))
            stack.enter_context(patch.object(Path,"unlink",lambda path,*args,**kw:api.unlink(path)))
            stack.enter_context(patch.object(Path,"exists",exists)); stack.enter_context(patch.object(Path,"is_symlink",lambda path:exists(path) and stat.S_ISLNK(lstat(path).st_mode)))
            stack.enter_context(patch.object(b.os,"set_blocking",side_effect=set_blocking))
            stack.enter_context(patch.object(b,"capture",side_effect=route)); channels=iter([(20,21),(22,23),(24,25)])
            runner=b.GuardianFixtureEpochRunner(writer,130); writer._model_controller=controller
            refused={"wrong-tool","wrong-platform","wrong-profile","wrong-engine","symlink","root-replacement","environment","argv","source-limit","report-limit","manifest-limit","bad-config"}
            for index,generation in b.guardian_epoch_schedule(writer.cases,b.GUARDIAN_SCHEDULE):
                if controls_observer is not None and writer.cases[index]["engine"]: continue
                ctx=b.guardian_case_contexts(writer.cases,writer.package,writer.ledger,schedule=b.GUARDIAN_SCHEDULE)[index]
                fixture=dict(x["fixture"],nonce=ctx["generations"][generation-1]["nonce"]); end=min(125,state["clock"]+15)
                action=writer.cases[index]["action"]; call=runner.run_c26 if action=="supervisor-death" else runner.run_refusal if action in refused else runner.run
                outcome=call(index,generation,fixture,end,records,Mock(cancelled=False),controller); outcomes.append(outcome)
                self.assertEqual(writer.state,"UNEXPOSED"); self.assertFalse(state["handles"]); self.assertIs(runner._completion,runner.closures[-1][1])
                if controls_observer is not None: controls_observer(runner,controller,index,generation,outcome)
                if negatives: self.integrated_packet_negatives(self._model_packet if call != runner.run_refusal else None,writer.cases[index],outcome,ctx,controller,end)
            count = 74 if controls_observer is None else 52
            self.assertEqual(len(outcomes),count); self.assertEqual(len(writer.ledger),count); self.assertEqual(len({(o["index"],o["generation"]) for o in outcomes}),count)
            self.assertEqual(len({o["index"] for o in outcomes}),70 if controls_observer is None else 52)
            self.assertEqual({kind for kind,proof in runner.closures},{"normal","c26","b-unexposed"} if controls_observer is None else {"normal","b-unexposed"})
            self.assertTrue(all(o["runtimeEligible"] is False for o in outcomes)); self.assertEqual(len(set(writer.ledger)),count)
            self.assertEqual({e["path"] for e in writer.current},{e["path"] for e in writer.baseline})
        return outcomes

    def integrated_packet_negatives(self,packet,case,outcome,ctx,controller,end):
        clone=lambda v:json.loads(json.dumps(v)); owner=outcome["owner"]
        if packet is None:
            record=owner; value=record["controlEvidence"]
        elif case["action"] == "supervisor-death": record=None; value=None
        else: record=packet["cases"][0]; value=record["controlEvidence"]
        if value is not None:
            authority=None if packet is None else controller.effect_authority(case)
            def control(v):
                r=clone(record); r["controlEvidence"]=v
                return b.guardian_control_validate(v,case,r if packet is None else owner,ctx,r,authority)
            control(value)
            for measure in ("expected","observed"):
                for key,original in value[measure].items():
                    if original is not None:
                        bad=clone(value); bad[measure][key]=None; self.reject("identity",control,bad)
            if value["subject"] is not None:
                bad=clone(value); bad["subject"]["seconds"]+=1; self.reject("identity",control,bad)
            if value["child"] is not None:
                bad=clone(value); bad["child"]["birth"]["seconds"]+=1; self.reject("identity",control,bad)
            bad=clone(value); bad["observed"]["stage"]="closed"; self.reject("identity",control,bad)
        if packet is None: return
        effects=packet["effects"] if case["action"] == "supervisor-death" else record["effects"]
        symbols=self.integrated_symbols(); births=[m["birth"] for m in effects["fdManifest"].values()]
        parse=lambda v:b.guardian_effects(v,case,births,symbols,owner,end,ctx["caseToken"],outcome["generation"],controller)
        parse(effects)
        for bad_end in (None, True, "130", 0, -1, float("nan"), float("inf")):
            self.reject("identity", b.guardian_effects, effects, case, births, symbols, owner, bad_end,
                ctx["caseToken"], outcome["generation"], controller)
        for pair in effects["current"].values():
            bad = clone(effects)
            role = next(role for role, samples in effects["current"].items() if samples is pair)
            bad["current"][role][0]["at_ms"] = int(end * 1000) + 1
            self.reject("identity", parse, bad)
        for role in effects["profiles"]:
            bad=clone(effects); bad["profiles"][role]["hash"]="0"*64; self.reject("profile",parse,bad)
            if record is not None:
                bad_record=clone(record); bad_record["profileHashes"][role]="0"*64; bad_record["effects"]["profiles"][role]["hash"]="0"*64
                self.reject("profile",parse,bad_record["effects"])
            for field in ("reads","writes","execs"):
                bad=clone(effects); bad["profiles"][role][field].append("/owned-unconfigured"); self.reject("profile",parse,bad)
        roles=list(effects["profiles"])
        if len(roles)>1:
            bad=clone(effects); bad["profiles"][roles[0]],bad["profiles"][roles[1]]=bad["profiles"][roles[1]],bad["profiles"][roles[0]]; self.reject("profile",parse,bad)
        if case["action"] == "supervisor-death":
            raw=b.guardian_normal_encode(packet,65536); self.assertEqual(b.guardian_normal_json(raw,65536),packet)
            downgraded=clone(packet); downgraded["v"]=1; self.reject("reap_unproved",b.guardian_normal_json,b.guardian_normal_encode(downgraded,65536),65536)
            for field,badraw in (("registeredRaw","a"*1026),("registeredRaw","g"*748),("foreign","a"*748)):
                bad=clone(packet); bad["effects"]["fdManifest"]["E"][field]=badraw
                self.reject("reap_unproved",b.guardian_normal_json,b.guardian_normal_encode(bad,65536),65536)
            for role in effects["fdManifest"]:
                bad=clone(effects); bad["fdManifest"][role]["birth"]["seconds"]+=1; self.reject("identity",parse,bad)
            bad=clone(effects)
            for role,other in (("H","echo"),("echo","H")):
                bad["fdManifest"][role]["birth"]=effects["fdManifest"][other]["birth"]
                for sample in bad["current"][role]: sample["birth"]=effects["fdManifest"][other]["birth"]
            self.reject("identity",parse,bad)
        if case["action"] == "cancel-before":
            bad=clone(effects); bad["fdManifest"]["E"]=clone(bad["fdManifest"]["G"]); bad["current"]["E"]=clone(bad["current"]["G"]); self.reject("identity",parse,bad)
        elif "E" in effects["current"]:
            bad=clone(effects); bad["fdManifest"].pop("E"); bad["current"].pop("E"); self.reject("identity",parse,bad)
        if case["action"] in ("cancel-before","cancel-ready","occupied"):
            bad=clone(effects)
            for sample in bad["current"]["echo"]:
                socket=dict(sample["sockets"][0],fd=63,state=302,localRaw="7f0000010439",remoteRaw="7f0000012af9",**{"class":"echo-inbound"})
                sample["sockets"].append(socket); sample["fds"].append(dict(fd=63,type=101))
            self.reject("identity",parse,bad)
        if "E" in effects["current"] and case["action"] not in ("cancel-ready","occupied"):
            for role in ("E","echo"):
                bad=clone(effects)
                for sample in bad["current"][role]:
                    listener=next(s for s in sample["sockets"] if s["class"]=="owned-listener"); extra=dict(listener,fd=63,localRaw="7f0000011234")
                    sample["sockets"].append(extra); sample["fds"].append(dict(fd=63,type=101))
                self.reject("identity",parse,bad)
            for role,field,raw in (("E","localRaw","7f0000011234"),("E","localRaw","7f0000020438"),("echo","localRaw","7f0000011234")):
                bad=clone(effects)
                for sample in bad["current"][role]: next(s for s in sample["sockets"] if s["class"]=="owned-listener")[field]=raw
                self.reject("identity",parse,bad)
            for label in ("echo-outbound","owned-listener"):
                bad=clone(effects)
                for sample in bad["current"]["G"]:
                    socket=sample["sockets"][0]; socket["class"]=label; socket["state"]=301 if label=="owned-listener" else 302
                self.reject("identity",parse,bad)

    def integrated_symbols(self):
        # Distinct inert labels, not Darwin ABI guesses. This fixture is never target evidence.
        return dict(fdType=dict(socket=101,pipe=102,vnode=103),family=dict(inet=201),type=dict(stream=202),
                    protocol=dict(tcp=203),kind=dict(tcp=204),state=dict(listen=301,established=302),vflag=dict(ipv4=4))

    def test_hosted_controls_permission_lineage(self):
        cases,_,_,_,_ = self.fixture_input_data(); encode = b.guardian_controls_bytes
        target = dict(baseline=b.BASE,compiler=dict(path=str(b.SWIFT),hash_path=str(b.SWIFT),version="inert",sha256="a"*64,size=4),
                      sdk=dict(path=str(b.SDK),Version="15.5.0",CanonicalName="macosx15.5",MaximumDeploymentTarget="15.5.0",sha256="b"*64,size=4))
        binding = dict(feature="a"*40,workflow="b"*64,controls_contract="c"*64,sources={},guest_remaining=1,controls_target_predicates=target)
        manifest = b.digest(encode(binding["sources"]))
        recipe = dict(sourceManifest=manifest,matrixSha256=b.GUARDIAN_MATRIX_SHA,schedule=b.GUARDIAN_SCHEDULE,
                      profilePaths=sorted(b.guardian_publication_paths(cases,True)),recipe="Guardian.swift/--prepare/v1")
        value = dict(schema=1,stage="controls",feature=binding["feature"],workflowSha256=binding["workflow"],sourceManifest=manifest,
            contractSha256=binding["controls_contract"],matrixSha256=b.GUARDIAN_MATRIX_SHA,schedule=b.GUARDIAN_SCHEDULE,
            names=[c["name"] for c in cases if not c["engine"]],recipeSha256=b.digest(encode(recipe)),targetPredicates=target,
            toolPolicy="trusted-vendor-bootstrap",seconds=180,guestRemaining=1)
        permission = encode(value); binding["controls_permission_sha256"] = b.digest(permission)
        self.assertEqual(b.guardian_controls_permission(binding,permission),value)
        bad_values = [None,value,dict(value,stage="SOURCE"),dict(value,stage="engine"),dict(value,extra=1),dict(value,guestRemaining=True)]
        bad_values += [dict(value,targetPredicates=dict(target,sdk=dict(target["sdk"],path="/unknown"))),dict(value,feature="d"*40)]
        with patch.object(b,"guardian_sources",side_effect=b.Reject("identity")) as source, patch.object(Path,"mkdir") as mkdir, patch.object(b,"extract_guardian_engine") as extractor:
            for bad in bad_values:
                raw = encode(bad) if type(bad) is dict and bad is not value else bad
                trial = dict(binding,controls_permission_sha256=b.digest(raw) if type(raw) is bytes else binding["controls_permission_sha256"])
                self.assertEqual(b.guardian_package(Path("/inert"),trial,Mock(),180,raw)["error"],"producer-blocked")
            self.assertEqual(b.guardian_package(Path("/inert"),dict(binding,permission=permission),Mock(),180)["error"],"producer-blocked")
            source.assert_not_called(); mkdir.assert_not_called(); extractor.assert_not_called()
            self.assertEqual(b.guardian_package(Path("/inert"),binding,Mock(),180,permission)["error"],"identity")
            source.assert_called_once(); mkdir.assert_not_called(); extractor.assert_not_called()
            binding.update(expanded_cases=[c["name"] for c in cases],local_mock_reviewed=True,source_reviewed=True,controls_contract=b.digest(b"reviewed"))
            value["contractSha256"] = binding["controls_contract"]; permission = encode(value); binding["controls_permission_sha256"] = b.digest(permission)
            source.side_effect = None; source.return_value = {f"{b.P}/Guardian.swift":"\n".join('.init(row:"{row}",name:"{name}",action:"{action}",engine:{engine})'.format(**dict(c,engine=str(c["engine"]).lower())) for c in cases).encode()}
            with patch.object(b,"regular",return_value=b"reviewed"), patch.object(b.uuid,"uuid4",side_effect=b.Reject("denial")) as token:
                self.assertEqual(b.guardian_package(Path("/inert"),binding,Mock(),180,permission)["error"],"denial")
                token.assert_called_once(); mkdir.assert_not_called(); extractor.assert_not_called()
        with patch.object(b,"guardian_package",return_value={}) as package:
            b.build_owned(Path("/inert"),dict(binding,grant=b.GUARDIAN_PAIR[0],qualification=b.GUARDIAN_PAIR[1]),Mock(),permission)
            self.assertIs(package.call_args.args[-1],permission)

    def test_hosted_controls_terminal_projection(self):
        projections = []; metadata = {}; encode = b.guardian_controls_bytes
        def observed(runner,controller,index,generation,epoch):
            projection = b.guardian_controls_epoch(runner,controller,index,generation,epoch); projections.append(projection)
            self.assertLessEqual(len(encode(projection)),1536)
            with patch.object(runner,"_completion",True): self.reject("cleanup",b.guardian_controls_epoch,runner,controller,index,generation,epoch)
            if runner.closures[-1][0] == "b-unexposed":
                evidence = epoch["owner"]["controlEvidence"]; old = evidence["observed"]["stage"]; evidence["observed"]["stage"] = None
                self.reject("identity",b.guardian_controls_epoch,runner,controller,index,generation,epoch); evidence["observed"]["stage"] = old
            with patch.object(b,"guardian_controls_bytes",side_effect=lambda v:encode(v)+(b"x"*1536 if type(v) is dict and "proofSha256" in v else b"")):
                self.reject("overflow",b.guardian_controls_epoch,runner,controller,index,generation,epoch)
            metadata.update(tool=json.loads(controller._tool_current),symbols=json.loads(controller._symbol_current),
                            profiles={e["path"]:e["sha256"] for e in runner.writer.baseline if e["path"].startswith("profiles/")})
            metadata["target"] = dict(baseline=json.loads(controller.platform),compiler=controller.identity,
                sdk=dict(path=str(b.SDK),Version="15.5.0",CanonicalName="macosx15.5",MaximumDeploymentTarget="15.5.0",sha256="c"*64,size=4))
        with patch.object(b,"extract_guardian_engine") as extractor:
            self.integrated_model_chain(controls_observer=observed); extractor.assert_not_called()
        payload = dict(schema=2,stage="controls",result="pending",error="none",primaryError="none",sourceManifest="a"*64,
            recipeSha256="b"*64,matrixSha256=b.GUARDIAN_MATRIX_SHA,schedule=b.GUARDIAN_SCHEDULE,
            names=[p["name"] for p in projections],epochCount=52,epochs=projections,cleanup="pending",runtimeEligible=False,**metadata)
        out = b.guardian_controls_terminal(payload,"removed")
        self.assertEqual(out["report"]["result"],"controls-tested"); self.assertLessEqual(len(encode(out)),65536)
        self.assertEqual(out["reportSha256"],b.digest(encode(out["report"])))
        self.assertEqual(len(set(p["nonce"] for p in projections)),52); self.assertEqual(len(projections),52)
        self.reject("cleanup",b.guardian_controls_terminal,payload,"retained","cleanup","none")
        self.reject("overflow",b.guardian_controls_terminal,dict(payload,profiles={"oversized":"x"*12288}),"removed")
        self.reject("overflow",b.guardian_controls_terminal,dict(payload,epochs=[dict(p,padding="x"*1536) for p in projections]),"removed")

    def test_integrated_shared_clock_chain(self):
        self.test_publication_production_order()
        self.integrated_model_chain()
        self.test_c26_capture_wait_and_publisher_failures_keep_evidence_unpublished()
        self.test_c26_fragmented_io_partial_eof_limits_and_terminal_order()
        shared=dict(files={},handles={},nextfd=40,inode=100,events=[],closes=[],clock=100.0,fault=None,counts={})
        compiler=self.publication_capture_fixture(shared=shared); renderer=self.publication_capture_fixture(shared=shared)
        self.assertIs(compiler["state"],renderer["state"]); self.assertIs(compiler["state"]["files"],renderer["state"]["files"])
        shared["clock"]=100.05
        self.assertEqual(renderer["io"].clock(),100.05)
        env=dict(renderer["env"]); env.pop("SDKROOT")
        argv=[str(renderer["root"] / "bin/guardian"),"--prepare",str(renderer["root"]),renderer["ctx"]["caseToken"],"1","0","114.05"]
        renderer["controller"].state="RENDERING"
        with patch.object(b.time,"monotonic",side_effect=lambda:shared["clock"]):
            hook=renderer["controller"]._hook("renderer",argv,env,114.05,14)
            self.assertEqual(hook.deadline,114.05)
            self.reject("timeout",renderer["controller"]._hook,"renderer",argv,env,114.06,14)
            detached=self.publication_capture_fixture()
            self.reject("timeout",detached["controller"]._hook,"renderer",argv,env,114.05,14)

    def test_integrated_schedule_v2(self):
        cases,_,_,_,_=self.fixture_input_data(); plan=b.guardian_epoch_schedule(cases,b.GUARDIAN_SCHEDULE)
        self.assertEqual(len(plan),74); self.assertEqual(sum(not cases[i]["engine"] for i,g in plan),52)
        self.assertTrue(all(not cases[i]["engine"] and g == 1 for i,g in plan[:52]))
        self.assertEqual(len(b.guardian_epoch_schedule(cases)),210)
        contexts=b.guardian_case_contexts(cases,"a"*32,schedule=b.GUARDIAN_SCHEDULE)
        nonces=[g["nonce"] for ctx in contexts for g in ctx["generations"]]; self.assertEqual(len(set(nonces)),210)
        ledger=[]
        for index,generation in plan:
            ctx=b.guardian_case_contexts(cases,"a"*32,ledger,schedule=b.GUARDIAN_SCHEDULE)[index]
            b.guardian_fixture_replay_guard(ctx,cases,index,generation,ledger,b.GUARDIAN_SCHEDULE)
            wrong=list(ledger)+[ctx["generations"][generation-1]["nonce"]]
            self.reject("invalid_fixture",b.guardian_fixture_replay_guard,ctx,cases,index,generation,wrong,b.GUARDIAN_SCHEDULE)
            downgraded=dict(ctx,schema=1)
            self.reject("invalid_fixture",b.guardian_case_contexts,cases,"a"*32,ctx["consumedNonces"],downgraded,b.GUARDIAN_SCHEDULE)
        self.assertEqual(len(set(ledger)),74)
        for index in (42,43): self.assertEqual([g for i,g in plan if i == index],[1,2,3])
        self.reject("invalid_fixture",b.guardian_epoch_schedule,cases,"caller-order")

    def test_integrated_controls_effects(self):
        self.integrated_model_chain(negatives=True)
        symbols=self.integrated_symbols(); self.assertEqual(json.loads(b.guardian_current_symbols(symbols)),symbols)
        for namespace in symbols:
            mutations=[]
            missing=json.loads(json.dumps(symbols)); missing.pop(namespace); mutations.append(missing)
            extra=json.loads(json.dumps(symbols)); extra[namespace]["extra"]=1; mutations.append(extra)
            for bad in (True,"101",101.0,None,-1,1<<32):
                changed=json.loads(json.dumps(symbols)); changed[namespace][next(iter(changed[namespace]))]=bad; mutations.append(changed)
            for changed in mutations: self.reject("identity",b.guardian_current_symbols,changed)
        for flag in (0,3):
            changed=json.loads(json.dumps(symbols)); changed["vflag"]["ipv4"]=flag; self.reject("identity",b.guardian_current_symbols,changed)
        for namespace in ("fdType","state"):
            changed=json.loads(json.dumps(symbols)); keys=list(changed[namespace]); changed[namespace][keys[1]]=changed[namespace][keys[0]]
            self.reject("identity",b.guardian_current_symbols,changed)
        cross=json.loads(json.dumps(symbols)); cross["family"]["inet"]=cross["type"]["stream"]
        self.assertEqual(json.loads(b.guardian_current_symbols(cross)),cross)
        cases,ctx,_,owner=self.normal_owner_data(); helper=owner["children"][0]
        helper["resources"]=[dict(kind=f"map:{4 if i == 0 else i}:{32+i}:{i}:{'vnode-null' if i == 0 else 'pipe'}",rc=0) for i in range(3)]+[dict(kind="stdin-null:4",rc=0)]
        sample=dict(at_ms=100000,birth=helper["birth"],fds=[dict(fd=i,type=symbols["fdType"]["vnode" if i == 0 else "pipe"]) for i in range(3)],sockets=[])
        value=dict(scope="CURRENT-plus-owned-denial-controls",profiles=dict(helper=dict(hash="1"*64,reads=[],writes=[],execs=[])),
                   current=dict(helper=[sample,dict(sample,at_ms=100011)]),files=dict(before={},after={}),fdCloses=[dict(fd=32,rc=0,errno=0)],denials=[],
                   fdManifest=dict(helper=dict(birth=helper["birth"],launch=[[4 if i == 0 else i,32+i,i,symbols["fdType"]["vnode" if i == 0 else "pipe"],0,0] for i in range(3)],nullClose=[4,0,0],closed=[],registeredRaw=None)))
        parse=lambda v:b.guardian_effects(v,cases[0],[helper["birth"]],symbols,owner,115)
        with patch.object(b.os,"getuid",return_value=7):
            self.assertIs(parse(value),value)
            for bad in (True,999,symbols["fdType"]["socket"],symbols["fdType"]["vnode"]):
                changed=json.loads(json.dumps(value)); changed["current"]["helper"][0]["fds"][1]["type"]=bad
                self.reject("identity",parse,changed)
            for field in ("birth","fds","sockets","at_ms"):
                changed=json.loads(json.dumps(value)); changed["current"]["helper"][0].pop(field); self.reject("identity",parse,changed)
            changed=json.loads(json.dumps(value)); changed["current"]["helper"][1]["at_ms"]=100009; self.reject("identity",parse,changed)
            changed=json.loads(json.dumps(value)); changed["currentSymbols"]=symbols; self.reject("identity",parse,changed)
            changed=json.loads(json.dumps(value)); changed["current"]["helper"][0]["fds"].append(dict(fd=5,type=102)); self.reject("identity",parse,changed)
            changed=json.loads(json.dumps(value)); changed["fdCloses"][0]["rc"]=-1; self.reject("cleanup",parse,changed)
            for field in ("birth","launch","nullClose","closed","registeredRaw"):
                changed=json.loads(json.dumps(value)); changed["fdManifest"]["helper"].pop(field); self.reject("identity",parse,changed)
            for row,key,bad in ((0,0,True),(0,1,0),(1,1,32),(1,2,2),(1,3,103),(1,4,-1),(1,5,errno.EBADF)):
                changed=json.loads(json.dumps(value)); changed["fdManifest"]["helper"]["launch"][row][key]=bad; self.reject("identity",parse,changed)
            for bad in ([5,0,0],[4,-1,errno.EBADF],[True,0,0]):
                changed=json.loads(json.dumps(value)); changed["fdManifest"]["helper"]["nullClose"]=bad; self.reject("identity",parse,changed)
            changed=json.loads(json.dumps(value)); changed["fdManifest"]["helper"]["registeredRaw"]="00"; self.reject("identity",parse,changed)
            changed=json.loads(json.dumps(value)); changed["fdManifest"]["helper"]["closed"]=[dict(fd=0,rc=0,errno=0)]; self.reject("identity",parse,changed)
            changed=json.loads(json.dumps(value)); changed["fdManifest"]["helper"]["birth"]["seconds"]+=1; self.reject("identity",parse,changed)


        # Same received-byte admission used by C20, with no historical-frame claim.
        cases,_,_,_,_=self.fixture_input_data(); case=next(c for c in cases if c["row"] == "C20")
        status=dict(v=2,run="a"*32,generation=3,state="ready",error="none",birth=None,reapOwner="unproved",bytes=[0,0],drained=False,exit=None,launch=None,nullClose=None,closed=None)
        def evidence(packet):
            raw=b.guardian_normal_encode(packet,512)
            return b.guardian_control_evidence(case["action"],"boundary-injection","status-admission",raw,b.guardian_control_measure(stage="generation-refused"),b.guardian_control_measure(stage="generation-refused",sha256=b.digest(raw),bytes=raw.hex()))
        valid=evidence(status); self.assertIs(b.guardian_control_validate(valid,case),valid)
        for field,bad in (("generation",1),("generation",0),("generation",4),("generation",True),("v",True),("state","idle"),("drained",True),("birth",{})):
            self.reject("identity",b.guardian_control_validate,evidence(dict(status,**{field:bad})),case)
        for key in ("sha256","bytes","stage"):
            changed=json.loads(json.dumps(valid)); changed["observed"][key]=None; self.reject("identity",b.guardian_control_validate,changed,case)
        changed=json.loads(json.dumps(valid)); changed["inputHash"]="0"*64; self.reject("identity",b.guardian_control_validate,changed,case)

    @contextlib.contextmanager
    def bootstrap_model(self, mutation=None):
        root = Path("/private/tmp/easynet-qb-bootstrap-"+"a"*32); state = {}; records = []; events = []
        chain = [dict(path=str(p),dev=1,inode=i+1,uid=os.getuid(),mode=stat.S_IFDIR|0o700)
                 for i,p in enumerate(reversed((root,*root.parents)))]
        original = [dict(path=n,type="directory",dev=1,inode=i+10,uid=os.getuid(),mode=stat.S_IFDIR|0o700,ancestors=chain)
                    for i,n in enumerate(("tmp","work"))]
        compiler = {"inert":True}; metadata = {"Version":"15.5", "sdkroot-qualified":True}
        observed = dict(b.BASE); target = dict(baseline=observed,compiler=compiler,sdk=dict(path=str(b.SDK),Version="15.5"))
        def inventory(*args, **kwargs):
            if kwargs.get("strict"):
                events.append("strict")
                if mutation and records: return mutation(json.loads(json.dumps(original)))
                return json.loads(json.dumps(original))
            return [{k:v for k,v in e.items() if k in ("path","inode","type")} for e in original]
        def capture(argv, *args, **kwargs):
            events.append(tuple(argv)); records.append(dict(command=len(records),exit=0,reaped=True,drained=True,fd_closed=True,primary_error="none"))
            return b.BASE[("os","build","arch","xcode","sdk_version")[len(records)-1]] if len(records)<=5 else "inert"
        def identity(run, observed, end):
            for argv in b.GUARDIAN_BOOTSTRAP_ARGV[5:]: run(argv)
            return compiler,b.SDK
        removed = [False]
        def cleanup(*args, **kwargs): events.append("cleanup"); removed[0] = True
        with contextlib.ExitStack() as stack:
            for obj,name,value in ((Path,"mkdir",Mock()),(Path,"resolve",lambda p,**kw:p),(Path,"is_symlink",lambda p:False),
                    (Path,"lstat",lambda p:Mock(st_uid=os.getuid(),st_ino=7,st_mode=stat.S_IFDIR|0o700)),
                    (Path,"iterdir",lambda p:iter((root/"tmp",root/"work"))),(Path,"exists",lambda p:not removed[0]),
                    (b,"inventory",inventory),(b,"capture",Mock(side_effect=capture)),(b,"identity",identity),
                    (b,"read_sdk_metadata",Mock(return_value=metadata)),(b,"cleanup",Mock(side_effect=cleanup))):
                stack.enter_context(patch.object(obj,name,value))
            stack.enter_context(patch.dict(b.os.environ,ImageOS=b.BASE["image_os"],ImageVersion=b.BASE["image_version"]))
            yield dict(root=root,state=state,records=records,events=events,target=target,original=original,
                       call=lambda:b.guardian_bootstrap("a"*32,target,180,records,Mock(cancelled=False),state))

    def test_guardian_bootstrap_admission(self):
        capture = b.capture
        with self.bootstrap_model() as x, patch.object(b.subprocess,"Popen") as spawn:
            env = dict(HOME=str(x["root"]/"work"),TMPDIR=str(x["root"]/"tmp"),PATH="/usr/bin:/bin",LC_ALL="C",LANG="C",DEVELOPER_DIR=str(b.DEV))
            args = [b.GUARDIAN_BOOTSTRAP_ARGV[0],x["root"],env,14,None,None,None,None,None]
            with patch.object(b.signal,"getsignal",return_value=signal.SIG_DFL):
                for argv in b.GUARDIAN_BOOTSTRAP_ARGV:
                    b.guardian_bootstrap_admit(argv,*args[1:])
                for index,bad in ((0,["/bin/echo"]),(0,list(args[0])+["extra"]),(1,Path("/private/tmp/other")),
                                  (2,dict(env,SDKROOT="inert")),(3,15),(4,Mock()),(5,Mock()),(6,1),(7,1),(8,[])):
                    changed = list(args); changed[index] = bad
                    with self.assertRaises(b.Reject): b.guardian_bootstrap_admit(*changed)
                with self.assertRaises(b.Reject): capture(["/bin/echo"],x["root"],env,180,14,[],Mock(cancelled=False),trusted_bootstrap=True)
            spawn.assert_not_called()

    def test_guardian_bootstrap_cancel_none_forwarding(self):
        original = b.capture
        with patch.object(b,"guardian_bootstrap_admit") as admit, patch.object(b,"Cancellation") as cancellation, patch.object(b,"capture") as recursive:
            cancellation.return_value.__enter__.return_value = Mock(cancelled=False)
            original(b.GUARDIAN_BOOTSTRAP_ARGV[0],Path("/inert"),{},180,14,[],trusted_bootstrap=True)
            self.assertIs(recursive.call_args.kwargs["trusted_bootstrap"],True); admit.assert_called_once()
        with patch.object(b.subprocess,"Popen") as spawn:
            for bad in (None,1,"true"):
                with self.assertRaises(b.Reject): original([],Path("/inert"),{},180,14,[],trusted_bootstrap=bad)
            spawn.assert_not_called()

    @contextlib.contextmanager
    def bootstrap_capture_model(self, fault=None, group_errno=None):
        proc = Mock(pid=123,returncode=None); selector = Mock(); active = {}; records = []
        for i,name in enumerate(("stdout","stderr")):
            stream = Mock(closed=False); stream.fileno.return_value = 30+i
            def close(s=stream):
                if fault == "close": raise OSError(errno.EIO,"inert")
                s.closed = True
            stream.close.side_effect = close; setattr(proc,name,stream)
        selector.register.side_effect = lambda stream,_,i:active.__setitem__(stream,Mock(fileobj=stream,data=i))
        selector.unregister.side_effect = lambda stream:active.pop(stream)
        selector.get_map.side_effect = lambda:active
        selector.select.side_effect = lambda timeout:[(v,None) for v in list(active.values())]
        waits = [0]
        def wait(**kwargs):
            waits[0] += 1
            if fault == "wait" and waits[0] == 1: raise b.subprocess.TimeoutExpired("inert",1)
            proc.returncode = 0; return 0
        proc.wait.side_effect = wait
        def read(*args):
            if fault in ("timeout","cancel"):
                raise b.Reject("timeout" if fault == "timeout" else "cancelled")
            if fault == "drain" and not waits[0]: raise OSError(errno.EIO,"inert")
            return b""
        with contextlib.ExitStack() as stack:
            for obj,name,value in ((b,"guardian_bootstrap_admit",Mock()),(b.subprocess,"Popen",Mock(return_value=proc)),
                    (b.selectors,"DefaultSelector",Mock(return_value=selector)),(b.time,"monotonic",lambda:100),
                    (b.os,"set_blocking",Mock()),(b.os,"read",read),(b.os,"kill",Mock()),
                    (b.os,"getpgid",Mock(side_effect=OSError(group_errno,"inert")) if group_errno else Mock(return_value=123)),
                    (b.os,"killpg",Mock()),(b.signal,"getsignal",lambda sig:signal.SIG_DFL)):
                stack.enter_context(patch.object(obj,name,value))
            yield dict(proc=proc,records=records,call=lambda:b.capture(b.GUARDIAN_BOOTSTRAP_ARGV[0],Path("/inert"),{},115,14,records,Mock(cancelled=False),trusted_bootstrap=True))

    def test_guardian_bootstrap_capture_early_exit(self):
        with self.bootstrap_capture_model() as x:
            self.assertEqual(x["call"](),""); b.os.getpgid.assert_not_called(); b.os.killpg.assert_not_called()
            self.assertTrue(all(x["records"][0][k] for k in ("drained","reaped","fd_closed")))
            self.assertTrue(b.subprocess.Popen.call_args.kwargs["start_new_session"])

    def test_guardian_bootstrap_capture_failure_ownership(self):
        for fault in ("wait","drain","close","timeout","cancel"):
            for number in (errno.ESRCH,errno.EPERM):
                with self.subTest(fault=fault,errno=number), self.bootstrap_capture_model(fault,number) as x:
                    with self.assertRaises(b.Reject): x["call"]()
                    rec = x["records"][0]
                    self.assertEqual(rec["primary_error"],"timeout" if fault in ("wait","timeout") else "cancelled" if fault == "cancel" else "cleanup")
                    self.assertTrue(rec["reaped"]); b.os.killpg.assert_not_called()
                    if fault == "close": self.assertFalse(rec["fd_closed"])
                    else: b.os.kill.assert_called_once_with(123,signal.SIGKILL)

    def test_guardian_bootstrap_order_and_zero_effects(self):
        with self.bootstrap_model() as x:
            x["call"]()
            self.assertEqual([e for e in x["events"] if isinstance(e,tuple)],list(b.GUARDIAN_BOOTSTRAP_ARGV))
            self.assertEqual(x["state"],dict(bootstrap_stage="cleanup",bootstrap_command="none",bootstrap_cleanup="removed"))
            self.assertEqual(x["events"].count("strict"),11); self.assertEqual(x["events"].count("cleanup"),1)
            self.assertEqual(b.capture.call_count,9); b.cleanup.assert_called_once()
            self.assertTrue(all(c.kwargs == {"trusted_bootstrap":True} for c in b.capture.call_args_list))
        def changed(key,value):
            def mutate(items): items[0][key] = value; return items
            return mutate
        mutations = [changed("mode",stat.S_IFDIR|0o755),changed("inode",99),changed("uid",os.getuid()+1),
                     lambda items:items+[dict(items[0],path="cache")],lambda items:[dict(items[0],type="regular",size=1,sha256="a"*64),items[1]],
                     lambda items:[dict(items[0],ancestors=[dict(a,mode=a["mode"]^0o100) for a in items[0]["ancestors"]]),items[1]]]
        for mutation in mutations:
            with self.bootstrap_model(mutation) as x:
                self.reject("cleanup",x["call"]); b.cleanup.assert_not_called()
                self.assertEqual(len(x["records"]),1); self.assertEqual(x["state"]["bootstrap_cleanup"],"retained")
                self.assertEqual(x["state"]["bootstrapFirstFailure"],"post-capture-compare")
                self.assertEqual(x["state"]["bootstrapCleanupStop"],"compare")
                self.assertEqual(x["events"].count("strict"),3); self.assertEqual(b.capture.call_count,1)
        for fault in ("repeat","wrong","extra","short"):
            with self.bootstrap_model() as x:
                def identity(run, observed, end):
                    if fault == "repeat": run(b.GUARDIAN_BOOTSTRAP_ARGV[0])
                    if fault == "wrong": run(["/bin/echo"])
                    if fault != "short":
                        for argv in b.GUARDIAN_BOOTSTRAP_ARGV[5:]: run(argv)
                    if fault == "extra": run(b.GUARDIAN_BOOTSTRAP_ARGV[-1])
                    return {"inert":True},b.SDK
                with patch.object(b,"identity",identity): self.reject("identity",x["call"])
                self.assertLessEqual(len(x["records"]),9)

    def test_guardian_bootstrap_cleanup_before_candidate(self):
        for fault in ("partial","partial-child","baseline","cleanup","target"):
            with self.bootstrap_model() as x, contextlib.ExitStack() as stack:
                if fault == "partial": stack.enter_context(patch.object(Path,"mkdir",side_effect=OSError(errno.EIO,"inert")))
                if fault == "partial-child": stack.enter_context(patch.object(Path,"mkdir",side_effect=[None,OSError(errno.EIO,"inert")]))
                if fault == "baseline": stack.enter_context(patch.object(b,"inventory",side_effect=b.Reject("cleanup")))
                if fault == "cleanup": b.cleanup.side_effect = b.Reject("cleanup")
                if fault == "target": x["target"]["compiler"] = {"changed":True}
                with self.assertRaises(OSError if fault == "partial" else b.Reject): x["call"]()
                if fault in ("partial","partial-child","baseline"): b.cleanup.assert_not_called()
                self.assertEqual(x["state"]["bootstrap_cleanup"],"removed" if fault == "target" else "retained")
                self.assertEqual(x["state"]["bootstrapFirstFailure"],"cleanup-remove" if fault == "cleanup" else "other")
                self.assertEqual(x["state"]["bootstrapCleanupStop"],{"partial":"not-entered","partial-child":"guard",
                    "baseline":"guard","cleanup":"remove","target":"removed"}[fault])
        for site in ("guard","inventory","compare","absence"):
            with self.bootstrap_model() as x:
                original_inventory = b.inventory; strict_calls = [0]
                def final_inventory(*args,**kwargs):
                    if kwargs.get("strict"): strict_calls[0] += 1
                    if strict_calls[0] == 11:
                        if site == "inventory": raise b.Reject("cleanup")
                        if site == "compare": return []
                    return original_inventory(*args,**kwargs)
                if site == "guard":
                    b.capture.side_effect = b.Reject("timeout")
                else: b.inventory = Mock(side_effect=final_inventory)
                try:
                    if site == "absence":
                        with patch.object(Path,"exists",return_value=True): self.reject("cleanup",x["call"])
                    else: self.reject("cleanup",x["call"])
                    self.assertEqual(x["state"]["bootstrapCleanupStop"],site)
                    self.assertEqual(x["state"]["bootstrapFirstFailure"],"capture" if site == "guard" else
                                     "cleanup-absence" if site == "absence" else "final-"+site)
                finally: b.inventory = original_inventory
        import inspect
        text = inspect.getsource(b.guardian_package)
        self.assertLess(text.index('"invalid_fixture"'),text.index("guardian_bootstrap("))
        self.assertLess(text.index("guardian_bootstrap("),text.index("root.mkdir("))

    def test_guardian_bootstrap_failure_projection(self):
        def detail(state):
            value = {k:state[k] for k in ("bootstrapCapture","bootstrapFirstFailure","bootstrapCleanupStop")}
            self.assertLessEqual(len(b.guardian_controls_bytes(value)),512)
            rec = value["bootstrapCapture"]
            self.assertEqual(set(rec),set("record exit reaped drained fdClosed primary".split()))
            self.assertIn(rec["record"],("absent","present","invalid")); self.assertIn(rec["exit"],("unobserved","zero","nonzero"))
            for key in ("reaped","drained","fdClosed"): self.assertTrue(rec[key] is None or type(rec[key]) is bool)
            self.assertIn(rec["primary"],("none","identity","spawn","cleanup","timeout","cancelled","overflow","tool-unavailable","reap_unproved","unknown"))
            self.assertIn(value["bootstrapFirstFailure"],("capture","post-capture-guard","post-capture-inventory","post-capture-compare",
                "final-guard","final-inventory","final-compare","cleanup-remove","cleanup-absence","other"))
            self.assertIn(value["bootstrapCleanupStop"],("not-entered","guard","inventory","compare","remove","absence","removed"))
            return rec
        for code in ("timeout","cancelled"):
            with self.bootstrap_model() as x:
                def failed(*args,**kwargs):
                    x["records"].append(dict(command=len(x["records"]),exit=-9,reaped=True,drained=True,fd_closed=True,primary_error=code))
                    raise b.Reject("cleanup")
                b.capture.side_effect = failed; b.cleanup.side_effect = b.Reject("cleanup")
                self.reject("cleanup",x["call"])
                self.assertEqual(x["state"]["primary-error"],code)
                self.assertEqual(detail(x["state"]),dict(record="present",exit="nonzero",reaped=True,drained=True,fdClosed=True,primary=code))
                self.assertEqual(x["state"]["bootstrapFirstFailure"],"capture"); self.assertEqual(x["state"]["bootstrapCleanupStop"],"remove")
        for kind in ("absent","stale","missing-index","misaligned","bool-index","non-dict","extra-record","missing-values","invalid-values","zero"):
            with self.bootstrap_model() as x:
                capture = b.capture.side_effect
                def failed(argv,*args,**kwargs):
                    if kind == "stale" and not x["records"]: return capture(argv,*args,**kwargs)
                    if kind not in ("absent","stale"):
                        rec = dict(command=len(x["records"]),exit=0,reaped=True,drained=True,fd_closed=True,primary_error="none")
                        if kind == "missing-index": del rec["command"]
                        if kind == "misaligned": rec["command"] += 1
                        if kind == "bool-index": rec["command"] = False
                        if kind == "missing-values": rec = dict(command=len(x["records"]))
                        if kind == "invalid-values": rec.update(exit=True,reaped=1,drained="true",fd_closed=[],primary_error=["timeout"])
                        x["records"].append([] if kind == "non-dict" else rec)
                        if kind == "extra-record": x["records"].append(dict(rec))
                    raise RuntimeError("inert")
                b.capture.side_effect = failed
                released = kind in ("zero","missing-index","misaligned","bool-index")
                if released:
                    with self.assertRaisesRegex(RuntimeError,"inert"): x["call"]()
                else: self.reject("cleanup",x["call"])
                rec = detail(x["state"])
                self.assertEqual(rec["record"],"absent" if kind in ("absent","stale") else
                                 "present" if kind in ("missing-values","invalid-values","zero") else "invalid")
                self.assertEqual(rec["exit"],"zero" if kind == "zero" else "unobserved")
                self.assertEqual(rec["primary"],"none" if kind == "zero" else "unknown")
                if kind != "zero": self.assertTrue(all(rec[k] is None for k in ("reaped","drained","fdClosed")))
                self.assertEqual(x["state"]["bootstrapFirstFailure"],"capture")
                self.assertEqual(x["state"]["bootstrapCleanupStop"],"removed" if released else "guard")
                self.assertEqual(b.capture.call_count,2 if kind == "stale" else 1)
        with self.bootstrap_model() as x:
            b.capture.side_effect = b.Reject("timeout")
            self.reject("cleanup",x["call"]); b.cleanup.assert_not_called()
            self.assertEqual(detail(x["state"])["record"],"absent")
        with self.bootstrap_model() as x:
            original_inventory = b.inventory; strict_calls = [0]
            def inventory(*args,**kwargs):
                if kwargs.get("strict"): strict_calls[0] += 1
                if strict_calls[0] == 2: raise b.Reject("cleanup")
                return original_inventory(*args,**kwargs)
            with patch.object(b,"inventory",side_effect=inventory): self.reject("cleanup",x["call"])
            self.assertEqual(x["state"]["bootstrapFirstFailure"],"post-capture-inventory")
            self.assertEqual(x["state"]["bootstrapCleanupStop"],"removed")
            self.assertEqual(detail(x["state"])["record"],"present"); self.assertEqual(b.capture.call_count,1)

    def test_guardian_bootstrap_candidate_paths_unchanged(self):
        import inspect
        text = inspect.getsource(b.guardian_package); bootstrap = text.index("guardian_bootstrap(")
        self.assertIn('target = dict(baseline=observed,compiler=compiler,sdk=dict(path=str(sdk)',text)
        self.assertLess(text.index('target = dict('),text.index('target=target'))
        self.assertIn('env["SDKROOT"] = str(sdk)',text)
        self.assertIn('"easynet-qb-guardian-" + token',text[bootstrap:])
        self.assertIn('if decoy is not None:',text); self.assertIn('require(decoy_expected is not None',text)
        self.assertLess(text.index('if root is not None:'),text.index('if decoy is not None:'))
        self.assertLess(text.index('guardian_controls_terminal(pending'),text.rindex('return out'))
        self.assertLess(text.index('controls"'),text.index('extract_guardian_engine'))
        self.assertEqual(len(b.GUARDIAN_BOOTSTRAP_ARGV),9)
        cases,_,fixture,_,_ = self.fixture_input_data(); data = {f"{b.P}/{name}":b"inert" for name in ("Guardian.swift","Lifecycle.swift","Tests/GuardianTests.swift")}
        recipe = dict(sourceManifest="a"*64,matrixSha256=b.GUARDIAN_MATRIX_SHA,schedule=b.GUARDIAN_SCHEDULE,
                      profilePaths=sorted(b.guardian_publication_paths(cases,True)),recipe="Guardian.swift/--prepare/v1")
        permit = dict(sourceManifest="a"*64,names=[c["name"] for c in cases if not c["engine"]],
                      recipeSha256=b.digest(b.guardian_controls_bytes(recipe)),contractSha256=b.digest(b"contract"),targetPredicates={})
        binding = dict(expanded_cases=[c["name"] for c in cases],local_mock_reviewed=True,guest_remaining=1,source_reviewed=True,fixture=fixture)
        with contextlib.ExitStack() as stack:
            for obj,name,value in ((b,"guardian_controls_permission",Mock(return_value=permit)),(b,"guardian_sources",Mock(return_value=data)),
                    (b,"expanded_guardian_cases",Mock(return_value=cases)),(b,"regular",Mock(return_value=b"contract")),
                    (b,"guardian_bootstrap",Mock(return_value=(dict(b.BASE),{},b.SDK,{}))),
                    (Path,"resolve",lambda p,**kw:p),(Path,"is_symlink",lambda p:False),(Path,"mkdir",Mock()),
                    (Path,"stat",lambda p:Mock(st_uid=os.getuid(),st_ino=7)),(Path,"iterdir",lambda p:iter(())),
                    (Path,"exists",lambda p:False),(b.os,"open",Mock(return_value=42)),(b.os,"fdopen",lambda *a:io.BytesIO()),
                    (b,"inventory",Mock(side_effect=[[],[],b.Reject("cleanup")])),
                    (b,"cleanup",Mock(side_effect=[b.Reject("cleanup"),None])),(b,"extract_guardian_engine",Mock())):
                stack.enter_context(patch.object(obj,name,value))
            out = b.guardian_package(Path("/inert"),binding,Mock(cancelled=False),180)
            self.assertEqual(out["cleanup"],"retained"); self.assertEqual(b.cleanup.call_count,2)
            self.assertTrue(str(b.cleanup.call_args_list[1].args[0]).endswith("-decoy"))
            b.extract_guardian_engine.assert_not_called()

    def test_integrated_final_wiring(self):
        import ast
        source=Path(b.__file__).read_text(); tree=ast.parse(source)
        driver=next(n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name == "guardian_package")
        text=ast.get_source_segment(source,driver)
        self.assertIn("producer-blocked",text)
        self.assertIn("GuardianFixtureEpochRunner",text); self.assertIn("schedule=GUARDIAN_SCHEDULE",text)
        self.assertIn("run_refusal",text); self.assertIn("run_c26",text)
        self.assertNotIn("dict(binding, controls_passed=True)",text)
        self.assertLess(text.index("controls"),text.index("extract_guardian_engine"))
        self.assertEqual(b.GUARDIAN_PAIR,("one-guardian-control-suite","native-guardian-hosted-v1"))

if __name__ == "__main__":
    class BoundedOutput(io.StringIO):
        def write(self, value):
            super().write(value[:max(0, 4096 - self.tell())])
            return len(value)
    captured = BoundedOutput()
    with contextlib.redirect_stdout(captured), contextlib.redirect_stderr(captured):
        suite = unittest.TestSuite([unittest.defaultTestLoader.loadTestsFromTestCase(BuildTests), unittest.defaultTestLoader.loadTestsFromTestCase(GuardianBuildTests)])
        result = unittest.TextTestRunner(stream=captured).run(suite)
    fields = {"command", "exit", "deadline", "bytes", "drained", "fd_closed", "reaped", "cancelled",
              "group_observation", "ownership", "primary_error", "group_stage", "group_errno"}
    names = {
        'test_input_grants_sources_and_preflight', 'test_input_exact_compile_and_pure_success',
        'test_input_records_artifacts_and_cleanup_refusals',
        'test_sdk_metadata_preflight', 'test_sdkroot_conditional_compile',
        'test_driver_jobs_parser_and_grant', 'test_source_identity_and_tampering', 'test_unfrozen_and_extra_manifest',
        'test_links_modes_and_bounds', 'test_environment_is_constructed',
        'test_changed_baseline_rejected_without_locator', 'test_escaped_locator',
        'test_bounded_output_success_and_nonzero', 'test_flood_timeout_and_kill_reap',
        'test_inherited_pipes_are_drained_before_success', 'test_spawn_failure_and_malformed_text',
        'test_artifact_valid_and_rejection_matrix', 'test_inventory_and_cleanup_reject_unexpected_or_replaced',
        'test_owned_early_exit_hung_writer_and_cancellation', 'test_term_output_and_wait_ownership_guard',
        'test_canonical_inventory_adoption_and_multidir_cleanup', 'test_sdk_alias_stream_hash_and_whole_deadline',
        'test_signal_failure_does_not_skip_direct_child_reap', 'test_missing_binding_is_finite_and_no_build',
    }
    failed = sorted({case._testMethodName for case, _ in result.failures + result.errors} & names)
    output = {"schema": 1, "tests": result.testsRun, "failures": len(result.failures),
              "errors": len(result.errors), "skipped": len(result.skipped),
              "result": "passed" if result.wasSuccessful() else "failed",
              "fixture_cleanup": "passed" if result.wasSuccessful() else "unknown",
              "failed_cases": failed, "captures": {name: [{key: value for key, value in rec.items() if key in fields}
                  for rec in BuildTests.capture_records.get(name, [])[:2]] for name in failed}}
    encoded = json.dumps(output, sort_keys=True, separators=(",", ":"))
    if len(encoded.encode()) > 16384:
        encoded = json.dumps({"schema": 1, "result": "failed", "error": "overflow"})
    print(encoded)
    sys.exit(0 if result.wasSuccessful() else 1)
