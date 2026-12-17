"""Exercise real commits and leases against a disposable local bare repository."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from release import identity


class Release(unittest.TestCase):
    def git(self, *args):
        return subprocess.run(["git", *args], cwd=self.repo, capture_output=True,
                              text=True, check=True).stdout.strip()

    def release(self, action="publish", *, reject=False):
        response = subprocess.run([sys.executable, "scripts/release.py", action],
                                  cwd=self.repo, text=True, capture_output=True, timeout=20)
        self.assertEqual(response.returncode == 0, not reject, response.stdout + response.stderr)
        return response.stderr

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.repo = Path(folder.name) / "source"
        (self.repo / "scripts").mkdir(parents=True)
        shutil.copyfile(Path(__file__).with_name("release.py"), self.repo / "scripts/release.py")
        self.git("init", "-b", "main")
        self.git("config", "user.name", "Maintainer")
        self.git("config", "user.email", "maintainer@example.invalid")
        (self.repo / ".gitignore").write_text("*.local.md\n")
        self.git("add", ".")
        self.git("commit", "-m", "Initial commit")
        self.before = self.git("rev-parse", "HEAD")
        self.git("init", "--bare", "-b", "main", "../remote.git")
        self.git("remote", "add", "origin", "../remote.git")
        self.git("push", "-u", "origin", "main")

    def stage(self, contents):
        (self.repo / "player").write_text(contents)
        self.git("add", "player")

    def test_two_releases_keep_a_single_human_root(self):
        original = self.git("log", "-1", "--format=%an <%ae> %at")
        for contents in ("one", "two"):
            self.stage(contents)
            self.release()
            self.release("check")
            head = self.git("rev-parse", "HEAD")
            self.assertEqual(self.git("ls-remote", "--refs", "origin"), head + "\trefs/heads/main")
            self.assertEqual(self.git("rev-list", "--count", "HEAD"), "1")
            self.assertEqual(self.git("log", "-1", "--format=%an <%ae> %at"), original)
            self.assertEqual(self.git("show", "HEAD:player"), contents)
        self.release(reject=True)

    def test_changed_remote_does_not_lose_work(self):
        self.stage("someone else's edit")
        self.git("commit", "--amend", "-m", "Initial commit")
        other = self.git("rev-parse", "HEAD")
        self.git("push", "--force-with-lease=refs/heads/main:" + self.before, "origin", "main")
        self.git("reset", "--soft", self.before)
        self.stage("my edit")
        self.assertIn("Unexpected remote", self.release(reject=True))
        self.assertEqual(self.git("rev-parse", "HEAD"), self.before)
        self.assertEqual(self.git("show", ":player"), "my edit")
        self.assertEqual(self.git("ls-remote", "--refs", "origin"), other + "\trefs/heads/main")

    def test_reject_hidden_files_and_extra_commits(self):
        (self.repo / "review.local.md").write_text("local notes")
        self.git("add", "-f", "review.local.md")
        self.assertIn("Ignored files", self.release(reject=True))
        self.git("rm", "--cached", "review.local.md")
        self.stage("child")
        self.git("commit", "-m", "Initial commit")
        self.release("check", reject=True)
        self.assertEqual(self.git("ls-remote", "--refs", "origin"), self.before + "\trefs/heads/main")

    def test_reject_changed_attribution_and_extra_message_lines(self):
        self.stage("new")
        self.git("config", "user.name", "Another Maintainer")
        self.assertIn("committer", self.release(reject=True))
        self.git("config", "user.name", "Maintainer")
        self.git("commit", "--amend", "-m", "Initial commit", "-m", "Extra line")
        self.release("check", reject=True)
        with self.assertRaises(ValueError):
            identity("Example[bot] <robot@example.invalid> 123456 +0000")
