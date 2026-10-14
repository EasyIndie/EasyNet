import ast, hashlib, json, os, pathlib, selectors, shutil, subprocess, sys, time
REPO = pathlib.Path('/Users/joker/Documents/EasyNet')
BIND = REPO / 'docs/planning/task-bindings/native-guardian-integrated-diagnostic1.json'
assert hashlib.sha256(BIND.read_bytes()).hexdigest() == 'a0f8eb369af90eb352440561e735221682abf65c670b599f9f4bba74ed42b1fc'
b = json.loads(BIND.read_text())
for relative, pin in b['preimport_pins'].items():
    raw = (REPO / relative).read_bytes()
    assert len(raw) == pin['bytes'] and hashlib.sha256(raw).hexdigest() == pin['sha256'], relative
for absolute, pin in b['baseline_preimport_pins'].items():
    raw = pathlib.Path(absolute).read_bytes()
    assert len(raw) == pin['bytes'] and hashlib.sha256(raw).hexdigest() == pin['sha256'], absolute
# Branch already statically verified by root; no Git child in this executor.
tree = ast.parse((REPO / b['test_module']).read_text())
baseline = pathlib.Path(b['ast_baseline']['path']).read_bytes()
assert len(baseline) == b['ast_baseline']['bytes'] and hashlib.sha256(baseline).hexdigest() == b['ast_baseline']['sha256']
old = ast.parse(baseline)
def methods(t, name):
    cls = next(n for n in t.body if isinstance(n, ast.ClassDef) and n.name == name)
    return {n.name: ast.dump(n, include_attributes=False) for n in cls.body if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))}
