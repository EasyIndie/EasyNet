"""Install pinned libbox binaries. Run from any directory with Python 3.9+."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TAG = 'libbox-v1.14.12-r1'
BASE = f'https://github.com/EasyIndie/EasyNet/releases/download/{TAG}'
SHA = {
    'android': 'efb52119d7b1c4311b66c4059272f4164ea2a1ee2ead87136bae21ef13066bc0',
    'ios': 'b389659c8b602ed38feebc5e3e3e07c6ceb965171f2ebc56dbcb35ac719a857f',
    'macos': 'a982d6c59e5b705e4a65b6b32a20242ee91c0f32b959ca64ce30fc8cc3492d5a',
}
INSTALLED = {
    'android': SHA['android'],
    'ios': 'd6d8cc2c4d49d3f1c4e08964eae21d4a524cc6a6c610f19b42a3e138fab629f5',
    'macos': '817238c3c60e0a2df7abd42fb5a6567082cf9b3cfdb6e3c78c5986e005faaaad',
}


def digest(path):
    result = hashlib.sha256()
    with path.open('rb') as src:
        for chunk in iter(lambda: src.read(1024 * 1024), b''):
            result.update(chunk)
    return result.hexdigest()


def fingerprint(path):
    if path.is_symlink():
        raise ValueError(f'Unexpected symlink at {path}')
    if path.is_file():
        return digest(path)
    result = hashlib.sha256()
    for item in sorted(path.rglob('*')):
        if item.is_symlink():
            value = 'link:' + os.readlink(item)
        elif item.is_file():
            value = digest(item)
        else:
            continue
        result.update(f'{item.relative_to(path)}\0{value}\0'.encode())
    return result.hexdigest()


def install(platform, dest):
    android = platform == 'android'
    asset = 'libbox.aar' if android else f'{platform}.tar.gz'
    target = dest / ('libbox.aar' if android else 'Libbox.xcframework')
    dest.mkdir(parents=True, exist_ok=True)
    if target.exists() and fingerprint(target) == INSTALLED[platform]:
        print(f'Verified {target}')
        return
    with tempfile.TemporaryDirectory(dir=dest) as tmp:
        archive = Path(tmp) / asset
        url = f'{BASE}/{asset}'
        command = ['curl', '-fsSL', '--proto', '=https', '--retry', '5', '--retry-delay', '3']
        token = os.environ.get('GH_TOKEN')
        if token:
            command += ['-H', f'Authorization: Bearer {token}']
        command += ['-o', archive, url]
        subprocess.run(command, check=True)
        if digest(archive) != SHA[platform]:
            raise ValueError(f'SHA-256 mismatch for {asset}')
        if not android:
            subprocess.run(['tar', '-xzf', archive, '-C', tmp], check=True)
        staged = Path(tmp) / target.name
        if fingerprint(staged) != INSTALLED[platform]:
            raise ValueError(f'Unexpected contents in {asset}')
        backup = None
        if target.exists() or target.is_symlink():
            backup = Path(tempfile.mkdtemp(prefix='.previous-', dir=dest)) / target.name
            target.rename(backup)
            print(f'Previous dependency retained at {backup}')
        try:
            staged.rename(target)
        except OSError:
            if backup:
                backup.rename(target)
            raise
    print(f'Installed {TAG} at {target}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('platform', choices=SHA)
    parser.add_argument('--dest', type=Path)
    args = parser.parse_args()
    install(args.platform, args.dest or ROOT / 'tools/spikes/nsh-embed/.vendor' / args.platform)
