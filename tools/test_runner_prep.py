import json
import os
from pathlib import Path
import subprocess
import tempfile
import textwrap
import unittest

ROOT = Path(__file__).resolve().parents[1]


class RunnerTests(unittest.TestCase):
    def test_retry_guard(self):
        workflow = (ROOT / '.github/workflows/retry-apple.yml').read_text()
        script = textwrap.dedent(workflow.split('run: |\n', 1)[1])
        self.assertIn('workflow_run.run_attempt == 1', workflow)
        self.assertNotIn('actions/checkout', workflow)
        mock = """
        gh() {
          case "$*" in
            *attempts/1/jobs*) echo "$JOBS" ;;
            *annotations*) echo "$ANNOTATIONS" ;;
            *run_attempt*) echo "$ATTEMPT" ;;
            *rerun-failed-jobs*) echo RETRY ;;
            *) return 1 ;;
          esac
        }
        """
        job = dict(id=12, conclusion='cancelled', labels=['xcode-27'], runner_id=0, steps=[])
        def retry(jobs, message='The job was not acquired by Runner of type hosted', attempt='1'):
            env = dict(os.environ, GITHUB_REPOSITORY='test/test', RUN_ID='42', JOBS=json.dumps(jobs),
                       ANNOTATIONS=json.dumps([dict(message=message)]), ATTEMPT=attempt)
            return subprocess.check_output(['bash', '-c', mock + script], env=env, text=True).strip()

        self.assertEqual(retry([job]), 'RETRY')
        for label in ('macos-26', 'macos-26-intel'):
            self.assertEqual(retry([dict(job, labels=[label])]), 'RETRY', label)
        self.assertFalse(retry([job], message='cancelled by user'))
        self.assertFalse(retry([job], attempt='2'))
        for change in [dict(steps=[{}]), dict(runner_id=3), dict(conclusion='failure'),
                       dict(labels=['ubuntu-24.04'])]:
            self.assertFalse(retry([job, dict(job, **change)]))

    def test_sdk_selection(self):
        script = (ROOT / 'tools/prepare_android_ci.sh').read_text().split('\nensure_packages\n')[0]
        with tempfile.TemporaryDirectory() as tmp:
            sdk = Path(tmp)
            env = dict(os.environ, ANDROID_HOME=tmp, RUNNER_TEMP=tmp)
            env.pop('ANDROID_NDK_HOME', None)
            def check():
                return subprocess.check_output(['bash', '-c', script + """
sdkmanager() {
  printf '%s\\n' "$@"
  if [[ " $* " == *" ndk;28.1.13356709 "* ]]; then
    bin="$ANDROID_HOME/ndk/28.1.13356709/toolchains/llvm/prebuilt/linux-x86_64/bin"
    mkdir -p "$bin"
    touch "$bin/aarch64-linux-android24-clang"
    chmod +x "$bin/aarch64-linux-android24-clang"
  fi
}
ensure_sdk
printf 'NDK=%s\\n' "$NDK_HOME"
"""], env=env, text=True)
            jar = sdk / 'platforms/android-36/android.jar'
            jar.parent.mkdir(parents=True)
            jar.write_bytes(b'jar')
            tools = sdk / 'build-tools/36.0.0'
            tools.mkdir(parents=True)
            for binary in ['aapt2', 'd8', 'zipalign', 'apksigner']:
                (tools / binary).touch(mode=0o755)
            pinned = sdk / 'ndk/28.1.13356709'
            legacy = sdk / 'ndk/27.3.13750724'
            self.assertEqual(check().splitlines(), [
                'Installing ndk;28.1.13356709', '--install', 'ndk;28.1.13356709', f'NDK={pinned}'])
            legacy_clang = legacy / 'toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang'
            legacy_clang.parent.mkdir(parents=True)
            legacy_clang.touch(mode=0o755)
            self.assertEqual(check(), f'NDK={pinned}\n')
            (pinned / 'toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang').unlink()
            self.assertEqual(check(), f'NDK={legacy}\n')
