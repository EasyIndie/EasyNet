"""Run independent Bats files in parallel when GNU parallel and rush are absent."""
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
import subprocess
import sys
import time


def run_file(path, options):
    start = time.monotonic()
    result = subprocess.run(['bats', '--timing', '--formatter', 'tap', *options, str(path)],
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    return result, time.monotonic() - start


def main(jobs, options):
    files = sorted((Path(__file__).resolve().parents[1] / 'tests').glob('*.bats'))
    if not files or jobs < 1:
        sys.exit('Expected Bats files and a positive worker count')
    failures = 0
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        tasks = {pool.submit(run_file, f, options): f for f in files}
        for task in as_completed(tasks):
            result, elapsed = task.result()
            print(f'{tasks[task].name} ({elapsed:.1f}s) exit={result.returncode}', flush=True)
            if result.returncode:
                failures += 1
                print(result.stdout, flush=True)
    print(f'{len(files)} files, {failures} failed')
    return int(failures != 0)


if __name__ == '__main__':
    sys.exit(main(int(sys.argv[1]), sys.argv[2:]))
