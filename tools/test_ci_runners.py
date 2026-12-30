import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / '.github/workflows'


class RunnerPolicyTests(unittest.TestCase):
    def test_all_runner_labels_are_pinned(self):
        for path in WORKFLOWS.glob('*.yml'):
            text = path.read_text()
            self.assertNotRegex(text, r'runs-on:\s*(ubuntu|macos|windows)-latest', path.name)
        core = (WORKFLOWS / 'core.yml').read_text()
        self.assertIn("inputs.ios_runner || 'xcode-27'", core)
        libbox = (WORKFLOWS / 'libbox.yml').read_text()
        self.assertIn("inputs.macos_runner || 'macos-26-intel'", libbox)
        self.assertNotIn('macos-15', libbox)

    def test_release_workflows_have_runner_override_defaults(self):
        defaults = {
            'ios-release.yml': 'xcode-27',
            'macos-release.yml': 'macos-26',
            'macos-appstore.yml': 'macos-26',
            'notarize-preview.yml': 'macos-26',
            'apple-upload-pkg.yml': 'macos-26',
            'asc-metadata.yml': 'macos-26',
        }
        for name, label in defaults.items():
            text = (WORKFLOWS / name).read_text()
            self.assertIn("        default: \"" + label + "\"", text, name)
            self.assertIn("runs-on: ${{ inputs.runner || '" + label + "' }}", text, name)

    def test_retry_only_accepts_current_macos_pools(self):
        text = (WORKFLOWS / 'retry-apple.yml').read_text()
        for label in ('xcode-27', 'macos-26-intel', 'macos-26'):
            self.assertIn(f'.labels == ["{label}"]', text)
        self.assertNotIn('macos-15', text)

    def test_core_schedule_is_full_arm64_regression(self):
        scope = (ROOT / 'tools/ci_scope.py').read_text()
        self.assertIn("'macos-arm64': {'rust', 'macos', 'arm64', 'macos_only'}", scope)
        self.assertIn("MACOS_INTEL = 'macos-26-intel'", scope)
        self.assertIn("MACOS_ARM64 = 'macos-26'", scope)


if __name__ == '__main__':
    unittest.main()
