"""Lazy fixtures: extract helpers only; never import or execute the native driver."""
import ast
import fcntl
import hashlib
import selectors
import signal
import sys
import time
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile
import textwrap
from types import SimpleNamespace
import unittest
from unittest import mock


WORKFLOW = Path(__file__).resolve().parents[1] / '.github/workflows/g0-client-native-build.yml'
TEXT = WORKFLOW.read_text()
LAUNCHER = textwrap.dedent(TEXT.split("          /usr/bin/python3 -I -B - <<'PY'\n", 1)[1].rsplit('          PY', 1)[0])
TREE = ast.parse(LAUNCHER)
# This allowlist is the entire executable surface of the fixture.
HELPERS = {'regular', 'stable_stat', 'failure_record'}
NODES = [node for node in TREE.body if isinstance(node, ast.FunctionDef) and node.name in HELPERS]
SCOPE = dict(os=os, stat=stat, subprocess=subprocess)
exec(compile(ast.Module(body=NODES, type_ignores=[]), '<launcher-helpers>', 'exec'), SCOPE)


class LauncherHelpers(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.path = Path(self.temp.name).resolve() / 'input'
        self.path.write_bytes(b'original')
        self.path.chmod(0o644)

    def regular(self, cap=303104):
        return SCOPE['regular'](self.path, cap)

    def test_valid_file(self):
        self.assertEqual(self.regular(), b'original')

    def test_read_induced_atime_only_change(self):
        original_read, original_fstat, original_lstat = os.read, os.fstat, Path.lstat
        read_done = False
        snapshots = []

        def read(fd, count):
            nonlocal read_done
            raw = original_read(fd, count)
            read_done = True
            return raw

        def changed(value):
            # Model a read-induced atime update. os.utime would also change ctime,
            # so it cannot faithfully simulate this isolated metadata transition.
            attrs = {name: getattr(value, name) for name in dir(value) if name.startswith('st_')}
            attrs['st_atime'] += 10
            attrs['st_atime_ns'] += 10000000000
            result = SimpleNamespace(**attrs)
            snapshots.append((value, result))
            return result

        def fstat(fd):
            value = original_fstat(fd)
            return changed(value) if read_done else value

        def lstat(path):
            value = original_lstat(path)
            return changed(value) if read_done and path == self.path else value

        with mock.patch.object(os, 'read', side_effect=read), mock.patch.object(os, 'fstat', side_effect=fstat), mock.patch.object(Path, 'lstat', autospec=True, side_effect=lstat):
            self.assertEqual(self.regular(), b'original')
        self.assertTrue(snapshots)
        for before, after in snapshots:
            self.assertNotEqual(before.st_atime_ns, after.st_atime_ns)
            self.assertEqual(SCOPE['stable_stat'](before), SCOPE['stable_stat'](after))

    def test_same_length_change_rejected(self):
        original_read = os.read

        def mutate(fd, count):
            raw = original_read(fd, count)
            self.path.write_bytes(b'modified')
            return raw

        with mock.patch.object(os, 'read', side_effect=mutate), self.assertRaises(AssertionError):
            self.regular()

    def test_replacement_rejected(self):
        original_read = os.read

        def replace(fd, count):
            raw = original_read(fd, count)
            replacement = self.path.with_name('replacement')
            replacement.write_bytes(b'original')
            replacement.chmod(0o644)
            replacement.replace(self.path)
            return raw

        with mock.patch.object(os, 'read', side_effect=replace), self.assertRaises(AssertionError):
            self.regular()

    def test_symlink_rejected(self):
        target = self.path.with_name('target')
        self.path.rename(target)
        self.path.symlink_to(target)
        with self.assertRaises(AssertionError):
            self.regular()

    def test_size_rejected(self):
        with self.assertRaises(AssertionError):
            self.regular(cap=7)

    def test_mode_rejected(self):
        self.path.chmod(0o600)
        with self.assertRaises(AssertionError):
            self.regular()

    def test_finite_failure_record(self):
        class SecretError(Exception):
            pass

        examples = [(AssertionError('secret/path'), 'assertion'), (OSError('secret/env'), 'os-error'), (ValueError('secret/value'), 'value-error'), (subprocess.TimeoutExpired('secret/command', 1), 'timeout'), (SecretError('secret/other'), 'other')]
        stages = ('run-context', 'authority-checkout', 'python-entry', 'source-checkout', 'input-bytes', 'input-schema', 'source-manifest', 'source-files', 'contracts', 'target-baseline', 'worker-start', 'worker-exit', 'report-validation')
        for error, category in examples:
            for stage in (*stages, 'secret/stage'):
                record = SCOPE['failure_record'](stage, error)
                self.assertEqual(record, dict(schema=1, phase='guardian-control-suite', result='failed', error='launch-or-report', cleanup='unknown', stage=stage if stage in stages else 'unknown', exception=category))
                self.assertNotIn('secret', json.dumps(record))

    def test_static_worker_and_pins(self):
        self.assertEqual({node.name for node in NODES}, HELPERS)
        # Reproduce the actual self-read assembly without executing its AST.
        start = TEXT.index('          import hashlib, importlib.util')
        stop = TEXT.index('\n          try:\n', start) + 1
        prefix = '\n'.join(line[10:] for line in TEXT[start:stop].splitlines()) + '\n'
        worker = next(ast.literal_eval(node.value) for node in TREE.body if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == 'WORKER' for t in node.targets))
        assembled = ast.parse(prefix + worker)
        names = {node.name for node in assembled.body if isinstance(node, ast.FunctionDef)}
        self.assertTrue({'verify', 'regular', 'stable_stat', 'failure_record', 'main', 'report_ok'} <= names)
        self.assertIn('    if: ${{ false }}\n', TEXT)
        pins = dict(SOURCE_SHA='abe299ed67cb84855f9478c577511888d589924e', BINDING_SHA='a60036b90c1f34cb703c5d9a24d5f510a2ed81e5ad092cb69ad269b22c259be5', PERMISSION_SHA='88b6cf273c4fdaaf46f24aaca9fc716307eba95e93c2e83151cf3f3fa3cbc1fd')
        actual = {node.targets[0].id: ast.literal_eval(node.value) for node in TREE.body if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name) and node.targets[0].id in pins}
        self.assertEqual(actual, pins)
        self.assertIn("ref: '" + pins['SOURCE_SHA'] + "'", TEXT)
        self.assertIn('assert digest(binding_raw)==BINDING_SHA and digest(permission)==PERMISSION_SHA', LAUNCHER)
        self.assertIn("digest(raw)==item['sha256']", LAUNCHER)


