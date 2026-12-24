"""Report queue time and longest step for each GitHub Actions job."""
import argparse
import json
import subprocess
from datetime import datetime


def seconds(start, end):
    def parse(value):
        return datetime.fromisoformat(value.replace('Z', '+00:00'))
    return int((parse(end) - parse(start)).total_seconds())


def summarize(job):
    steps = [s for s in job.get('steps', []) if s.get('started_at') and s.get('completed_at')]
    status = job.get('conclusion') or job['status']
    if not steps:
        return [job['name'], status, '-', '-', 'no completed steps']
    longest = max(steps, key=lambda s: seconds(s['started_at'], s['completed_at']))
    start = job['started_at']
    duration = seconds(start, job['completed_at']) if job.get('completed_at') else '-'
    return [job['name'], status, seconds(job['created_at'], start), duration,
            f"{seconds(longest['started_at'], longest['completed_at'])}s {longest['name']}"]


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('runs', nargs='+', type=int)
    for run in parser.parse_args().runs:
        data = subprocess.check_output(['gh', 'api', '--paginate', '--slurp',
            f'repos/{{owner}}/{{repo}}/actions/runs/{run}/jobs?per_page=100'])
        print(f'Run {run}: job\tstatus\tqueue(s)\trun(s)\tlongest step')
        for page in json.loads(data):
            for job in page['jobs']:
                print(*summarize(job), sep='\t')
