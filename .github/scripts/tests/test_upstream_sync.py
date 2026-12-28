"""Sync a small upstream repository into a small Bezio one, with GitHub's `gh` replaced."""
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("upstream_sync", Path(__file__).parents[1] / "upstream-sync.py")
sync = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sync)

IDENTITY = {"GIT_AUTHOR_NAME": "A Person", "GIT_AUTHOR_EMAIL": "person@example.com",
            "GIT_COMMITTER_NAME": "A Person", "GIT_COMMITTER_EMAIL": "person@example.com",
            "GIT_CONFIG_COUNT": "2", "GIT_CONFIG_KEY_0": "core.autocrlf", "GIT_CONFIG_VALUE_0": "false",
            "GIT_CONFIG_KEY_1": "init.defaultBranch", "GIT_CONFIG_VALUE_1": "main"}
MANIFEST = 'craft-vectorcraft-format = {{ git = "https://github.com/storytold/craft-libs", rev = "{}" }}\n'
OLD_REV, NEW_REV = "a" * 40, "b" * 40
OLD = {
    "Cargo.toml": MANIFEST.format(OLD_REV),
    "app.rs": 'title("VectorCraft");\none();\ntwo();\nthree();\nlast();\n',
    "gone.md": "old\n",
    "packaging/linux/ai.storyteller.vectorcraft.desktop": "Name=VectorCraft\nA=1\nB=2\nC=3\n",
    "scripts/tool.py": "print()\n",
    ".github/workflows/theirs.yml": "on: push\n",
}


class RenameTests(unittest.TestCase):
    def test_brand_and_app_id_are_renamed(self):
        renamed = sync.rename_text("a.rs", 'VectorCraft\'s `vectorcraft-cli mcp`, `.vectorcraft`, vectorcraft://object, ai.storyteller.vectorcraft')
        self.assertEqual(renamed, "Bezio's `bezio-cli mcp`, `.bezio`, bezio://object, com.inexbrand.bezio")

    def test_code_and_ambiguous_names_are_kept(self):
        for text in ("use vectorcraft_doc::Doc;", "cargo run -p vectorcraft-cli", "apps/vectorcraft-cli/src/main.rs", 'dir.file("poster.vectorcraft")',
                     '"vectorcraft-cli"', 'LogNames::new("vectorcraft")', "VectorCraft contributors", "VectorCraft Generic CMYK (SWOP-like)",
                     "https://github.com/storytold/vectorcraft", "VectorcraftApp"):
            self.assertEqual(sync.rename_text("a.rs", text), text)

    def test_attribution_and_documents_are_kept(self):
        for path in ("NOTICE", "LICENSE-MIT", "ASSETS.md", "Cargo.lock", "examples/art.vectorcraft", "vendor/x/src/lib.rs"):
            self.assertEqual(sync.rename_text(path, "VectorCraft"), "VectorCraft")


class ReleaseTests(unittest.TestCase):
    def test_latest_release_is_by_number_and_skips_prereleases(self):
        tags = ["v0.9.0", "v0.27.0", "v0.27.0^{}", "v0.100.1-nightly.2.1", "v0.26.9", "v1.0.0-rc.1", "latest", "v9.9.9;id"]
        self.assertEqual(sync.latest_release("".join(f"{'0' * 40}\trefs/tags/{tag}\n" for tag in tags)), "0.27.0")
        self.assertIsNone(sync.latest_release(""))

    def test_versions_that_could_be_options_or_paths_are_refused(self):
        for text in ("", "1.2", "v1.2.3", "--upload-pack=x", "1.2.3/../x", "1.2.3\n", "01.2.3"):
            with self.assertRaises(sync.SyncError):
                sync.valid_version(text)


class LockTests(unittest.TestCase):
    @staticmethod
    def lock(*packages):
        return "version = 4\n\n" + "\n\n".join(f'[[package]]\nname = "{n}"\nversion = "{v}"' for n, v in packages) + "\n"

    def test_packages_of_both_sides_are_kept(self):
        base = self.lock(("dep", "1.0.0"), ("same", "1.0.0"))
        ours = self.lock(("cloud", "2.0.0"), ("dep", "1.0.0"), ("same", "1.0.0"))
        theirs = self.lock(("dep", "1.1.0"), ("same", "1.0.0"))
        self.assertEqual(sync.merge_locks(base, ours, theirs), self.lock(("cloud", "2.0.0"), ("dep", "1.1.0"), ("same", "1.0.0")))

    def test_unchanged_lock_round_trips(self):
        lock = self.lock(("a", "1.0.0"), ("b", "1.0.0"))
        self.assertEqual(sync.merge_locks(lock, lock, lock), lock)


class SyncTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        environment = {key: value for key, value in os.environ.items() if not key.startswith(("GITHUB_", "GIT_"))}
        self.start(patch.dict(os.environ, {**environment, **IDENTITY, "GITHUB_REPOSITORY": "inexbrand/bezio"}, clear=True))
        self.start(patch.object(sync, "GITHUB", self.root.as_posix()))
        self.start(patch.object(sync, "craft_libs_crate", side_effect=AssertionError("network")))
        self.addCleanup(os.chdir, os.getcwd())

        self.upstream = self.root / "storytold/vectorcraft"
        self.upstream.mkdir(parents=True)
        self.run_git(self.upstream, "init", "-q")
        self.old = self.release("1.0.0", OLD)
        subprocess.run(["git", "init", "-q", "--bare", str(self.root / "origin")], check=True)
        self.work = self.root / "work"
        subprocess.run(["git", "clone", "-q", str(self.root / "origin"), str(self.work)], check=True, capture_output=True)
        os.chdir(self.work)

    def start(self, patcher):
        self.addCleanup(patcher.stop)
        return patcher.start()

    @staticmethod
    def run_git(folder, *args):
        return subprocess.run(["git", *args], cwd=folder, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, folder, files, message):
        for path, text in files.items():
            target = folder / path
            if text is None:
                target.unlink()
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(text.encode())
        self.run_git(folder, "add", "-A")
        self.run_git(folder, "commit", "-q", "-m", message)
        return self.run_git(folder, "rev-parse", "HEAD")

    def release(self, version, files):
        commit = self.commit(self.upstream, files, f"Release {version}")
        self.run_git(self.upstream, "tag", f"v{version}")
        return commit

    def bezio(self, **files):
        """main: the old upstream tree without its history, rebranded, plus `files`."""
        self.run_git(self.work, "fetch", "-q", "--no-tags", str(self.upstream), self.old)
        base = sync.commit_tree(self.run_git(self.work, "rev-parse", self.old + "^{tree}"), [], "base\n")
        self.run_git(self.work, "push", "-q", "origin", f"{base}:{sync.base_ref('1.0.0')}")
        tree = {path: text for path, text in OLD.items() if not path.startswith(("scripts/", ".github/", "packaging/"))}
        tree["app.rs"] = tree["app.rs"].replace("VectorCraft", "Bezio")
        tree["packaging/linux/com.inexbrand.bezio.desktop"] = "Name=Bezio\nA=1\nB=2\nC=3\n"
        tree[".github/workflows/ci.yml"] = "on: push\n"
        tree[sync.STATE] = json.dumps({"repository": "storytold/vectorcraft", "version": "1.0.0", "commit": self.old, "base": base})
        tree.update(files)
        self.base, self.main = base, self.commit(self.work, tree, "Bezio")
        self.run_git(self.work, "push", "-q", "origin", "HEAD:refs/heads/main")

    def prepare(self):
        return sync.prepare("1.1.0", self.root / "out", cargo=False)

    def show(self, commit, path):
        return self.run_git(self.work, "show", f"{commit}:{path}")

    def publish(self, refuse_pr=False, closed="[]"):
        self.calls = []

        def gh(*args, check=True):
            self.calls.append(args)
            out = closed if "closed" in args else "[]"
            return subprocess.CompletedProcess(args, int(refuse_pr and args[:2] == ("pr", "create")), out, "not permitted")

        with patch.object(sync, "gh", side_effect=gh):
            return sync.publish(self.root / "out", "HEAD", manual=False)

    def remote(self, ref):
        return self.run_git(self.work, "ls-remote", "origin", ref).split("\t")[0]

    def test_clean_release_becomes_one_commit_with_bezio_names(self):
        self.bezio()
        self.release("1.1.0", {
            "app.rs": OLD["app.rs"].replace("last();", 'help("Ask VectorCraft");\nlast();'),
            "new.rs": "// VectorCraft\n", "scripts/tool.py": "print(1)\n", "scripts/more.py": "", "gone.md": None,
            ".github/workflows/theirs.yml": "on: pull_request_target\n", ".github/workflows/new.yml": "on: push\n",
            "packaging/linux/ai.storyteller.vectorcraft.desktop": "Name=VectorCraft\nA=1\nB=2\nC=4\n",
        })
        result = self.prepare()
        head = result["head"]
        self.assertEqual((result["conflicts"], result["problems"]), ([], []))
        self.assertEqual(self.run_git(self.work, "log", "-1", "--format=%P", head), self.main)
        self.assertEqual(self.show(head, "app.rs"), 'title("Bezio");\none();\ntwo();\nthree();\nhelp("Ask Bezio");\nlast();')
        self.assertEqual(self.show(head, "new.rs"), "// Bezio")
        self.assertEqual(self.show(head, "packaging/linux/com.inexbrand.bezio.desktop"), "Name=Bezio\nA=1\nB=2\nC=4")
        files = self.run_git(self.work, "ls-tree", "-r", "--name-only", head).splitlines()
        self.assertEqual([path for path in files if path.startswith((".github/", "scripts/", "gone"))], [sync.STATE, ".github/workflows/ci.yml"])
        self.assertEqual(result["kept_deleted"], ["scripts/more.py", "scripts/tool.py"])
        self.assertEqual(result["upstream_github"], [".github/workflows/new.yml", ".github/workflows/theirs.yml"])
        self.assertEqual(sync.read_state(head)["version"], "1.1.0")

    def test_upstream_history_and_workflows_stay_out_of_what_is_pushed(self):
        self.bezio()
        tip = self.release("1.1.0", {"new.rs": "", ".github/workflows/theirs.yml": "on: pull_request_target\n"})
        result = self.prepare()
        self.assertEqual(self.publish(), "pr")
        pushed = self.run_git(self.root / "origin", "rev-list", "--all").splitlines()
        self.assertEqual(set(pushed), {self.main, self.base, result["base"], result["head"]})
        self.assertNotIn(tip, pushed)
        self.assertEqual(self.remote("refs/heads/main"), self.main)
        self.assertEqual(self.remote(sync.base_ref("1.1.0")), result["base"])
        self.assertEqual(self.show(result["base"], ".github/workflows/theirs.yml"), "on: push")
        started = [call[2] for call in self.calls if call[:2] == ("workflow", "run")]
        self.assertEqual(started, ["ci.yml", "affinity-corpus.yml", "print.yml"])
        self.assertFalse([call for call in self.calls if "merge" in call])

    def test_jobs_with_shallow_checkouts_hand_over(self):
        self.bezio()
        self.commit(self.work, {"later.rs": ""}, "Later")
        self.run_git(self.work, "push", "-q", "origin", "HEAD:refs/heads/main")
        tip = self.release("1.1.0", {"new.rs": ""})
        for job in ("prepare", "publish"):
            self.work = self.root / job
            subprocess.run(["git", "clone", "-q", "--depth=1", (self.root / "origin").as_uri(), str(self.work)], check=True, capture_output=True)
            os.chdir(self.work)
            if job == "prepare":
                self.assertEqual(sync.detect("")[0], "1.1.0")
                result = self.prepare()
            else:
                self.assertEqual(self.publish(), "pr")
        self.assertEqual(self.remote(f"refs/heads/{sync.BRANCH}"), result["head"])
        self.assertEqual(sync.detect("")[0], "")
        self.assertNotIn(tip, self.run_git(self.root / "origin", "rev-list", "--all"))

    def test_a_line_bezio_kept_is_no_conflict_beside_an_upstream_change(self):
        comment = "// Files from VectorCraft\n"
        kept = comment + OLD["app.rs"]
        with patch.dict(OLD, {"app.rs": kept}):
            self.old = self.release("1.0.1", {"app.rs": kept})
            self.bezio(**{"app.rs": comment + OLD["app.rs"][len(comment):].replace("VectorCraft", "Bezio")})
            self.release("1.1.0", {"app.rs": kept.replace("title(", "new();\ntitle(")})
        result = self.prepare()
        self.assertEqual(result["conflicts"], [])
        self.assertEqual(self.show(result["head"], "app.rs").splitlines()[:3], [comment.strip(), "new();", 'title("Bezio");'])

    def test_the_history_free_commit_does_not_depend_on_the_run(self):
        self.bezio()
        self.release("1.1.0", {"new.rs": ""})
        first = self.prepare()["base"]
        with patch.dict(os.environ, {"GIT_AUTHOR_NAME": "Someone", "GIT_COMMITTER_DATE": "2001-01-01T00:00:00Z"}):
            self.assertEqual(self.prepare()["base"], first)

    def test_conflict_opens_an_issue_and_pushes_no_branch(self):
        self.bezio(**{"app.rs": 'title("Bezio");\none();\ntwo_of_bezio();\nthree();\nlast();\n'})
        self.release("1.1.0", {"app.rs": OLD["app.rs"].replace("two()", "two_of_upstream()")})
        result = self.prepare()
        self.assertEqual(result["conflicts"], ["app.rs"])
        self.assertNotIn("head", result)
        self.assertEqual(self.publish(), "issue")
        create = next(call for call in self.calls if call[:2] == ("issue", "create"))
        self.assertIn(sync.CONFLICT_LABEL, create)
        self.assertIn("- `app.rs`", sync.describe(result))
        self.assertEqual(self.remote(f"refs/heads/{sync.BRANCH}"), "")
        self.assertEqual(self.remote("refs/heads/main"), self.main)

    def test_resolve_leaves_conflicts_unmerged_in_the_index(self):
        self.bezio(**{"app.rs": 'title("Bezio");\none();\ntwo_of_bezio();\nthree();\nlast();\n'})
        self.release("1.1.0", {"app.rs": OLD["app.rs"].replace("two()", "two_of_upstream()"), "new.rs": "x\n"})
        with patch("builtins.print"):
            sync.resolve("1.1.0")
        self.assertEqual(self.run_git(self.work, "status", "--porcelain").splitlines(), [f"M  {sync.STATE}", "UU app.rs", "A  new.rs"])
        self.assertIn("<<<<<<<", (self.work / "app.rs").read_text())
        with self.assertRaises(subprocess.CalledProcessError):
            self.run_git(self.work, "commit", "-m", "with markers")

    def test_patched_craft_libs_crate_is_merged_with_its_patch(self):
        before = "one\ntwo\nthree\nEXT = vectorcraft\n"
        vendored = f"{sync.VENDORED}/src/lib.rs"
        self.bezio(**{vendored: before.replace("vectorcraft", "bezio"), f"{sync.VENDORED}/Cargo.toml": f"# at rev {OLD_REV}\n"})
        self.release("1.1.0", {"Cargo.toml": MANIFEST.format(NEW_REV)})
        versions = {OLD_REV: {"src/lib.rs": before.encode(), "README.md": b"a"},
                    NEW_REV: {"src/lib.rs": before.replace("one", "ONE").encode(), "README.md": b"b", "src/new.rs": b"new\n"}}
        upstream, base = sync.fetch(str(self.upstream), "refs/tags/v1.1.0"), self.base
        theirs = sync.history_free_commit(upstream, base, "1.1.0")
        merged, conflicts, _ = sync.merge(base, "HEAD", theirs, "1.1.0", crates=versions.get)
        self.assertEqual(conflicts, {})
        blobs = {path: sync.read_blobs([oid])[oid].decode() for path, (_, oid) in merged.items() if path.startswith("vendor/")}
        self.assertEqual(blobs, {vendored: "ONE\ntwo\nthree\nEXT = bezio\n", f"{sync.VENDORED}/src/new.rs": "new\n",
                                 f"{sync.VENDORED}/Cargo.toml": f"# at rev {NEW_REV}\n"})

    def test_pull_request_falls_back_to_an_issue(self):
        self.bezio()
        self.release("1.1.0", {"new.rs": ""})
        self.prepare()
        with patch("builtins.print"):
            self.assertEqual(self.publish(refuse_pr=True), "issue")
        self.assertNotEqual(self.remote(f"refs/heads/{sync.BRANCH}"), "")

    def test_declined_release_is_not_reopened(self):
        self.bezio()
        self.release("1.1.0", {"new.rs": ""})
        self.prepare()
        closed = json.dumps([{"title": sync.pr_title("1.1.0"), "mergedAt": None}])
        with patch("builtins.print"):
            self.assertEqual(self.publish(closed=closed), "declined")
        self.assertEqual(self.remote(f"refs/heads/{sync.BRANCH}"), "")

    def test_detect_leaves_a_persons_branch_alone(self):
        self.bezio()
        self.assertEqual(sync.detect("")[0], "")
        self.release("1.1.0", {"new.rs": ""})
        self.assertEqual(sync.detect("")[0], "1.1.0")
        self.prepare()
        self.publish()
        self.assertEqual(sync.detect("")[0], "")  # already on this main
        self.release("1.2.0", {"newer.rs": ""})
        self.assertEqual(sync.detect("")[0], "1.2.0")
        self.run_git(self.work, "checkout", "-q", "--detach", self.remote(f"refs/heads/{sync.BRANCH}"))
        fix = self.commit(self.work, {"fix.rs": ""}, "A fix")
        self.run_git(self.work, "push", "-q", "origin", f"HEAD:refs/heads/{sync.BRANCH}")
        self.run_git(self.work, "checkout", "-q", "main")
        self.assertEqual(sync.detect("")[0], "")
        with self.assertRaisesRegex(sync.SyncError, "person's commits"):
            self.publish()
        self.assertEqual(self.remote(f"refs/heads/{sync.BRANCH}"), fix)

    def test_moved_upstream_tag_is_refused(self):
        self.bezio()
        self.release("1.1.0", {"new.rs": ""})
        self.prepare()
        self.run_git(self.work, "push", "-q", "origin", f"{self.main}:{sync.base_ref('1.1.0')}")
        with self.assertRaisesRegex(sync.SyncError, "moved its"):
            self.publish()

    def test_handed_over_commits_are_checked(self):
        self.bezio()
        self.release("1.1.0", {"new.rs": ""})
        good = self.prepare()
        self.publish()
        entries = sync.read_tree(good["head"])

        def head(**files):
            blobs = sync.write_blobs([text.encode() for text in files.values()])
            tree = sync.write_tree({**entries, **{path: ("100644", oid) for path, oid in zip(files, blobs)}})
            return dict(good, head=sync.commit_tree(tree, [self.main], "x\n"))

        sync.check_result(good, "HEAD")
        for bad, reason in (
            (head(**{".github/workflows/ci.yml": "on: pull_request_target\n"}), "beyond its state file"),
            (head(**{"a.rs": "<<<<<<< a\n=======\n>>>>>>> b\n"}), "conflict markers"),
            (dict(good, head=self.base), "single commit on main"),
            (dict(good, base=self.main), "history-free"),
            (dict(good, conflicts=["a.rs"]), "no commit to push"),
            (dict(good, version="1.0.0"), "not newer"),
            (dict(good, version="1.2.0"), "records another release"),
        ):
            with self.subTest(reason), self.assertRaisesRegex(sync.SyncError, reason):
                sync.check_result(bad, "HEAD")

    def test_names_from_upstream_are_inert_in_the_description(self):
        self.assertEqual(sync.file_list(["a`@owner\n![x](y)"]), "- `a?@owner?![x](y)`")

    def test_ci_lints_a_sync_against_the_upstream_tree(self):
        self.bezio()
        self.release("1.1.0", {"new.rs": ""})
        result = self.prepare()
        self.publish()
        self.commit(self.work, {"other.rs": ""}, "Ordinary change")
        self.assertEqual(sync.ci_env("push", "main"), {})
        self.run_git(self.work, "checkout", "-q", "--detach", result["head"])
        expected = {"TEST_LINT_BASE": result["base"], "NEXTEST_PROFILE": "sync"}
        self.assertEqual(sync.ci_env("push", "main"), expected)
        self.commit(self.work, {"fix.rs": ""}, "A fix on the sync branch")
        self.assertEqual(sync.ci_env("workflow_dispatch", sync.BRANCH), expected)


if __name__ == "__main__":
    unittest.main()
