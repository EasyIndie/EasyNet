"""Lazy fixtures: extract helpers only; never import or execute the native driver."""
import ast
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


if __name__ == '__main__':
    unittest.main()
