import unittest
from unittest.mock import patch

from internal_beta import ROOT, main, plan


class BetaTest(unittest.TestCase):
    def test_default_build_only(self):
        cmds = plan('a'*40, '0.13.6', {'ios', 'macos', 'android'}, 29, False)
        self.assertEqual(len(cmds), 3)
        for cmd in cmds:
            self.assertIn('ref=' + 'a'*40, cmd)
            self.assertIn('version=0.13.6', cmd)
            self.assertNotIn('release_tag', str(cmd))
        self.assertIn('upload_testflight=false', cmds[0])
        self.assertIn('upload_appstore=false', cmds[1])
        self.assertIn('build_only=true', cmds[2])

    def test_upload_requires_positive_build(self):
        for build in (None, 0, -1):
            with self.assertRaises(ValueError):
                plan('a'*40, '0.13.6', {'ios'}, build, True)
        cmds = plan('a'*40, '0.13.6', {'ios', 'macos'}, 29, True)
        self.assertIn('upload_testflight=true', cmds[0])
        self.assertIn('upload_appstore=true', cmds[1])

    @patch('internal_beta.subprocess.run')
    @patch('internal_beta.read')
    @patch('builtins.print')
    def test_no_dispatch_without_opt_in_or_safe_workflow(self, _, read, run):
        read.side_effect = ['a'*40, '0.13.6', 'a'*40, '0.13.6', 'legacy workflow']
        with patch('sys.argv', ['internal_beta.py', 'ios', '--build', '29', '--upload-testflight']):
            main()
        with patch('sys.argv', ['internal_beta.py', 'android', '--dispatch']):
            with self.assertRaises(SystemExit):
                main()
        run.assert_not_called()

    def test_android_gates(self):
        workflow = (ROOT/'.github/workflows/android-release.yml').read_text()
        for command in ('gh release upload', 'EasyIndie/EasyRelease/play-version@android-v0.6.0', 'EasyIndie/EasyRelease/play-publish@android-v0.6.0'):
            step = workflow.split(command, 1)
            self.assertEqual(len(step), 2)
            self.assertIn('if: inputs.build_only != true', step[0].rsplit('- name:', 1)[1])


if __name__ == '__main__':
    unittest.main()
