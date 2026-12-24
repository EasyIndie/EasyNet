"""Select and time local checks. Never dispatch a build or contact a store."""
import argparse
import os
from pathlib import Path
import shlex
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
CHECKS = {
    'base': [('.', 'git diff --check'), ('.', 'git diff --cached --check'),
             ('.', 'bash server/check_version_consistency.sh')],
    'ci': [('.', 'actionlint')],
    'release': [('.', "python3 -m unittest discover -s tools -p 'test_*.py'"),
                ('.', 'bats tests/test_mobile_release.bats tests/test_macos_pkg.bats tests/test_release_signing.bats')],
    'ui': [('app/ui', 'nsh check'), ('app/ui', 'nsh test')],
    'core': [('core', 'cargo fmt -- --check'), ('core', 'cargo test --workspace --locked')],
    'macos': [('app', 'cargo check --workspace --locked')],
    'server': [('.', 'bash tests/run_all_tests.bash')],
}


def select(paths):
    scopes = {'base'}
    for path in paths:
        if path.startswith('.github/'):
            scopes.update(('ci', 'release'))
        if path.startswith(('app/', 'tools/', 'docs/assets/store/', 'docs/play-store-listing.md',
                            'tests/test_mobile_release', 'tests/test_macos_pkg', 'tests/test_release_signing')) or path == 'VERSION':
            scopes.add('release')
        if path.startswith('app/ui/'):
            scopes.add('ui')
        if path.startswith('core/'):
            scopes.add('core')
        if path.startswith(('core/', 'app/macos/', 'app/Cargo.', 'app/shared/')) and sys.platform == 'darwin':
            scopes.add('macos')
        if path.startswith(('server/', 'tests/')) and not path.startswith(
                ('tests/test_mobile_release.', 'tests/test_macos_pkg.', 'tests/test_release_signing.')):
            scopes.add('server')
    return scopes


def changed(base):
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=ROOT)
    start = git('merge-base', base, 'HEAD').strip().decode()
    paths = git('diff', '--no-renames', '--name-only', '-z', start)
    paths += git('ls-files', '--others', '--exclude-standard', '-z')
    return [os.fsdecode(p) for p in paths.split(b'\0') if p]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--base', default='main')
    parser.add_argument('--plan', action='store_true')
    parser.add_argument('scopes', nargs='*', help='Default: changed files. Options: ' + ', '.join(CHECKS))
    args = parser.parse_args()
    selected = {'base', *args.scopes} if args.scopes else select(changed(args.base))
    if selected - CHECKS.keys():
        parser.error('Unknown scopes: ' + ', '.join(selected - CHECKS.keys()))
    if len(selected) == 1:
        print('Only basic checks selected. Specify a scope for platform or feature tests.')
    for scope, commands in CHECKS.items():
        if scope not in selected:
            continue
        for directory, command in commands:
            if scope == 'release' and command.startswith('bats ') and 'server' in selected:
                continue  # Already included by the fast suite.
            print(f'[{scope}] {directory} $ {command}', flush=True)
            if not args.plan:
                start = time.monotonic()
                env = os.environ.copy()
                if scope == 'server':
                    env.setdefault('EASYNET_TEST_JOBS', str(min(4, os.cpu_count() or 1)))
                result = subprocess.run(shlex.split(command), cwd=ROOT/directory, env=env)
                print(f'{time.monotonic()-start:.2f}s exit={result.returncode}', flush=True)
                if result.returncode:
                    return result.returncode
    return 0


if __name__ == '__main__':
    sys.exit(main())
