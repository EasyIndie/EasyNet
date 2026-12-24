import unittest
from unittest.mock import patch

from iterate import select


class LocalChecks(unittest.TestCase):
    def test_docs_and_store(self):
        self.assertEqual(select(['README.md']), {'base'})
        self.assertEqual(select(['docs/play-store-listing.md']), {'base', 'release'})

    @patch("iterate.sys.platform", "linux")
    def test_combined(self):
        self.assertEqual(select(['core/src/lib.rs', 'app/ui/App.tsx', 'server/deploy.sh']),
                         {'base', 'core', 'ui', 'release', 'server'})

    def test_ci_and_release(self):
        self.assertEqual(select(['.github/workflows/tests.yml']), {'base', 'release', 'ci'})
        self.assertEqual(select(['tests/test_mobile_release.bats']), {'base', 'release'})

    @patch('iterate.sys.platform', 'darwin')
    def test_macos(self):
        self.assertIn('macos', select(['app/macos/host/src/main.rs']))
        self.assertIn('macos', select(['core/mobile-bridge/src/lib.rs']))
