"""Select Core jobs from the complete push or PR diff. Unknown bases run all."""
import json
import os
from pathlib import Path
import subprocess

ALL = {'rust', 'macos', 'android', 'ios', 'ui', 'core_audit', 'app_audit'}
# Explicit labels: macOS 26 is the current stable arm64 image; macOS 26 Intel
# is the independent Intel pool used for daily PR checks.
MACOS_INTEL = 'macos-26-intel'
MACOS_ARM64 = 'macos-26'


def select(paths):
    jobs = set()
    for path in paths:
        if path in {'.github/workflows/core.yml', 'tools/ci_scope.py', 'VERSION'}:
            return ALL.copy()
        if path.endswith('.md'):
            continue
        if path.startswith('core/'):
            if path.endswith(('Cargo.toml', 'Cargo.lock')):
                jobs.add('core_audit')
            if path.startswith('core/android-jni/'):
                jobs.update(('rust', 'android'))
            elif path.startswith('core/ios-ffi/'):
                jobs.update(('rust', 'ios'))
            elif path.startswith(('core/tests/', 'core/fuzz/')):
                jobs.add('rust')
            else:
                jobs.update(('rust', 'macos', 'ios', 'android'))
        elif path.startswith('app/ui/'):
            jobs.add('ui')
        elif path.startswith('app/android/') or path == 'tools/prepare_android_ci.sh':
            jobs.add('android')
        elif path.startswith('app/ios/'):
            jobs.add('ios')
        elif path.startswith(('app/macos/', 'app/Cargo.')):
            jobs.add('macos')
            if path.endswith(('Cargo.toml', 'Cargo.lock')):
                jobs.add('app_audit')
        elif path.startswith('app/shared/apple/'):
            jobs.update(('macos', 'ios'))
        elif path.startswith('app/') or path == 'tools/libbox.py':
            jobs.update(('macos', 'android', 'ios'))
        elif path == 'server/core/pins.sh':
            jobs.add('rust')
    return jobs


def changed(event, payload):
    if event == 'pull_request':
        pr = payload['pull_request']
        revision = pr['base']['sha'] + '...' + pr['head']['sha']
    elif event == 'push' and payload.get('before', '').strip('0'):
        revision = payload['before'] + '..' + payload['after']
    else:
        return None
    result = subprocess.run(['git', 'diff', '--no-renames', '--name-only', '-z', revision, '--'],
                            stdout=subprocess.PIPE)
    if result.returncode:
        return None
    return [os.fsdecode(name) for name in result.stdout.split(b'\0') if name]


def plan(event, payload):
    if event == 'schedule':
        # Weekly full regression: Linux + macOS 26 ARM64 Rust checks, macOS
        # host check, shared UI checks, and both dependency audits.
        return {'rust', 'macos', 'arm64', 'ui', 'core_audit', 'app_audit'}
    if event == 'workflow_dispatch':
        scope = payload.get('inputs', {}).get('scope', 'all')
        return {
            'all': ALL, 'linux': {'rust', 'linux_only'}, 'macos': {'macos'},
            'macos-arm64': {'rust', 'macos', 'arm64', 'macos_only'},
            'ui': {'ui'}, 'ios': {'ios'}, 'android': {'android'},
            'audit': {'core_audit', 'app_audit'},
        }[scope]
    paths = changed(event, payload)
    return ALL if paths is None else select(paths)


def outputs(jobs):
    result = {job: str(job in jobs).lower() for job in sorted(ALL)}
    mac = MACOS_ARM64 if 'arm64' in jobs else MACOS_INTEL
    if 'linux_only' in jobs:
        systems = ['ubuntu-24.04']
    elif 'macos_only' in jobs:
        systems = [mac]
    else:
        systems = ['ubuntu-24.04', mac] if 'rust' in jobs else [mac]
    result['systems'] = json.dumps(systems)
    return result


if __name__ == '__main__':
    jobs = plan(os.environ['GITHUB_EVENT_NAME'], json.loads(Path(os.environ['GITHUB_EVENT_PATH']).read_text()))
    print('Selected checks:', sorted(jobs))
    with open(os.environ['GITHUB_OUTPUT'], 'a') as out:
        for name, value in outputs(jobs).items():
            print(f'{name}={value}', file=out)
