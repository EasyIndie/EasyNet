import ast, contextlib, errno, hashlib, importlib.util, io, json, math, os, pathlib, plistlib, re, selectors, shlex, signal, socket, stat, struct, subprocess, sys, tempfile, time, unittest, uuid, zlib
from unittest.mock import Mock, patch
sys.dont_write_bytecode = True
repo = pathlib.Path('/Users/joker/Documents/EasyNet')
binding_path = repo / 'docs/planning/task-bindings/native-guardian-integrated-diagnostic1.json'
assert hashlib.sha256(binding_path.read_bytes()).hexdigest() == 'a0f8eb369af90eb352440561e735221682abf65c670b599f9f4bba74ed42b1fc'
b = json.loads(binding_path.read_text())
root = pathlib.Path(b['owned_root'])
result_path = root / 'result.json'
for relative, pin in b['preimport_pins'].items():
    raw = (repo / relative).read_bytes()
    assert len(raw) == pin['bytes'] and hashlib.sha256(raw).hexdigest() == pin['sha256'], relative
tempfile.tempdir = str(root / 'tmp')
os.environ['TMPDIR'] = tempfile.tempdir
real_read, real_close = os.read, os.close
started = time.monotonic()
report = dict(task=b['task'], local_consumed=1, outcome='FAILED', input_hashes=b['preimport_pins'], requested_names=b['methods'], executed_ids=[], guard_counts={}, unavailable_guards=[], failures=[], errors=[], skips=[], testsRun=0, fixture_cleanup='pending-executor')
# Persist consumption before the first candidate import, even if import fails.
result_path.write_text(json.dumps(report, indent=2) + '\n')
expected = ['core_injected_tests.' + b['class'] + '.' + n for n in b['methods']]
report.update(completed_ids=[], success_ids=[], method_statuses={}, unrun_ids=list(expected))
active_result = [None]
def persist_progress():
    report['guard_counts'] = {n: g.call_count for n, g in guards.items()}
    result_path.write_text(json.dumps(report, indent=2) + '\n')
def raw_exception(err):
    kind, value, tb = err
    args = []
    original = getattr(value, 'args', ())
    if type(original) is tuple:
        for arg in original[:8]:
            if type(arg) is str: args.append(arg[:256])
            elif arg is None or type(arg) is bool: args.append(arg)
            elif type(arg) is int and -(1 << 53) < arg < 1 << 53: args.append(arg)
            elif type(arg) is float and math.isfinite(arg): args.append(arg)
            else: args.append({'type': type(arg).__name__[:128]})
    capture_cleanup = None
    frames = []
    while tb is not None and len(frames) < 16:
        code = tb.tb_frame.f_code
        if code.co_name == 'capture':
            rec = tb.tb_frame.f_locals.get('rec')
            if type(rec) is dict:
                capture_cleanup = {k: rec.get(k) for k in ('primary_error','ownership','reaped','drained','fd_closed','group_stage','group_errno')}
                receipt = rec.get('fixture_writer_error')
                if type(receipt) is dict:
                    capture_cleanup['writer'] = {k: receipt.get(k) for k in ('state','error','errors','stages')}
        frames.append([code.co_filename[:256], code.co_name[:128], tb.tb_lineno])
        tb = tb.tb_next
    return {'type': kind.__name__[:128], 'args': args, 'frames': frames, 'truncated': tb is not None, 'capture_cleanup': capture_cleanup}

