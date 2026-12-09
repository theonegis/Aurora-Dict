"""Execute the recovery workflow guards in disposable Git repositories."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import textwrap
import unittest

WORKFLOW = Path(__file__).resolve().parents[1] / '.github/workflows/recover-macos-release.yml'


def step_script(name):
    block = WORKFLOW.read_text().split('      - name: ' + name + '\n', 1)[1]
    block = block.split('\n      - ', 1)[0]
    return textwrap.dedent(block.split('        run: |\n', 1)[1])


class RecoveryGuards(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        (self.root / 'empty-hooks').mkdir()
        self.git('init', '-q')
        tools = self.root / 'tools'
        tools.mkdir()
        gh = tools / 'gh'
        gh.write_text('#!/usr/bin/env bash\nprintf "%s\\n" "$*" >> gh-calls.log\n'
                      'if [[ "$1 $2" == "release view" ]]; then printf "%s\\n" "$DRAFT_STATUS"; fi\n', encoding='utf-8', newline='\n')
        gh.chmod(0o755)
        self.environment = dict(os.environ, PATH=str(tools) + os.pathsep + os.environ['PATH'],
                                RELEASE_TAG='v3.0.1', GITHUB_OUTPUT='output.txt',
                                DRAFT_STATUS='true', RUNNER_TEMP='tmp')
        self.environment.pop('BASH_ENV', None)
        self.bash = shutil.which('bash')
        if os.name == 'nt':
            git = Path(shutil.which('git'))
            candidate = git.parent.parent / 'bin/bash.exe'
            if candidate.exists():
                self.bash = str(candidate)
        if not self.bash:
            self.skipTest('The build workflow requires Bash')

    def git(self, *args):
        return subprocess.run(['git', '-c', 'user.name=QA', '-c', 'user.email=qa@example.test',
                               '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=' + str(self.root / 'empty-hooks'),
                               *args], cwd=self.root, capture_output=True, text=True, check=True)

    def source(self, native=True):
        if native:
            path = self.root / 'crates/aurora-gpui/Cargo.toml'
            text = '[package]\nname = "aurora-gpui"\nversion = "3.0.1"\n'
        else:
            path = self.root / 'src-tauri/tauri.conf.json'
            text = '{"version":"3.0.1"}'
        path.parent.mkdir(parents=True)
        path.write_text(text)
        self.git('add', '.')
        self.git('commit', '-qm', 'fixture')
        self.git('tag', 'v3.0.1')

    def run_step(self, name):
        return subprocess.run([self.bash, '--noprofile', '--norc', '-c', step_script(name)], cwd=self.root,
                              env=self.environment, capture_output=True, text=True)

    def test_matching_native_tag_and_draft_is_accepted(self):
        self.source()
        result = self.run_step('Validate immutable source and draft release')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / 'output.txt').read_text().strip(), 'version=3.0.1')

    def test_legacy_tauri_tag_is_rejected_before_any_release_request(self):
        self.source(native=False)
        result = self.run_step('Validate immutable source and draft release')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('GPUI', result.stderr)
        self.assertFalse((self.root / 'gh-calls.log').exists())

    def test_version_mismatch_is_rejected(self):
        self.source()
        self.environment['RELEASE_TAG'] = 'v9.9.9'
        result = self.run_step('Validate immutable source and draft release')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.root / 'gh-calls.log').exists())

    def test_head_different_from_tag_is_rejected(self):
        self.source()
        (self.root / 'change.txt').write_text('new commit')
        self.git('add', 'change.txt')
        self.git('commit', '-qm', 'different source')
        result = self.run_step('Validate immutable source and draft release')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.root / 'gh-calls.log').exists())

    def test_published_release_is_rejected_during_validation(self):
        self.source()
        self.environment['DRAFT_STATUS'] = 'false'
        result = self.run_step('Validate immutable source and draft release')
        self.assertEqual(result.returncode, 2)
        self.assertIn('draft', result.stderr)

    def test_release_published_during_build_prevents_upload(self):
        self.environment['DRAFT_STATUS'] = 'false'
        result = self.run_step('Upload the verified installer while the release is still a draft')
        self.assertEqual(result.returncode, 2)
        calls = (self.root / 'gh-calls.log').read_text().splitlines()
        self.assertFalse(any(call.startswith('release upload') for call in calls))
