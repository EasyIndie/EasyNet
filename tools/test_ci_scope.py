import unittest
from unittest.mock import patch
from subprocess import CompletedProcess

from ci_scope import ALL, changed, outputs, plan, select


class ScopeTests(unittest.TestCase):
    def test_matrix(self):
        for path, expected in {
            'app/README.md': '',
            'app/ui/App.tsx': 'ui',
            'app/macos/host/src/main.rs': 'macos',
            'app/shared/apple/PacketTunnelProvider.swift': 'macos ios',
            'app/android/build-android.sh': 'android',
            'app/ios/project.yml': 'ios',
            'core/android-jni/src/lib.rs': 'rust android',
            'core/ios-ffi/src/lib.rs': 'rust ios',
            'core/src/lib.rs': 'rust macos android ios',
            'core/Cargo.lock': 'rust macos android ios core_audit',
            'app/Cargo.lock': 'macos app_audit',
            'tools/libbox.py': 'android ios macos',
        }.items():
            self.assertEqual(select([path]), set(expected.split()), path)
        self.assertEqual(select(['app/ui/a', 'app/ios/b']), {'ui', 'ios'})
        self.assertEqual(select(['.github/workflows/core.yml']), ALL)
        self.assertEqual(outputs({'macos'})['systems'], '["macos-26-intel"]')

    def test_manual_and_weekly(self):
        weekly = plan('schedule', {})
        self.assertEqual(weekly, {'rust', 'macos', 'arm64', 'ui', 'core_audit', 'app_audit'})
        self.assertEqual(outputs(weekly)['systems'], '["ubuntu-24.04", "macos-26"]')
        self.assertEqual(outputs(weekly)['rust'], 'true')
        self.assertEqual(plan('workflow_dispatch', {}), ALL)
        jobs = plan('workflow_dispatch', {'inputs': {'scope': 'linux'}})
        self.assertEqual(outputs(jobs)['systems'], '["ubuntu-24.04"]')
        self.assertEqual(outputs(jobs)['rust'], 'true')
        arm = plan('workflow_dispatch', {'inputs': {'scope': 'macos-arm64'}})
        self.assertEqual(outputs(arm)['systems'], '["macos-26"]')
        self.assertEqual(outputs(arm)['rust'], 'true')
        self.assertEqual(outputs(arm)['macos'], 'true')
        self.assertEqual(select(['tools/prepare_android_ci.sh']), {'android'})

    @patch('ci_scope.subprocess.run')
    def test_diff(self, run):
        self.assertIsNone(changed('workflow_dispatch', {}))
        self.assertIsNone(changed('push', {'before': '000'}))
        run.return_value = CompletedProcess([], 0, b'app/ui/a b\0app/android/a\0')
        result = changed('pull_request', {'pull_request': {'base': {'sha': 'a'}, 'head': {'sha': 'b'}}})
        self.assertEqual(select(result), {'ui', 'android'})
        self.assertIn('a...b', run.call_args.args[0])
        run.return_value = CompletedProcess([], 128)
        self.assertIsNone(changed('push', {'before': 'a', 'after': 'b'}))
        self.assertIn('a..b', run.call_args.args[0])
