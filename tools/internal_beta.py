"""Plan or dispatch internal builds from the current origin/main only."""
import argparse
from pathlib import Path
import re
import shlex
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
REPO = 'EasyIndie/EasyNet'
WORKFLOWS = {'ios': 'ios-release.yml', 'macos': 'macos-appstore.yml',
             'android': 'android-release.yml'}


def plan(sha, version, targets, build, upload):
    if not re.fullmatch('[0-9a-f]{40}', sha) or not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('Invalid commit or VERSION')
    if upload and not targets.intersection({'ios', 'macos'}):
        raise ValueError('TestFlight requires an Apple target')
    commands = []
    for target, workflow in WORKFLOWS.items():
        if target not in targets:
            continue
        args = ['gh', 'workflow', 'run', workflow, '--repo', REPO, '--ref', 'main',
                '-f', 'ref=' + sha, '-f', 'version=' + version]
        if target == 'android':
            args += ['-f', 'build_only=true']
        else:
            if not build or build < 1:
                raise ValueError('Apple requires a positive --build number')
            flag = 'upload_testflight' if target == 'ios' else 'upload_appstore'
            args += ['-f', f'build_number={build}', '-f', f'{flag}={str(upload).lower()}']
        commands.append(args)
    return commands


def read(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('targets', nargs='+', choices=list(WORKFLOWS))
    p.add_argument('--build', type=int, help='Unused build number for both Apple platforms')
    p.add_argument('--upload-testflight', action='store_true')
    p.add_argument('--dispatch', action='store_true', help='Run the plan instead of printing it')
    args = p.parse_args()
    sha = read('git', 'rev-parse', 'origin/main')
    version = read('git', 'show', sha + ':VERSION')
    commands = plan(sha, version, set(args.targets), args.build, args.upload_testflight)
    for cmd in commands:
        print(shlex.join(cmd), flush=True)
    if not args.dispatch:
        return
    if 'android' in args.targets and 'build_only:' not in read(
            'git', 'show', sha + ':.github/workflows/android-release.yml'):
        sys.exit('Android build_only is not available on origin/main. Nothing dispatched.')
    for cmd in commands:
        if read('gh', 'api', f'repos/{REPO}/commits/main', '--jq', '.sha') != sha:
            sys.exit('Remote main changed. Fetch and check already dispatched runs before retrying.')
        subprocess.run(cmd, cwd=ROOT, check=True)


if __name__ == '__main__':
    main()