assert methods(tree, 'BuildTests') == methods(old, 'BuildTests')
assert len(methods(tree, 'BuildTests')) == 32
assert sum(n.startswith('test_') for n in methods(tree, 'BuildTests')) == 24
current = methods(tree, b['class'])
assert b['method_count'] == 1 and len(b['methods']) == 1 and len(set(b['methods'])) == b['method_count']
assert all(n in current for n in b['methods'])
old_guardian = methods(old, b['class'])
# Source changed seams are accepted and exactly pinned; retain BuildTests AST equality above.
assert all(n.split('.')[1] in current for n in b['helpers'])
ast.parse((REPO / 'docs/planning/poc/client-framework/native-lab/build.py').read_text())
consumed = json.loads((REPO / b['consumption_path']).read_text())
assert consumed['attempts_reserved'] == 1 and consumed['remaining'] == 0 and consumed['binding_sha256'] == 'a0f8eb369af90eb352440561e735221682abf65c670b599f9f4bba74ed42b1fc'
root = pathlib.Path(b['owned_root'])
assert not root.exists() and not root.is_symlink(), 'owned root already exists'
runner = "import ast, contextlib, errno, hashlib, importlib.util, io, json, math, os, pathlib, plistlib, re, selectors, shlex, signal, socket, stat, struct, subprocess, sys, tempfile, time, unittest, uuid, zlib\nfrom unittest.mock import Mock, patch\nsys.dont_write_bytecode = True\nrepo = pathlib.Path('/Users/joker/Documents/EasyNet')\nbinding_path = repo / 'docs/planning/task-bindings/native-guardian-integrated-diagnostic1.json'\nassert hashlib.sha256(binding_path.read_bytes()).hexdigest() == 'a0f8eb369af90eb352440561e735221682abf65c670b599f9f4bba74ed42b1fc'\nb = json.loads(binding_path.read_text())\nroot = pathlib.Path(b['owned_root'])\nresult_path = root / 'result.json'\nfor relative, pin in b['preimport_pins'].items():\n    raw = (repo / relative).read_bytes()\n    assert len(raw) == pin['bytes'] and hashlib.sha256(raw).hexdigest() == pin['sha256'], relative\ntempfile.tempdir = str(root / 'tmp')\nos.environ['TMPDIR'] = tempfile.tempdir\nreal_read, real_close = os.read, os.close\nstarted = time.monotonic()\nreport = dict(task=b['task'], local_consumed=1, outcome='FAILED', input_hashes=b['preimport_pins'], requested_names=b['methods'], executed_ids=[], guard_counts={}, unavailable_guards=[], failures=[], errors=[], skips=[], testsRun=0, fixture_cleanup='pending-executor')\n# Persist consumption before the first candidate import, even if import fails.\nresult_path.write_text(json.dumps(report, indent=2) + '\\n')\nexpected = ['core_injected_tests.' + b['class'] + '.' + n for n in b['methods']]\nreport.update(completed_ids=[], success_ids=[], method_statuses={}, unrun_ids=list(expected))\nactive_result = [None]\ndef persist_progress():\n    report['guard_counts'] = {n: g.call_count for n, g in guards.items()}\n    result_path.write_text(json.dumps(report, indent=2) + '\\n')\ndef raw_exception(err):\n    kind, value, tb = err\n    args = []\n    original = getattr(value, 'args', ())\n    if type(original) is tuple:\n        for arg in original[:8]:\n            if type(arg) is str: args.append(arg[:256])\n            elif arg is None or type(arg) is bool: args.append(arg)\n            elif type(arg) is int and -(1 << 53) < arg < 1 << 53: args.append(arg)\n            elif type(arg) is float and math.isfinite(arg): args.append(arg)\n            else: args.append({'type': type(arg).__name__[:128]})\n    capture_cleanup = None\n    frames = []\n    while tb is not None and len(frames) < 16:\n        code = tb.tb_frame.f_code\n        if code.co_name == 'capture':\n            rec = tb.tb_frame.f_locals.get('rec')\n            if type(rec) is dict:\n                capture_cleanup = {k: rec.get(k) for k in ('primary_error','ownership','reaped','drained','fd_closed','group_stage','group_errno')}\n                receipt = rec.get('fixture_writer_error')\n                if type(receipt) is dict:\n                    capture_cleanup['writer'] = {k: receipt.get(k) for k in ('state','error','errors','stages')}\n        frames.append([code.co_filename[:256], code.co_name[:128], tb.tb_lineno])\n        tb = tb.tb_next\n    return {'type': kind.__name__[:128], 'args': args, 'frames': frames, 'truncated': tb is not None, 'capture_cleanup': capture_cleanup}\n\nguards = {}\nmodules = {'subprocess': subprocess, 'os': os, 'signal': signal, 'network': socket, 'selector': selectors, 'fd': os}\ntry:\n    with contextlib.ExitStack() as stack:\n        for group, names in b['deny_guards'].items():\n            module = modules[group]\n            expanded = []\n            for name in names:\n                if name == 'all callable exec* and spawn* exports':\n                    expanded.extend(n for n in dir(os) if (n.startswith('exec') or n.startswith('spawn')) and callable(getattr(os, n)))\n                else:\n                    expanded.append(name.split('.')[-1])\n            for name in sorted(set(expanded)):\n                key = module.__name__ + '.' + name\n                if key in guards:\n                    continue\n                if not callable(getattr(module, name, None)):\n                    report['unavailable_guards'].append(key)\n                    continue\n                def deny(*args, _key=key, **kwargs):\n                    raise AssertionError('unmocked-effect:' + _key)\n                guard = Mock(side_effect=deny)\n                guards[key] = guard\n                stack.enter_context(patch.object(module, name, guard))\n        spec = importlib.util.spec_from_file_location('core_injected_tests', repo / b['test_module'])\n        candidate = importlib.util.module_from_spec(spec)\n        spec.loader.exec_module(candidate)\n        assert pathlib.Path(candidate.b.__file__) == repo / 'docs/planning/poc/client-framework/native-lab/build.py'\n        assert all(g.call_count == 0 for g in guards.values()), 'guard called during import'\n        class Result(unittest.TextTestResult):\n            def __init__(self, *args, **kwargs):\n                super().__init__(*args, **kwargs); active_result[0] = self\n            def _exc_info_to_string(self, err, test):\n                return json.dumps(raw_exception(err), sort_keys=True, separators=(',', ':'))\n            def startTest(self, test):\n                identifier = test.id(); report['executed_ids'].append(identifier)\n                report['method_statuses'][identifier] = 'started'\n                super().startTest(test)\n                report['testsRun'] = self.testsRun\n                report['unrun_ids'] = expected[len(report['executed_ids']):]\n                self.fixture_stack = contextlib.ExitStack()\n                persist_progress()\n            def addSuccess(self, test):\n                report['success_ids'].append(test.id()); report['method_statuses'][test.id()] = 'passed'\n                persist_progress()\n                super().addSuccess(test)\n            def addError(self, test, err):\n                report['errors'].append({'id': test.id(), 'raw': raw_exception(err)})\n                report['method_statuses'][test.id()] = 'error'\n                persist_progress()\n                super().addError(test, err)\n            def addFailure(self, test, err):\n                report['failures'].append({'id': test.id(), 'raw': raw_exception(err)})\n                report['method_statuses'][test.id()] = 'failed'\n                if test.id() in report['success_ids']: report['success_ids'].remove(test.id())\n                persist_progress()\n                super().addFailure(test, err)\n            def addSkip(self, test, reason):\n                report['skips'].append({'id': test.id(), 'reason': reason[:256] if type(reason) is str else type(reason).__name__})\n                report['method_statuses'][test.id()] = 'skipped'\n                persist_progress()\n                super().addSkip(test, reason)\n            def stopTest(self, test):\n                try:\n                    self.fixture_stack.close()\n                    calls = {n: g.call_count for n, g in guards.items() if g.call_count}\n                    if calls:\n                        try: raise AssertionError('deny guard calls: ' + repr(calls))\n                        except AssertionError: self.addFailure(test, sys.exc_info())\n                    super().stopTest(test)\n                finally:\n                    report['testsRun'] = self.testsRun\n                    report['completed_ids'].append(test.id())\n                    report['guard_counts'] = {n: g.call_count for n, g in guards.items()}\n                    persist_progress()\n        suite = unittest.TestSuite(getattr(candidate, b['class'])(name) for name in b['methods'])\n        stream = io.StringIO()\n        result = unittest.TextTestRunner(stream=stream, verbosity=2, failfast=True, resultclass=Result).run(suite)\n        report.update(testsRun=result.testsRun, unittest_output=stream.getvalue())\n        expected = ['core_injected_tests.' + b['class'] + '.' + n for n in b['methods']]\n        report['guard_counts'] = {n: g.call_count for n, g in guards.items()}\n        assert report['executed_ids'] == expected[:result.testsRun], 'execution IDs must be bound prefix'\n        report['unrun_ids'] = expected[result.testsRun:]\n        assert all(g.call_count == 0 for g in guards.values()), 'guard calls after suite'\n        assert not list((root / 'tmp').iterdir()), 'fixture residue'\n        if result.wasSuccessful():\n            assert result.testsRun == b['method_count'] and report['executed_ids'] == expected and report['completed_ids'] == expected and report['success_ids'] == expected and all(v == 'passed' for v in report['method_statuses'].values()) and not result.skipped\n            report['outcome'] = 'PASS-pending-cleanup'\nexcept BaseException as exc:\n    report['harness_error'] = raw_exception(sys.exc_info())\nfinally:\n    if active_result[0] is not None: report['testsRun'] = active_result[0].testsRun\n    report['unrun_ids'] = expected[len(report['executed_ids']):]\n    report['guard_counts'] = {n: g.call_count for n, g in guards.items()}\n    report['elapsed_seconds'] = time.monotonic() - started\n    result_path.write_text(json.dumps(report, indent=2) + '\\n')\n    print(json.dumps({'outcome': report['outcome'], 'testsRun': report['testsRun'], 'executed': report['executed_ids'], 'harness_error': report.get('harness_error')}))\n"
harness_raw = (REPO / 'docs/planning/task-results/G0/native-guardian-integrated-diagnostic1-harness.py').read_bytes()
assert harness_raw == runner.encode() and hashlib.sha256(harness_raw).hexdigest() == '5a7b6ce08fdf188b8cf0897a2653ba43c8546706bfd3e35ca786db29de4b4117'
root.mkdir(mode=0o700)
assert root.stat().st_uid == os.getuid() and root.stat().st_mode & 0o777 == 0o700
(root / 'tmp').mkdir(mode=0o700)
(root / 'runner.py').write_text(runner)
runner_hash = hashlib.sha256(runner.encode()).hexdigest()
env = dict(os.environ, TMPDIR=str(root / 'tmp'), PYTHONDONTWRITEBYTECODE='1')
start = time.monotonic()
# Only this direct child executes candidate code; externally held until completion.
p = subprocess.Popen([sys.executable, '-B', str(root / 'runner.py')], cwd=REPO, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
sel = selectors.DefaultSelector()
sel.register(p.stdout, selectors.EVENT_READ)
output = bytearray()
limit_reason = None
while sel.get_map():
    remaining = 58 - (time.monotonic() - start)  # reserve2s for held runner kill/reap within60s
    if remaining <= 0:
        limit_reason = 'external-60s-limit'; p.kill(); break
    for key, _ in sel.select(min(remaining, 0.1)):
        chunk = os.read(key.fileobj.fileno(), 4096)
        if not chunk:
            sel.unregister(key.fileobj)
        else:
            output.extend(chunk)
            if len(output) > 16384:
                limit_reason = 'external-16KiB-limit'; p.kill(); break
    if limit_reason:
        break
p.wait(timeout=2)
p.stdout.close(); sel.close()
report = json.loads((root / 'result.json').read_text())
report.update(runner_sha256=runner_hash, executor_elapsed_seconds=time.monotonic()-start, runner_returncode=p.returncode, combined_output_bytes=len(output), combined_output=bytes(output[:16384]).decode(errors='replace'), external_limit_reason=limit_reason, preflight={'pins': 'passed', 'old_methods':32, 'old_tests':24, 'AST_only':'passed','ast_baseline':b['ast_baseline']})
evidence = REPO / 'docs/planning/task-results/G0'
# Restrict cleanup to the exact files created by this executor and an empty tmp.
assert set(x.name for x in root.iterdir()) == {'runner.py', 'result.json', 'tmp'}
assert not list((root / 'tmp').iterdir()), 'owned fixture left residue'
assert root.stat().st_uid == os.getuid() and not root.is_symlink()
(root / 'runner.py').unlink(); (root / 'result.json').unlink(); (root / 'tmp').rmdir(); root.rmdir()
report['fixture_cleanup'] = 'owned-root-removed' if not root.exists() else 'FAILED'
report['outcome'] = 'PASS' if report['outcome'] == 'PASS-pending-cleanup' and not limit_reason and p.returncode == 0 and report['fixture_cleanup'] == 'owned-root-removed' else 'FAILED'
(evidence / 'native-guardian-integrated-diagnostic1-result.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps({'outcome':report['outcome'],'testsRun':report['testsRun'],'runner_sha256':runner_hash,'elapsed':report['executor_elapsed_seconds'],'cleanup':report['fixture_cleanup'],'errors':report['errors'],'failures':report['failures'],'harness_error':report.get('harness_error')}))
