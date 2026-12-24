import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import libbox


class LibboxTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_corrupt_download_preserves_existing(self):
        target = self.root / 'libbox.aar'
        target.write_bytes(b'old')

        def download(command, check):
            Path(command[-2]).write_bytes(b'corrupt')

        with patch('libbox.subprocess.run', side_effect=download):
            with self.assertRaisesRegex(ValueError, 'SHA-256'):
                libbox.install('android', self.root)
        self.assertEqual(target.read_bytes(), b'old')

    def test_installed_copy_is_reused_offline(self):
        target = self.root / 'libbox.aar'
        target.write_bytes(b'cached')
        with patch.dict(libbox.INSTALLED, android=libbox.digest(target)), patch('libbox.subprocess.run') as run:
            libbox.install('android', self.root)
            run.assert_not_called()

    def test_framework_fingerprint_covers_symlinks_and_bytes(self):
        binary = self.root / 'binary'
        link = self.root / 'link'
        binary.write_bytes(b'a')
        link.symlink_to('binary')
        before = libbox.fingerprint(self.root)
        binary.write_bytes(b'b')
        after = libbox.fingerprint(self.root)
        self.assertNotEqual(before, after)
        link.unlink()
        link.symlink_to('missing')
        self.assertNotEqual(after, libbox.fingerprint(self.root))

    def test_workflows(self):
        workflows = libbox.ROOT / '.github/workflows'
        for path in workflows.glob('*.yml'):
            if path.stem != 'libbox':
                self.assertNotRegex(path.read_text(), r'setup-go@|build-libbox|gomobile', path.name)
        for platform in libbox.SHA:
            command = f'python3 tools/libbox.py {platform}'
            if platform == 'android':
                self.assertIn(command, (libbox.ROOT / 'tools/prepare_android_ci.sh').read_text())
                continue
            self.assertIn(command, (workflows / f'{platform}-release.yml').read_text())
            for name in (['core'] if platform != 'macos' else ['macos-appstore', 'notarize-preview']):
                self.assertIn(command, (workflows / f'{name}.yml').read_text())
        self.assertIn('EASYNET_PIN_SINGBOX_VERSION="' + libbox.TAG.split('-v')[1].split('-r')[0] + '"',
                      (libbox.ROOT / 'server/core/pins.sh').read_text())
