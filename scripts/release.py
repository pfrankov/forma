"""Check the public root commit or publish the explicitly staged release."""
import argparse
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BRANCH = "refs/heads/main"
TITLE = "Initial commit"


def git(*args, capture=True):
    result = subprocess.run(["git", "--no-replace-objects", *args], cwd=ROOT, text=True,
                            stdout=subprocess.PIPE if capture else None, check=True)
    return result.stdout


def identity(line):
    # Drop Git's timestamp and timezone, not the human author's name or email.
    name = line.rsplit(" ", 2)[0]
    if not re.fullmatch(r".+ <[^<>]+>", name) or re.search(
        r"(?i)\[bot\]|\b(?:bot|codex|copilot|openai|claude|chatgpt|anthropic|cursor|gemini)\b", name
    ):
        raise ValueError("Expected the original human author and committer")
    return name


def check_root(ref):
    # Checking the raw object also catches parents in a shallow CI checkout.
    headers, message = git("cat-file", "commit", ref).split("\n\n", 1)
    if message != TITLE + "\n" or re.search(r"^parent ", headers, re.M):
        raise ValueError("Expected exactly one root commit named Initial commit")
    author, = re.findall(r"^author (.+)$", headers, re.M)
    committer, = re.findall(r"^committer (.+)$", headers, re.M)
    if identity(author) != identity(committer):
        raise ValueError("Author and committer differ. Check attribution before publishing")
    return identity(author)


def check_index():
    hidden = git("ls-files", "--cached", "--ignored", "--exclude-standard")
    if hidden:
        raise ValueError("Ignored files in the public index:\n" + hidden)
    git("diff", "--cached", "--check", capture=False)


def same_remote(revision):
    refs = git("ls-remote", "--refs", "origin", "refs/heads/*", "refs/tags/*")
    if refs != f"{revision}\t{BRANCH}\n":
        raise ValueError("Unexpected remote revision or extra branches/tags. Inspect origin first")


def publish():
    if git("symbolic-ref", "HEAD").strip() != BRANCH:
        raise ValueError("Publish from main only")
    before = git("rev-parse", "HEAD").strip()
    author = check_root(before)
    check_index()
    if identity(git("var", "GIT_COMMITTER_IDENT").strip()) != author:
        raise ValueError("Local committer does not match the original author")
    tree = git("write-tree").strip()
    if tree == git("rev-parse", "HEAD^{tree}").strip():
        raise ValueError("Stage the files for this release first")
    if git("remote", "get-url", "--push", "--all", "origin") != git("remote", "get-url", "origin"):
        raise ValueError("Expected the same origin for fetch and push")
    same_remote(before)
    # Keep the author's identity, run the normal hooks and never create a child.
    git("commit", "--amend", "-m", TITLE, capture=False)
    after = git("rev-parse", "HEAD").strip()
    if check_root(after) != author or git("rev-parse", after + "^{tree}").strip() != tree:
        raise ValueError("Amended snapshot differs from the reviewed index")
    git("push", "--no-follow-tags", f"--force-with-lease={BRANCH}:{before}",
        "origin", f"{after}:{BRANCH}", capture=False)
    same_remote(after)
    print(f"Published {after} to main. Check the Pages workflow for deployment.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["check", "publish"])
    try:
        if parser.parse_args().action == "publish":
            publish()
        else:
            check_root("HEAD")
            check_index()
    except (ValueError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from error