guards = {}
modules = {'subprocess': subprocess, 'os': os, 'signal': signal, 'network': socket, 'selector': selectors, 'fd': os}
try:
    with contextlib.ExitStack() as stack:
        for group, names in b['deny_guards'].items():
            module = modules[group]
            expanded = []
            for name in names:
                if name == 'all callable exec* and spawn* exports':
                    expanded.extend(n for n in dir(os) if (n.startswith('exec') or n.startswith('spawn')) and callable(getattr(os, n)))
                else:
                    expanded.append(name.split('.')[-1])
            for name in sorted(set(expanded)):
                key = module.__name__ + '.' + name
                if key in guards:
                    continue
                if not callable(getattr(module, name, None)):
                    report['unavailable_guards'].append(key)
                    continue
                def deny(*args, _key=key, **kwargs):
                    raise AssertionError('unmocked-effect:' + _key)
                guard = Mock(side_effect=deny)
                guards[key] = guard
                stack.enter_context(patch.object(module, name, guard))
        spec = importlib.util.spec_from_file_location('core_injected_tests', repo / b['test_module'])
        candidate = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(candidate)
        assert pathlib.Path(candidate.b.__file__) == repo / 'docs/planning/poc/client-framework/native-lab/build.py'
        assert all(g.call_count == 0 for g in guards.values()), 'guard called during import'
        class Result(unittest.TextTestResult):
            def __init__(self, *args, **kwargs):
                super().__init__(*args, **kwargs); active_result[0] = self
            def _exc_info_to_string(self, err, test):
                return json.dumps(raw_exception(err), sort_keys=True, separators=(',', ':'))
            def startTest(self, test):
                identifier = test.id(); report['executed_ids'].append(identifier)
                report['method_statuses'][identifier] = 'started'
                super().startTest(test)
                report['testsRun'] = self.testsRun
                report['unrun_ids'] = expected[len(report['executed_ids']):]
                self.fixture_stack = contextlib.ExitStack()
                persist_progress()
            def addSuccess(self, test):
                report['success_ids'].append(test.id()); report['method_statuses'][test.id()] = 'passed'
                persist_progress()
                super().addSuccess(test)
            def addError(self, test, err):
                report['errors'].append({'id': test.id(), 'raw': raw_exception(err)})
                report['method_statuses'][test.id()] = 'error'
                persist_progress()
                super().addError(test, err)
            def addFailure(self, test, err):
                report['failures'].append({'id': test.id(), 'raw': raw_exception(err)})
                report['method_statuses'][test.id()] = 'failed'
                if test.id() in report['success_ids']: report['success_ids'].remove(test.id())
                persist_progress()
                super().addFailure(test, err)
            def addSkip(self, test, reason):
                report['skips'].append({'id': test.id(), 'reason': reason[:256] if type(reason) is str else type(reason).__name__})
                report['method_statuses'][test.id()] = 'skipped'
                persist_progress()
                super().addSkip(test, reason)
            def stopTest(self, test):
                try:
                    self.fixture_stack.close()
                    calls = {n: g.call_count for n, g in guards.items() if g.call_count}
                    if calls:
                        try: raise AssertionError('deny guard calls: ' + repr(calls))
                        except AssertionError: self.addFailure(test, sys.exc_info())
                    super().stopTest(test)
                finally:
                    report['testsRun'] = self.testsRun
                    report['completed_ids'].append(test.id())
                    report['guard_counts'] = {n: g.call_count for n, g in guards.items()}
                    persist_progress()
        suite = unittest.TestSuite(getattr(candidate, b['class'])(name) for name in b['methods'])
        stream = io.StringIO()
        result = unittest.TextTestRunner(stream=stream, verbosity=2, failfast=True, resultclass=Result).run(suite)
        report.update(testsRun=result.testsRun, unittest_output=stream.getvalue())
        expected = ['core_injected_tests.' + b['class'] + '.' + n for n in b['methods']]
        report['guard_counts'] = {n: g.call_count for n, g in guards.items()}
        assert report['executed_ids'] == expected[:result.testsRun], 'execution IDs must be bound prefix'
        report['unrun_ids'] = expected[result.testsRun:]
        assert all(g.call_count == 0 for g in guards.values()), 'guard calls after suite'
        assert not list((root / 'tmp').iterdir()), 'fixture residue'
        if result.wasSuccessful():
            assert result.testsRun == b['method_count'] and report['executed_ids'] == expected and report['completed_ids'] == expected and report['success_ids'] == expected and all(v == 'passed' for v in report['method_statuses'].values()) and not result.skipped
            report['outcome'] = 'PASS-pending-cleanup'
except BaseException as exc:
    report['harness_error'] = raw_exception(sys.exc_info())
finally:
    if active_result[0] is not None: report['testsRun'] = active_result[0].testsRun
    report['unrun_ids'] = expected[len(report['executed_ids']):]
    report['guard_counts'] = {n: g.call_count for n, g in guards.items()}
    report['elapsed_seconds'] = time.monotonic() - started
    result_path.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({'outcome': report['outcome'], 'testsRun': report['testsRun'], 'executed': report['executed_ids'], 'harness_error': report.get('harness_error')}))
