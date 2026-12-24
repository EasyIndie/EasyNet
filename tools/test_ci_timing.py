import unittest

from ci_timing import summarize


class Timing(unittest.TestCase):
    def test_no_runner(self):
        job = dict(name='ios', status='completed', conclusion='cancelled', steps=[])
        self.assertEqual(summarize(job)[1:4], ['cancelled', '-', '-'])

    def test_queue_and_longest(self):
        times = [f'2026-12-24T00:00:0{n}Z' for n in range(5)]
        job = dict(name='rust', status='completed', conclusion='success',
                   created_at=times[0], started_at=times[1], completed_at=times[4],
                   steps=[dict(name='setup', started_at=times[1], completed_at=times[2]),
                          dict(name='test', started_at=times[2], completed_at=times[4])])
        self.assertEqual(summarize(job)[2:], [1, 3, '2s test'])

    def test_reused_job(self):
        earlier, later = '2026-12-24T00:00:00Z', '2026-12-24T00:10:00Z'
        job = dict(name='check', status='completed', conclusion='success',
                   created_at=later, started_at=earlier, completed_at=earlier,
                   steps=[dict(name='test', started_at=earlier, completed_at=earlier)])
        self.assertEqual(summarize(job)[2], 'reused')