ROUTE = textwrap.dedent(TEXT.split("          /usr/bin/python3 -I -B - <<'ROUTE'\n", 1)[1].rsplit('          ROUTE', 1)[0])


class RouteOnly(unittest.TestCase):
    '''Run the actual route assembly with inert bytes and test-only identities.'''
    def setUp(self):
        self.assertTrue((3, 9) <= sys.version_info[:2] < (3, 14), 'route fixtures require the running Python 3.9–3.13 interpreter')
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.source_sha = '1' * 40
        self.authority_sha = '2' * 40
        self.env = dict(PATH='/usr/bin:/bin', LANG='C', LC_ALL='C', HOME=str(self.root),
                        EVENT='workflow_dispatch', REPOSITORY='EasyIndie/EasyNet',
                        REF='refs/heads/codex/feature/self-hosted-byos-byoc', ATTEMPT='1',
                        APPROVED_SHA=self.authority_sha, WORKFLOW_SHA=self.authority_sha,
                        ImageOS='macos15', ImageVersion='inert-image')
        self.authority = self.root / 'authority/.github/workflows/g0-client-native-build.yml'
        self.authority.parent.mkdir(parents=True)
        self.authority.write_text(TEXT)
        constants = {}
        for node in TREE.body:
            if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name) and node.targets[0].id in {'BASE', 'FILES', 'CONTRACTS'}:
                exec(compile(ast.Module(body=[node], type_ignores=[]), '<fixture-constants>', 'exec'), constants)
        self.files = constants['FILES']
        self.contracts = constants['CONTRACTS']
        trap = "from pathlib import Path\nPath('candidate-imported').touch()\nraise RuntimeError('trap')\n"
        sources = {}
        for name in self.files:
            path = self.root / 'source' / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(trap)
            path.chmod(0o644)
            sources[name] = dict(sha256=self.digest(path.read_bytes()), size=path.stat().st_size, mode=420, type='regular')
        for name in self.contracts:
            path = self.root / 'source' / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b'inert-contract')
            path.chmod(0o644)
        self.permit = dict(sourceManifest=self.digest(self.canonical(sources)), targetPredicates=dict(baseline=dict(image_os='macos15', image_version='inert-image')))
        self.binding = dict(feature=self.source_sha, checkout=self.source_sha, status='frozen', grant='one-guardian-control-suite', qualification='native-guardian-hosted-v1', guest_remaining=1, python_verified=False, preimport_verified=False, sources=sources, manifest=self.permit['sourceManifest'], workflow=sources['.github/workflows/g0-client-native-build.yml']['sha256'])
        for name, key in self.contracts.items():
            self.binding[key] = self.digest(b'inert-contract')
        self.binding_dir = self.root / 'authority/docs/planning/task-bindings'
        self.binding_dir.mkdir(parents=True)
        self.binding_path = self.binding_dir / 'native-hosted-controls-runtime.json'
        self.permission_path = self.binding_dir / 'native-hosted-controls-permission.json'
        self.write_inputs()

    @staticmethod
    def canonical(value):
        return json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=True).encode('ascii')

    @staticmethod
    def digest(raw):
        return hashlib.sha256(raw).hexdigest()

    def write_inputs(self):
        self.permission_path.write_bytes(self.canonical(self.permit))
        self.permission_path.chmod(0o644)
        self.binding['controls_permission_sha256'] = self.digest(self.permission_path.read_bytes())
        self.binding_path.write_bytes(self.canonical(self.binding))
        self.binding_path.chmod(0o644)
        self.test_pins = dict(SOURCE_SHA=self.source_sha, BINDING_SHA=self.digest(self.binding_path.read_bytes()), PERMISSION_SHA=self.digest(self.permission_path.read_bytes()))

    def run_route(self, *, mutation=None, identity=None, git_mode='normal'):
        # Test-only namespace pins never alter production FROZEN or source expressions.
        script = ROUTE.replace('namespace = extract(raw)', 'namespace = extract(raw)\n    namespace.update(' + repr(self.test_pins) + ')')
        identities = {'authority': self.authority_sha, str(self.root / 'source'): self.source_sha}
        if identity:
            identities.update(identity)
        # Preserve the production fixed-argv adapter; substitute only its child with
        # an isolated, inert Python process to avoid git repositories or commits.
        shim = "\n_original_popen = subprocess.Popen\ndef inert_popen(argv, **kwargs):\n    assert argv[0] == '/usr/bin/git' and argv[2] in " + repr(identities) + "\n    value = " + repr(identities) + "[argv[2]]\n    code = \"import sys; print(\" + repr(value) + \")\"\n"
        if git_mode == 'stderr':
            shim += "    code = \"import sys; sys.stderr.write('secret/path'); sys.exit(1)\"\n"
        elif git_mode == 'overflow':
            shim += "    code = \"print('s'*1024)\"\n"
        elif git_mode == 'timeout':
            shim += "    code = \"import time; time.sleep(10)\"\n"
        shim += "    return _original_popen([" + repr(sys.executable) + ",'-I','-B','-c',code], **kwargs)\nsubprocess.Popen = inert_popen\n"
        script = script.replace('\ntry:\n    result = route()', shim + '\ntry:\n    result = route()')
        if mutation:
            script = mutation(script)
        rc, buffers = self.capture_inert(script)
        self.assertEqual(buffers[1], b'')
        self.assertFalse((self.root / 'candidate-imported').exists())
        self.assertFalse((self.root / 'worker-started').exists())
        self.assertFalse((self.root / 'compiler-started').exists())
        result = json.loads(buffers[0])
        self.assertFalse(result['candidateImported'])
        self.assertFalse(result['workerStarted'])
        self.assertFalse(result['runtimeEligible'])
        self.assertEqual(result['cleanup'], 'not-created')
        self.assertNotIn('secret', buffers[0].decode())
        self.assertNotIn(str(self.root), buffers[0].decode())
        if rc:
            self.assertEqual(rc, 1)
            self.assertEqual(set(result), {'schema', 'phase', 'result', 'stage', 'reached', 'category', 'cleanup', 'candidateImported', 'workerStarted', 'runtimeEligible'})
            self.assertIn(result['category'], {'assertion', 'os-error', 'value-error', 'timeout', 'other'})
            stages = {'run-context', 'authority-checkout', 'extraction', 'python-entry', 'source-checkout', 'input-bytes', 'input-schema', 'source-manifest', 'source-files', 'contracts', 'target-baseline'}
            self.assertIn(result['stage'], stages)
            self.assertIn(result['reached'], stages | {'none'})
        return rc, result

    def capture_inert(self, script, timeout=8):
        self.assertEqual(signal.getsignal(signal.SIGCHLD), signal.SIG_DFL,
                         'inert cleanup requires default SIGCHLD disposition')
        status_read, status_write = os.pipe()
        status_stream = os.fdopen(status_read, 'rb', buffering=0)
        # The direct supervisor remains live until release, even after inner exit.
        supervisor = (
            "import os, sys\n"
            "assert os.read(0,1)==b'1'\n"
            "pid=os.fork()\n"
            "if pid==0:\n"
            f"    os.close({status_write})\n"
            "    fd=os.open('/dev/null',os.O_RDONLY); os.dup2(fd,0); os.close(fd)\n"
            f"    exec(compile({script!r},'<inert-route>','exec'),{{'__name__':'__main__'}})\n"
            "    os._exit(0)\n"
            "os.close(1); os.close(2)\n"
            "_,status=os.waitpid(pid,0)\n"
            f"os.write({status_write},str(status).encode('ascii')+b'\\n'); os.close({status_write})\n"
            "assert os.read(0,1)==b'R'\n"
            "os._exit(0)\n"
        )
        try:
            proc = subprocess.Popen([sys.executable, '-I', '-B', '-c', supervisor], cwd=self.root, env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, close_fds=True, pass_fds=(status_write,), start_new_session=True)
        except BaseException:
            status_stream.close()
            raise
        finally:
            os.close(status_write)
        session_owned = False; released = False
        sel = selectors.DefaultSelector(); buffers = [bytearray(), bytearray(), bytearray()]
        deadline = time.monotonic() + timeout
        try:
            self.assertEqual(os.getpgid(proc.pid), proc.pid)
            self.assertEqual(os.getsid(proc.pid), proc.pid)
            session_owned = True
            proc.stdin.write(b'1'); proc.stdin.flush()
            for i, stream in enumerate((proc.stdout, proc.stderr, status_stream)):
                os.set_blocking(stream.fileno(), False)
                sel.register(stream, selectors.EVENT_READ, i)
            while sel.get_map():
                self.assertLess(time.monotonic(), deadline, 'inert route timeout')
                for key, _ in sel.select(0.05):
                    chunk = os.read(key.fileobj.fileno(), 1024)
                    if not chunk:
                        sel.unregister(key.fileobj)
                    else:
                        buffers[key.data].extend(chunk)
                        self.assertLessEqual(len(buffers[key.data]), 8 if key.data == 2 else 4096, 'inert output overflow')
            status = bytes(buffers[2])
            self.assertTrue(status.endswith(b'\n') and status[:-1].isdigit(), 'inert wait-status protocol')
            value = int(status[:-1])
            self.assertLessEqual(value, 65535)
            rc = os.waitstatus_to_exitcode(value)
            proc.stdin.write(b'R'); proc.stdin.flush(); proc.stdin.close()
            released = True
        finally:
            try:
                if not released:
                    if session_owned:
                        # This supervisor is still blocked on release; never reap
                        # it before signaling the verified owned session/group.
                        self.assertEqual(signal.getsignal(signal.SIGCHLD), signal.SIG_DFL)
                        self.assertEqual(os.getpgid(proc.pid), proc.pid)
                        self.assertEqual(os.getsid(proc.pid), proc.pid)
                        os.killpg(proc.pid, signal.SIGKILL)
                    else:
                        proc.kill()
            finally:
                proc.wait(timeout=1)
                sel.close(); status_stream.close()
                proc.stdin.close(); proc.stdout.close(); proc.stderr.close()
        self.assertEqual(proc.returncode, 0)
        return rc, buffers[:2]

    def test_cleanup_exited_leader_held_pipes(self):
        lock = self.root / 'held-lock'
        exited = self.root / 'leader-exited'
        script = "import fcntl, os, pathlib, time\nr,w=os.pipe()\npid=os.fork()\nif pid==0:\n    os.close(r)\n    held=open('held-lock','w')\n    fcntl.flock(held,fcntl.LOCK_EX)\n    os.write(w,b'1'); os.close(w)\n    time.sleep(10)\n    os._exit(0)\nos.close(w)\nassert os.read(r,1)==b'1'\nos.close(r)\npathlib.Path('leader-exited').touch()\nos._exit(0)\n"
        with self.assertRaisesRegex(AssertionError, 'inert route timeout'):
            self.capture_inert(script, timeout=0.5)
        self.assertTrue(exited.is_file())
        with lock.open('r') as stream:
            # Group signaling precedes the holder's scheduled exit; bound the
            # resource-release check without looking up or polling process IDs.
            deadline = time.monotonic() + 1
            while True:
                try:
                    fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    break
                except BlockingIOError:
                    self.assertLess(time.monotonic(), deadline, 'inert holder retained lock')
                    time.sleep(0.01)
            fcntl.flock(stream, fcntl.LOCK_UN)

    def fail_at(self, stage, **kwargs):
        rc, result = self.run_route(**kwargs)
        self.assertEqual(rc, 1)
        self.assertEqual(result['stage'], stage)
        return result

    def test_positive_and_ignored_traps(self):
        self.authority.write_text(TEXT.replace("          WORKER = r'''", "          ignored = __import__('pathlib').Path('worker-started').touch()\n          compiler = __import__('pathlib').Path('compiler-started').touch()\n          WORKER = r'''", 1))
        rc, result = self.run_route()
        self.assertEqual(rc, 0)
        self.assertEqual(result['result'], 'route-validated')
        self.assertEqual(result['reached'], 'target-baseline')
        self.assertEqual(self.binding_path.read_bytes(), self.canonical(self.binding))

    def test_context_sha_attempt(self):
        for key, value in [('EVENT', 'push'), ('REPOSITORY', 'other'), ('REF', 'other'), ('ATTEMPT', '2'), ('APPROVED_SHA', 'secret'), ('WORKFLOW_SHA', '3' * 40)]:
            with self.subTest(key=key):
                old = self.env[key]; self.env[key] = value
                self.fail_at('run-context')
                self.env[key] = old

    def test_checkout_identity(self):
        self.fail_at('authority-checkout', identity={'authority': '3' * 40})
        self.fail_at('source-checkout', identity={str(self.root / 'source'): '3' * 40})

    def test_bounded_git_failure(self):
        for mode in ('stderr', 'overflow', 'timeout'):
            with self.subTest(mode=mode):
                result = self.fail_at('authority-checkout', git_mode=mode)
                self.assertEqual(result['reached'], 'run-context')

    def test_binding_and_permission_bytes(self):
        for path in (self.binding_path, self.permission_path):
            original = path.read_bytes()
            path.write_bytes(b'secret-malformed')
            self.fail_at('input-bytes')
            path.write_bytes(original)
        self.binding_path.chmod(0o600)
        self.fail_at('input-bytes')

    def test_malformed_pinned_schema(self):
        self.binding_path.write_bytes(b'{"x":1,"x":2}')
        self.test_pins['BINDING_SHA'] = self.digest(self.binding_path.read_bytes())
        self.fail_at('input-schema')
        self.write_inputs()  # Restore valid binding before testing permission schema.
        self.permission_path.write_bytes(b'null')
        self.test_pins['PERMISSION_SHA'] = self.digest(b'null')
        self.fail_at('source-manifest')

    def test_manifest_source_contract_target(self):
        self.binding['manifest'] = '0' * 64; self.write_inputs()
        self.fail_at('source-manifest')
        self.binding['manifest'] = self.permit['sourceManifest']; self.write_inputs()
        path = self.root / 'source' / next(iter(self.files))
        original = path.read_bytes(); path.write_bytes(b'changed')
        self.fail_at('source-files'); path.write_bytes(original)
        contract = self.root / 'source' / next(iter(self.contracts))
        contract.write_bytes(b'changed'); self.fail_at('contracts')
        contract.write_bytes(b'inert-contract')
        self.env['ImageVersion'] = 'secret-target'
        result = self.fail_at('target-baseline')
        self.assertEqual(result['reached'], 'contracts')

    def test_extraction_refusal(self):
        mutations = [
            ('          def digest(raw):', "          def digest(raw=__import__('pathlib').Path('candidate-imported').touch()):"),
            ('          def digest(raw):', "          @__import__('pathlib').Path('candidate-imported').touch()\n          def digest(raw):"),
            ('          def digest(raw):', '          def digest(raw: str):'),
            ("          BASE = 'docs/planning/poc/client-framework/native-lab/'", "          BASE = __import__('pathlib').Path('candidate-imported').touch()"),
            ('          STAGE = \'run-context\'', "          digest = None\n          STAGE = 'run-context'"),
            ('          def digest(raw):', '          def absent_digest(raw):'),
            ('          def digest(raw):', '          def digest(raw):\n              return None\n          def digest(raw):'),
        ]
        for before, after in mutations:
            with self.subTest(after=after):
                self.authority.write_text(TEXT.replace(before, after, 1))
                self.fail_at('extraction')

    def test_fixed_adapter_argv(self):
        # The adapter rejects argv before Popen; this probe runs in the same inert child.
        probe = "git_identity(['/usr/bin/python3','secret'],5)"
        self.fail_at('run-context', mutation=lambda script: script.replace('result = route()', probe + '\n    result = route()'))

    def test_static_gates_and_frozen_surface(self):
        controls, route_job = TEXT.split('  route-only:\n', 1)
        controls_gate = next(line for line in controls.splitlines() if line.startswith('    if:'))
        route_gate = next(line for line in route_job.splitlines() if line.startswith('    if:'))
        disabled = '    if: ${{ false }}'
        reviewed = "    if: ${{ github.event_name == 'workflow_dispatch' && github.repository == 'EasyIndie/EasyNet' && github.ref == 'refs/heads/codex/feature/self-hosted-byos-byoc' && github.run_attempt == 1 && inputs.approved_sha == github.sha }}"
        self.assertIn((controls_gate, route_gate), ((disabled, disabled), (disabled, reviewed), (reviewed, disabled)))
        self.assertTrue(controls.endswith('          PY\n'))
        tree = ast.parse(ROUTE)
        frozen = next(ast.literal_eval(n.value) for n in tree.body if isinstance(n, ast.Assign) and isinstance(n.targets[0], ast.Name) and n.targets[0].id == 'FROZEN')
        self.assertEqual(set(frozen), set('SOURCE_SHA BINDING_SHA PERMISSION_SHA BASE FILES CONTRACTS canonical digest pairs decode stable_stat regular verify'.split()))
        self.assertNotIn('importlib', ROUTE.replace("text.index('          import hashlib, importlib.util')", 'text.index(marker)'))
        self.assertNotIn('WORKER', ROUTE)


if __name__ == '__main__':
    unittest.main()
