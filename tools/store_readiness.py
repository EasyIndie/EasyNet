"""Offline Play metadata export and read-only store checks. No release operations."""
import argparse
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def play_files(root):
    assets = root / 'docs/assets/store/android'
    text = (root / 'docs/play-store-listing.md').read_text(encoding='utf8')
    copy = text.split('## 商店文案')[1].split('## 商店素材')[0]
    descriptions = re.findall(r'```text\n(.*?)\n```', copy, re.S)
    if len(descriptions) != 2:
        raise ValueError('Expected two full descriptions')
    files = {}
    for i, lang in enumerate(('en-US', 'zh-CN')):
        labels = [('App name', 'Short description'), ('应用名称', '简短说明')][i]
        title, short = [copy.split(label, 1)[1].split('`')[1] for label in labels]
        for key, value, limit in [('title', title, 30), ('short_description', short, 80),
                                  ('full_description', descriptions[i], 4000)]:
            if not 0 < len(value.strip()) <= limit:
                raise ValueError(f'{lang} invalid {key}')
            files[f'{lang}/{key}.txt'] = value.strip().encode()
        shots = assets / 'screenshots' / (lang if i else '')
        images = [('icon.png', assets / 'icon-512.png', (512, 512)),
                  ('featureGraphic.png', assets / 'feature-graphic-1024x500.png', (1024, 500))]
        screenshots = sorted(shots.glob('*.png'))
        if not 4 <= len(screenshots) <= 8:
            raise ValueError(f'{lang} expected 4–8 phone screenshots')
        images.extend(('phoneScreenshots/' + p.name, p, (1080, 2400)) for p in screenshots)
        for name, path, size in images:
            data = path.read_bytes()
            if (not data.startswith(b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR')
                    or data[16:24] != struct.pack('>II', *size)
                    or len(data) > {'icon.png': 1, 'featureGraphic.png': 15}.get(name, 8)*1024**2):
                raise ValueError(f'Invalid PNG dimensions or size: {path.name}')
            files[f'{lang}/images/{name}'] = data
    return files


def apple(client, app):
    rows = []
    versions = client.get_all(f'/apps/{app}/appStoreVersions', {'limit': 50})
    for v in versions:
        a = v['attributes']
        if a['platform'] not in ('IOS', 'MAC_OS') or a['appStoreState'] != 'PREPARE_FOR_SUBMISSION':
            continue
        # Include relationships so an absent review record is not an HTTP error.
        detail = client.request('GET', f"/appStoreVersions/{v['id']}",
                                {'include': 'appStoreReviewDetail,build,appStoreVersionLocalizations'})
        included = detail.get('included', [])
        review = next((x['attributes'] for x in included if x['type'] == 'appStoreReviewDetails'), {})
        missing = [k for k in ('contactEmail', 'contactPhone', 'contactFirstName', 'contactLastName')
                   if not review.get(k)]
        if not any(x['type'] == 'builds' for x in included):
            missing.append('build')
        locales = [x['attributes'] for x in included if x['type'] == 'appStoreVersionLocalizations']
        if not locales:
            missing.append('localizations')
        for loc in locales:
            missing.extend(loc['locale'] + '.' + k for k in ('description', 'supportUrl')
                           if not loc.get(k))
        rows.append(dict(platform=a['platform'], version=a['versionString'], missing=missing))
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--export', type=Path, help='New fastlane metadata directory')
    p.add_argument('--apple', action='store_true')
    p.add_argument('--play', action='store_true')
    args = p.parse_args()
    files = play_files(ROOT)
    if args.export:
        args.export.mkdir(parents=True, exist_ok=False)
        for name, data in files.items():
            path = args.export / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    print(json.dumps({'local_play_files': len(files)}), flush=True)
    ok = True
    if args.play:
        major, minor, patch = map(int, (ROOT / 'VERSION').read_text().strip().split('.'))
        code = major*10000 + minor*100 + patch
        r = subprocess.run(['ruby', str(ROOT/'tools/play_version_exists.rb'), 'com.easynet.app',
                            str(code), os.environ['PLAY_JSON']], capture_output=True, timeout=90)
        if r.returncode or r.stdout.strip() not in (b'exists=true', b'exists=false'):
            raise RuntimeError('Play lookup failed')
        exists = r.stdout.strip() == b'exists=true'
        print(json.dumps({'versionCode': code, 'generatedApksFound': exists}))
        ok = exists
    if args.apple:
        from apple_store_metadata import app_for_bundle, get_client
        if not os.environ.get('ASC_KEY_PATH'):
            raise ValueError('ASC_KEY_PATH required')
        client = get_client()
        rows = apple(client, app_for_bundle(client)['id'])
        print(json.dumps({'apple_drafts': rows}))
        ok = ok and {r['platform'] for r in rows} == {'IOS', 'MAC_OS'} and not any(r['missing'] for r in rows)
    return 0 if ok else 1


if __name__ == '__main__':
    try:
        result = main()
    except (Exception, SystemExit) as e:
        if isinstance(e, SystemExit) and isinstance(e.code, int):
            raise
        print('Check failed:', type(e).__name__, file=sys.stderr)
        result = 2
    sys.exit(result)
