"""clean-merged-worktrees.sh against real git worktrees in a temporary repository.

The script finds lib.sh relative to its own location, so the test copies both
into the temporary repository. Nothing touches the checkout this test lives in.
"""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest

REPO = Path(__file__).resolve().parents[3]


def write_crate(folder: Path) -> None:
    (folder / 'src').mkdir(parents=True, exist_ok=True)
    (folder / 'Cargo.toml').write_text(
        '[package]\nname = "fixture"\nversion = "0.1.0"\nedition = "2021"\n', encoding='utf-8'
    )
    (folder / 'src' / 'lib.rs').write_text('pub fn value() -> u8 { 1 }\n', encoding='utf-8')


class CleanMergedWorktreesTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.root = self.base / 'repo'
        self.root.mkdir()
        self.git('init', '-b', 'main')
        self.git('config', 'user.email', 'fixture@example.invalid')
        self.git('config', 'user.name', 'Fixture')
        write_crate(self.root)
        (self.root / 'scripts' / 'unix').mkdir(parents=True)
        for name in ('lib.sh', 'clean-merged-worktrees.sh'):
            shutil.copy(REPO / 'scripts' / 'unix' / name, self.root / 'scripts' / 'unix' / name)
        self.git('add', '-A')
        self.git('commit', '-m', 'initial')

        self.merged = self.worktree('merged-branch')
        self.unmerged = self.worktree('unmerged-branch')
        self.detached = self.base / 'detached'
        self.git('worktree', 'add', '--detach', str(self.detached))
        # Merge merged-branch into main, so its tip is an ancestor of main;
        # unmerged-branch keeps its own commit outside main.
        self.git('merge', '--no-ff', '-m', 'merge merged-branch', 'merged-branch')
        self.git('update-ref', 'refs/remotes/origin/main', 'HEAD')
        for folder in (self.merged, self.unmerged, self.detached, self.root):
            self.make_target(folder)

    def git(self, *args, cwd=None):
        return subprocess.check_output(['git', *args], cwd=cwd or self.root, text=True, stderr=subprocess.DEVNULL).strip()

    def worktree(self, branch: str) -> Path:
        path = self.base / branch
        self.git('worktree', 'add', '-b', branch, str(path))
        write_crate(path)
        self.commit_in(path, f'{branch} work\n')
        return path

    def commit_in(self, folder: Path, text: str) -> None:
        (folder / 'NOTES.txt').write_text(text, encoding='utf-8')
        self.git('add', '-A', cwd=folder)
        self.git('commit', '-m', text.strip(), cwd=folder)

    def make_target(self, folder: Path) -> None:
        target = folder / 'target' / 'debug'
        target.mkdir(parents=True)
        (target / 'artifact.bin').write_bytes(b'x' * 4096)

    def run_script(self, *args, env=None):
        clean_env = {k: v for k, v in os.environ.items() if k != 'CARGO_TARGET_DIR'}
        clean_env.update(env or {})
        return subprocess.run(
            ['bash', 'scripts/unix/clean-merged-worktrees.sh', *args],
            cwd=self.root,
            env=clean_env,
            text=True,
            capture_output=True,
        )

    def test_cleans_only_merged_idle_worktrees(self):
        result = self.run_script()

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertFalse((self.merged / 'target').exists())
        self.assertTrue((self.unmerged / 'target').exists())
        self.assertIn('not merged into origin/main', result.stdout)
        self.assertIn('detached HEAD', result.stdout)
        self.assertTrue((self.root / 'target').exists(), 'the primary checkout is never cleaned')
        self.assertTrue((self.merged / 'Cargo.toml').exists(), 'sources are kept')

    def test_dry_run_changes_nothing(self):
        result = self.run_script('--dry-run')

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn('would clean', result.stdout)
        self.assertIn('dry run: nothing was cleaned', result.stdout)
        self.assertTrue((self.merged / 'target').exists())

    def test_a_running_process_in_the_worktree_skips_it(self):
        sleeper = subprocess.Popen(['sleep', '30'], cwd=self.merged)
        self.addCleanup(sleeper.wait)
        self.addCleanup(sleeper.kill)
        time.sleep(0.2)

        result = self.run_script()

        self.assertIn('a process is running in it', result.stdout)
        self.assertTrue((self.merged / 'target').exists())

    def test_a_shared_cargo_target_dir_is_refused(self):
        result = self.run_script(env={'CARGO_TARGET_DIR': str(self.base / 'shared')})

        self.assertNotEqual(result.returncode, 0)
        self.assertIn('CARGO_TARGET_DIR is set', result.stderr)
        self.assertTrue((self.merged / 'target').exists())


if __name__ == '__main__':
    unittest.main()
