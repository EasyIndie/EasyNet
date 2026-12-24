import unittest
from pathlib import Path
from unittest.mock import patch

from bats_files import main


class ParallelBats(unittest.TestCase):
    @patch('builtins.print')
    @patch('bats_files.subprocess.run')
    def test_failure_and_filter(self, run, _):
        run.return_value.returncode = 1
        run.return_value.stdout = 'failed'
        with patch.object(Path, 'glob', return_value=[Path('one.bats')]):
            self.assertEqual(main(2, ['--filter-tags', '!network,!client']), 1)
        self.assertEqual(run.call_args[0][0][-3:], ['--filter-tags', '!network,!client', 'one.bats'])

    @patch('builtins.print')
    @patch('bats_files.subprocess.run')
    def test_full_suite(self, run, _):
        run.return_value.returncode = 0
        with patch.object(Path, 'glob', return_value=[Path('a.bats'), Path('b.bats')]):
            self.assertEqual(main(2, []), 0)
        self.assertEqual(run.call_count, 2)
        self.assertNotIn('--filter-tags', run.call_args[0][0])
