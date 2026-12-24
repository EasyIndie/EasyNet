"""Install pinned libbox binaries. Run from any directory with Python 3.9+."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TAG = 'libbox-v1.14.2-r1'
BASE = f'https://github.com/EasyIndie/EasyNet/releases/download/{TAG}'
SHA = {
    'android': 'c3cb4dcf326c86037dba03a53d8e421f2fc1de194d8a1fe861af581176cf341f',
    'ios': 'e08d3f7657673e067368bbc025057d96fbfd0d639fe03000a0b18d77e4a6a0a5',
    'macos': '68abf1b889522a2abf6a159c6ca0f8810dbbf83090152ff41f2421c8e3ae905e',
}
INSTALLED = {
    'android': SHA['android'],
    'ios': '90db9aaf6f8389145f0c46e324157e31955a7085d8f921753f25a6ef53bfdd22',
    'macos': '839e1a332d7f6b8478f811523a8c92b5a85e7f85f46108edf84c2a626b5141c9',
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
