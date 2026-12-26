"""Bring a new upstream VectorCraft release into Bezio (.github/workflows/upstream-sync.yml).

  detect   which upstream release to sync, if any
  prepare  merge it into the checkout's HEAD; writes result.json and, when clean, sync.bundle
  publish  push the result and open or update the pull request or issue (the only step with a token)
  resolve  for a person: the same merge in a clean working tree, with the conflicts left to resolve
  ci-env   for ci.yml: lint a sync against the upstream tree and run every test

Upstream's history never enters this repository. Each release's tree becomes one commit whose parent
is the previous release's such commit (refs/sync-base/<version>), and the merge is a three-way merge
of trees with that parent as the base, committed on main as an ordinary commit.
.github/upstream-sync.json records the release main contains, so it moves when a sync is merged.

Upstream content is untrusted. `prepare` reads it without credentials. `publish` never fetches or
runs it, and checks what `prepare` hands over. `.github` never comes from upstream.
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

GITHUB = "https://github.com"
STATE = ".github/upstream-sync.json"
BRANCH = "sync/upstream"
LABEL = "upstream-sync"
CONFLICT_LABEL = "upstream-sync-conflict"
BOT_NAME = "github-actions[bot]"
BOT_EMAIL = "41898282+github-actions[bot]@users.noreply.github.com"
VERSION = re.compile(r"(0|[1-9]\d{0,5})\.(0|[1-9]\d{0,5})\.(0|[1-9]\d{0,5})")
SHA = re.compile(r"[0-9a-f]{40}")
REPOSITORY = re.compile(r"[A-Za-z0-9_-]+/[A-Za-z0-9_-]+")

CRAFT_LIBS = "https://github.com/storytold/craft-libs"
VENDORED = "vendor/craft-vectorcraft-format"
VENDORED_SOURCE = "crates/vectorcraft-format"

# The renames that are right wherever upstream writes them. They apply to the old and the new
# upstream tree alike, and not to lines Bezio kept as they were, so text upstream did not change is
# never touched, whatever Bezio made of it.
# Ambiguous spellings are left for the reviewer: `"vectorcraft"` is a format, a crate and a log
# target; `poster.vectorcraft` still opens; `-p vectorcraft-cli` is a crate.
RENAMES = [
    (re.compile(r"ai\.storyteller\.vectorcraft"), "com.inexbrand.bezio"),
    (re.compile(r"VectorCraft(?! contributors| Generic CMYK|Test)"), "Bezio"),
    (re.compile(r"\bvectorcraft://"), "bezio://"),
    (re.compile(r"\bvectorcraft\.exe\b"), "bezio.exe"),
    (re.compile(r"(?<=`)\.vectorcraft(?=`)"), ".bezio"),
    (re.compile(r"(?<![\w/\"'.-])(?<!-p )vectorcraft-cli(?![\w/\"'.-])"), "bezio-cli"),
]
PATH_RENAMES = [
    (re.compile(r"ai\.storyteller\.vectorcraft"), "com.inexbrand.bezio"),
    (re.compile(r"^packaging/windows/vectorcraft\."), "packaging/windows/bezio."),
]
# Attribution, legal text, lock files and sample documents keep upstream's words.
NOT_RENAMED = re.compile(
    r"(^|/)(LICENSE[^/]*|NOTICE|ASSETS\.md|ATTRIBUTION\.md|Cargo\.lock)$|^(contributors|licenses|vendor|\.github)/|\.vectorcraft$"
)
LEFTOVER = re.compile(r"VectorCraft|\.vectorcraft\b|\"vectorcraft\"|storytold/vectorcraft|storyteller|[Dd]iscord")
MARKER = re.compile(rb"^(<{7}|>{7}|\|{7})( |$)", re.M)


class SyncError(Exception):
    pass


def git(*args, data=None, env=None, cwd=None, check=True):
    done = subprocess.run(["git", *args], input=data, capture_output=True, cwd=cwd,
                          env=dict(os.environ, **env) if env else None)
    if check and done.returncode:
        raise SyncError(f"git {args[0]} failed: {done.stderr.decode(errors='replace').strip()[-600:]}")
    return done


def git_text(*args, **kwargs):
    return git(*args, **kwargs).stdout.decode().strip()


# ---------------------------------------------------------------- releases and state

def version_key(version):
    return tuple(int(part) for part in version.split("."))


def valid_version(version):
    if not VERSION.fullmatch(version):
        raise SyncError("Not a release version (expected MAJOR.MINOR.PATCH)")
    return version


def latest_release(ls_remote):
    """The highest `vX.Y.Z` tag of `git ls-remote --tags`; nightlies and pre-releases don't count."""
    tags = [line.split("\t")[1] for line in ls_remote.splitlines() if "\t" in line]
    found = [tag[len("refs/tags/v"):] for tag in tags if tag.startswith("refs/tags/v")]
    releases = [version for version in found if VERSION.fullmatch(version)]
    return max(releases, key=version_key) if releases else None


def parse_state(text):
    state = json.loads(text)
    valid_version(state["version"])
    if not (SHA.fullmatch(state["base"]) and SHA.fullmatch(state["commit"]) and REPOSITORY.fullmatch(state["repository"])):
        raise SyncError(f"{STATE} is malformed")
    return state


def read_state(commit):
    done = git("show", f"{commit}:{STATE}", check=False)
    return parse_state(done.stdout) if done.returncode == 0 else None


def required_state(commit):
    state = read_state(commit)
    if state is None:
        raise SyncError(f"{STATE} is missing")
    return state


def base_ref(version):
    return f"refs/sync-base/{version}"


def fetch(remote, *refspecs):
    # Never make a full clone shallow: that would hide history its owner has.
    shallow = git_text("rev-parse", "--is-shallow-repository") == "true"
    git("fetch", "--quiet", "--no-tags", *(["--depth=1"] if shallow else []), remote, *refspecs)
    return git_text("rev-parse", "FETCH_HEAD^{commit}")


def fetch_base(state):
    """The history-free commit of the release main contains, from origin."""
    if git("cat-file", "-e", state["base"] + "^{commit}", check=False).returncode:
        fetch("origin", base_ref(state["version"]))
    if git("cat-file", "-e", state["base"] + "^{commit}", check=False).returncode:
        raise SyncError(f"{base_ref(state['version'])} is not the commit {STATE} records")
    return state["base"]


# ---------------------------------------------------------------- trees

def read_tree(treeish):
    entries = {}
    for line in git("ls-tree", "-r", "-z", treeish).stdout.split(b"\0"):
        if line:
            meta, path = line.split(b"\t", 1)
            mode, _, oid = meta.decode().split()
            entries[path.decode("utf-8", "surrogateescape")] = (mode, oid)
    return entries


def write_tree(entries):
    with tempfile.TemporaryDirectory() as folder:
        env = {"GIT_INDEX_FILE": str(Path(folder) / "index")}
        lines = b"".join(f"{mode} {oid}\t".encode() + path.encode("utf-8", "surrogateescape") + b"\0"
                         for path, (mode, oid) in sorted(entries.items()))
        git("read-tree", "--empty", env=env)
        git("update-index", "-z", "--index-info", data=lines, env=env)
        return git_text("write-tree", env=env)


def read_blobs(oids):
    oids = list(dict.fromkeys(oids))
    out = git("cat-file", "--batch", data="".join(oid + "\n" for oid in oids).encode()).stdout
    blobs, at = {}, 0
    for oid in oids:
        end = out.index(b"\n", at)
        size = int(out[at:end].split()[2])
        blobs[oid] = out[end + 1:end + 1 + size]
        at = end + 2 + size
    return blobs


def write_blobs(contents):
    """The ids of `contents`, in order."""
    if not contents:
        return []
    with tempfile.TemporaryDirectory() as folder:
        paths = []
        for number, content in enumerate(contents):
            path = Path(folder) / str(number)
            path.write_bytes(content)
            paths.append(path.as_posix())
        return git_text("hash-object", "-w", "--no-filters", "--stdin-paths",
                        data="".join(path + "\n" for path in paths).encode()).split()


def commit_tree(tree, parents, message, date="now"):
    env = {f"GIT_{role}_{field}": value for role in ("AUTHOR", "COMMITTER")
           for field, value in (("NAME", BOT_NAME), ("EMAIL", BOT_EMAIL), ("DATE", date))}
    if date == "now":
        env = {key: value for key, value in env.items() if not key.endswith("_DATE")}
    options = [option for parent in parents for option in ("-p", parent)]
    return git_text("commit-tree", tree, *options, data=message.encode(), env=env)


def under(path, folder):
    return path == folder or path.startswith(folder + "/")


def history_free_commit(upstream, previous, version):
    """Upstream's tree as one commit on the previous release's.

    `.github` stays the previous commit's: upstream's workflows never become a push of ours (a
    workflow token may not push them), and a merge sees no upstream change there. The commit is
    the same wherever it is built, because its author and date don't depend on the run."""
    entries = {path: entry for path, entry in read_tree(upstream).items() if not under(path, ".github")}
    entries.update((path, entry) for path, entry in read_tree(previous).items() if under(path, ".github"))
    date = git_text("show", "-s", "--format=%ct", upstream) + " +0000"
    message = f"Upstream VectorCraft {version} tree, without its history.\n"
    return commit_tree(write_tree(entries), [previous], message, date)


# ---------------------------------------------------------------- renames

def rename_text(path, text, kept=frozenset()):
    """`text` with Bezio's names, except in the lines `kept`: those Bezio left as upstream wrote them."""
    if NOT_RENAMED.search(path):
        return text
    lines = text.split("\n")
    for number, line in enumerate(lines):
        if line not in kept:
            for pattern, replacement in RENAMES:
                line = pattern.sub(replacement, line)
            lines[number] = line
    return "\n".join(lines)


def rename_path(path):
    if not under(path, ".github"):
        for pattern, replacement in PATH_RENAMES:
            path = pattern.sub(replacement, path)
    return path


def renamed_entries(treeish, ours):
    entries = read_tree(treeish)
    texts = {path: oid for path, (mode, oid) in entries.items()
             if mode in ("100644", "100755") and not NOT_RENAMED.search(path)}
    kept = {path: ours[rename_path(path)][1] for path in texts if rename_path(path) in ours}
    blobs = read_blobs([*texts.values(), *kept.values()])
    changed, contents = [], []
    for path, oid in texts.items():
        if b"\0" in blobs[oid]:
            continue
        try:
            text = blobs[oid].decode()
        except UnicodeDecodeError:
            continue
        own = blobs[kept[path]].decode(errors="replace") if path in kept else ""
        renamed = rename_text(path, text, frozenset(own.split("\n")))
        if renamed != text:
            changed.append(path)
            contents.append(renamed.encode())
    for path, oid in zip(changed, write_blobs(contents)):
        entries[path] = (entries[path][0], oid)
    result = {}
    for path, entry in entries.items():
        if result.setdefault(rename_path(path), entry) != entry:
            raise SyncError("Two upstream files have the same name after the renames")
    return result


# ---------------------------------------------------------------- the vendored craft-libs crate

def craft_libs_rev(cargo_toml):
    found = re.search(r'^craft-vectorcraft-format = \{[^\n]*\bgit = "' + re.escape(CRAFT_LIBS)
                      + r'"[^\n]*\brev = "([0-9a-f]{40})"', cargo_toml, re.M)
    return found and found.group(1)


def craft_libs_crate(rev):
    """The crate's files at `rev`, by their path in the crate."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        git("init", "--quiet", "--bare", folder)
        git("fetch", "--quiet", "--no-tags", "--depth=1", "--filter=blob:none", CRAFT_LIBS, rev, cwd=folder)
        names = git_text("ls-tree", "-r", "--name-only", "FETCH_HEAD", "--", VENDORED_SOURCE + "/", cwd=folder).splitlines()
        return {name[len(VENDORED_SOURCE) + 1:]: git("show", f"FETCH_HEAD:{name}", cwd=folder).stdout for name in names}


def graft_vendored(base, theirs, ours, old_files, new_files):
    """Put the unpatched crate at both revisions into the upstream trees, where the patched copy
    lives, so its patch is merged like every other change. Files Bezio left out stay out."""
    for entries, files, other in ((base, old_files, new_files), (theirs, new_files, old_files)):
        kept = {name: content for name, content in files.items()
                if f"{VENDORED}/{name}" in ours or (name.startswith("src/") and name not in other)}
        for name, oid in zip(kept, write_blobs(list(kept.values()))):
            entries[f"{VENDORED}/{name}"] = ("100644", oid)


# ---------------------------------------------------------------- Cargo.lock

def lock_packages(text):
    head, *blocks = text.replace("\r\n", "\n").split("[[package]]\n")
    packages = {}
    for block in blocks:
        fields = dict(re.findall(r'^(name|version|source) = "([^"]*)"$', block, re.M))
        packages[(fields["name"], fields["version"], fields.get("source", ""))] = block.strip("\n")
    return head, packages


def merge_locks(base, ours, theirs):
    """Merge by package; upstream wins where both changed one. `cargo metadata` completes it."""
    (_, base), (_, ours), (head, theirs) = map(lock_packages, (base, ours, theirs))
    merged = {}
    for key in sorted({*ours, *theirs}):
        block = theirs.get(key) if theirs.get(key) != base.get(key) else ours.get(key)
        if block is not None:
            merged[key] = block
    return head + "\n\n".join("[[package]]\n" + block for block in merged.values()) + "\n"


# ---------------------------------------------------------------- the merge

def parse_merge(output):
    """The tree and the conflicted paths' stages from `git merge-tree -z`."""
    parts = output.split(b"\0")
    conflicts = {}
    for line in parts[1:]:
        if not line:
            break
        meta, path = line.split(b"\t", 1)
        mode, oid, stage = meta.decode().split()
        conflicts.setdefault(path.decode("utf-8", "surrogateescape"), {})[int(stage)] = (mode, oid)
    return parts[0].decode(), conflicts


def dropped_folder(path, base, ours):
    """Whether upstream added `path` under a folder that Bezio removed."""
    if path in base or path in ours:
        return False
    folder = path.rpartition("/")[0]
    return bool(folder) and any(under(p, folder) for p in base) and not any(under(p, folder) for p in ours)


def merge(base_commit, ours_commit, theirs_commit, version, crates=craft_libs_crate):
    """Merge `theirs_commit` into `ours_commit`. Returns the merged entries, the conflicts' stages
    and what to report."""
    ours = read_tree(ours_commit)
    base, theirs = renamed_entries(base_commit, ours), renamed_entries(theirs_commit, ours)
    report = {"kept_deleted": [], "problems": []}

    old_rev, new_rev = (craft_libs_rev(git("show", f"{commit}:Cargo.toml").stdout.decode())
                        for commit in (base_commit, theirs_commit))
    if any(under(path, VENDORED) for path in ours):
        if not (old_rev and new_rev):
            report["problems"].append(f"Cargo.toml no longer pins craft-vectorcraft-format as before; check {VENDORED} and its [patch]")
        elif old_rev != new_rev:
            old_files, new_files = crates(old_rev), crates(new_rev)
            if not new_files:
                report["problems"].append(f"craft-libs no longer has {VENDORED_SOURCE}; check {VENDORED}")
            elif old_files != new_files:
                graft_vendored(base, theirs, ours, old_files, new_files)

    for path in [path for path in theirs if dropped_folder(path, base, ours)]:
        del theirs[path]
        report["kept_deleted"].append(path)

    commits = [commit_tree(write_tree(entries), [], "sync\n") for entries in (base, theirs)]
    done = git("-c", "merge.renameLimit=20000", "merge-tree", "--write-tree", "-z",
               f"--merge-base={commits[0]}", ours_commit, commits[1], check=False)
    if done.returncode not in (0, 1):
        raise SyncError("git merge-tree failed: " + done.stderr.decode(errors="replace")[-600:])
    tree, conflicts = parse_merge(done.stdout)
    merged = read_tree(tree)

    for path in list(conflicts):
        if set(conflicts[path]) == {1, 3}:  # Bezio deleted it, upstream changed it
            merged.pop(path, None)
            report["kept_deleted"].append(path)
            del conflicts[path]
    if "Cargo.lock" in conflicts and set(conflicts["Cargo.lock"]) == {1, 2, 3}:
        stages = conflicts.pop("Cargo.lock")
        texts = read_blobs(oid for _, oid in stages.values())
        lock = merge_locks(*(texts[stages[stage][1]].decode() for stage in (1, 2, 3)))
        merged["Cargo.lock"] = ("100644", write_blobs([lock.encode()])[0])

    manifest = f"{VENDORED}/Cargo.toml"
    if manifest in merged and manifest not in conflicts and old_rev and new_rev:
        text = read_blobs([merged[manifest][1]])[merged[manifest][1]].decode()
        merged[manifest] = ("100644", write_blobs([text.replace(old_rev, new_rev).encode()])[0])

    # A link could point outside the checkout; none is expected, so a person decides.
    for path, (mode, _) in merged.items():
        if mode in ("120000", "160000") and path not in ours:
            report["problems"].append(f"Upstream added a symbolic link or submodule: {path}")

    # `.github` is Bezio's, whatever a detected folder rename suggested.
    merged = {path: entry for path, entry in merged.items() if not under(path, ".github")}
    merged.update((path, entry) for path, entry in ours.items() if under(path, ".github"))
    report["kept_deleted"].sort()
    return merged, conflicts, report


def with_state(entries, state):
    text = json.dumps(state, indent=2) + "\n"
    return dict(entries, **{STATE: ("100644", write_blobs([text.encode()])[0])})


def finish_with_cargo(entries):
    """Complete Cargo.lock and format the code. Returns the entries and the problems found.

    Neither builds or runs a crate, but Cargo reads upstream's configuration: only for a job or a
    person without credentials at stake."""
    problems = []
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        checkout = Path(folder) / "tree"
        checkout.mkdir()
        env = {"GIT_INDEX_FILE": str(Path(folder) / "index")}
        raw = ("-c", "core.autocrlf=false", "-c", "core.longpaths=true")
        git("read-tree", write_tree(entries), env=env)
        git(*raw, "checkout-index", "--all", f"--prefix={checkout.as_posix()}/", env=env)
        for command, failure in (
            (["cargo", "metadata", "--format-version", "1"], "`cargo metadata` could not resolve the merged workspace"),
            (["cargo", "fmt", "--all"], "`cargo fmt` could not format the merged code"),
        ):
            done = subprocess.run(command, cwd=checkout, capture_output=True)
            if done.returncode:
                print(done.stderr.decode(errors="replace")[-3000:], file=sys.stderr)
                problems.append(failure + " (see the prepare job's log)")
        directory = git_text("rev-parse", "--absolute-git-dir")
        git(*raw, f"--git-dir={directory}", f"--work-tree={checkout.as_posix()}", "add", "--update", ".", env=env, cwd=checkout)
        return read_tree(git_text("write-tree", env=env)), problems


def review_notes(entries, ours_commit):
    """Merged text files that gained lines with an upstream name, and new dependency sources."""
    ours = read_tree(ours_commit)
    changed = [path for path, entry in entries.items() if entry != ours.get(path)
               and not under(path, ".github") and path != "Cargo.lock" and not path.endswith(".vectorcraft")]
    blobs = read_blobs([entries[path][1] for path in changed if entries[path][0].startswith("100")]
                       + [ours[path][1] for path in changed if path in ours])
    names = []
    for path in changed:
        text = blobs.get(entries[path][1], b"")
        if b"\0" in text:
            continue
        before = set(blobs[ours[path][1]].splitlines()) if path in ours else set()
        if any(LEFTOVER.search(line.decode(errors="replace")) for line in text.splitlines() if line not in before):
            names.append(path)
    locks = [set(re.findall(r'^source = "([^"?#]*)', read_blobs([tree["Cargo.lock"][1]])[tree["Cargo.lock"][1]].decode(), re.M))
             if "Cargo.lock" in tree else set() for tree in (entries, ours)]
    return sorted(names), sorted(locks[0] - locks[1])


def build(version, ours, cargo):
    """Everything up to publishing, as the objects of this repository and a result to hand over."""
    state = required_state(ours)
    if version_key(version) <= version_key(state["version"]):
        raise SyncError(f"main already contains {state['version']}")
    previous = fetch_base(state)
    remote = f"{GITHUB}/{state['repository']}"
    upstream = fetch(remote, f"refs/tags/v{version}")
    base = history_free_commit(upstream, previous, version)
    entries, conflicts, report = merge(previous, ours, base, version)
    if cargo and not conflicts and not report["problems"]:
        entries, problems = finish_with_cargo(entries)
        report["problems"] += problems
    entries = with_state(entries, dict(state, version=version, commit=upstream, base=base))
    names, sources = review_notes(entries, ours)
    try:
        fetch(remote, state["commit"])
        workflows = git_text("diff", "--name-only", state["commit"], upstream, "--", ".github").splitlines()
    except SyncError:
        workflows = ["(could not compare)"]
    result = {
        "version": version, "previous": state["version"], "main": git_text("rev-parse", ours), "base": base,
        "conflicts": sorted(conflicts), "problems": report["problems"], "kept_deleted": report["kept_deleted"],
        "check_names": names, "new_sources": sources, "upstream_github": workflows,
    }
    return result, entries, conflicts


def prepare(version, out, cargo=True):
    out.mkdir(parents=True, exist_ok=True)
    result, entries, _ = build(version, "HEAD", cargo)
    refs = {"refs/sync/base": result["base"]}
    if not (result["conflicts"] or result["problems"]):
        message = (f"Sync with upstream VectorCraft {version}\n\nUpstream's changes since {result['previous']}, without its history, "
                   f"merged by .github/scripts/upstream-sync.py.\n")
        refs["refs/sync/head"] = commit_tree(write_tree(entries), [result["main"]], message)
        result["head"] = refs["refs/sync/head"]
    try:
        for ref, commit in refs.items():
            git("update-ref", ref, commit)
        parent = git_text("rev-parse", result["base"] + "^")
        git("bundle", "create", str(out / "sync.bundle"), *refs, "--not", result["main"], parent)
    finally:
        for ref in refs:
            git("update-ref", "-d", ref)
    (out / "result.json").write_text(json.dumps(result, indent=2))
    print(f"{version}: {len(result['conflicts'])} conflicts, {len(result['problems'])} problems")
    return result


def resolve(version):
    if git_text("status", "--porcelain"):
        raise SyncError("Commit or remove your changes first: the merge replaces the working tree")
    result, entries, conflicts = build(version, "HEAD", cargo=False)
    git("read-tree", "-u", "--reset", write_tree(entries))
    lines = b""
    for path, stages in conflicts.items():
        name = path.encode("utf-8", "surrogateescape")
        lines += b"0 " + b"0" * 40 + b"\t" + name + b"\0"
        lines += b"".join(f"{mode} {oid} {stage}\t".encode() + name + b"\0" for stage, (mode, oid) in stages.items())
    git("update-index", "-z", "--index-info", data=lines)
    print(json.dumps(result, indent=2))
    print(f"\n{len(conflicts)} files to resolve (git status). Then run `cargo metadata` and `cargo fmt --all`, commit as one\n"
          f"ordinary commit, and open a pull request from a branch such as {BRANCH}. CI lints it against\n{base_ref(version)}, which the workflow pushes.")


# ---------------------------------------------------------------- detect

def branch_state(main):
    """What `origin`'s sync branch holds: (tip, "none" | "ours" | "current" | "theirs").

    "theirs" is a person's work in progress, which is never overwritten; "current" is this
    workflow's own commit on the current main."""
    tip = git_text("ls-remote", "origin", f"refs/heads/{BRANCH}").split("\t")[0]
    if not tip:
        return "", "none"
    fetch("origin", f"refs/heads/{BRANCH}")
    state, merged = read_state(tip), read_state(main)
    if state and merged and version_key(state["version"]) <= version_key(merged["version"]):
        return tip, "ours"  # left over from a sync that is merged
    if git_text("show", "-s", "--format=%ae", tip) != BOT_EMAIL:
        return tip, "theirs"
    parents = git_text("cat-file", "commit", tip).split("\n\n")[0]
    return tip, "current" if f"\nparent {git_text('rev-parse', main)}\n" in parents else "ours"


def detect(wanted):
    """The version to sync, or an empty string, and why."""
    state = required_state("HEAD")
    listing = git_text("ls-remote", "--tags", f"{GITHUB}/{state['repository']}")
    version = valid_version(wanted) if wanted else latest_release(listing)
    if version is None or f"refs/tags/v{version}\n" not in listing + "\n":
        raise SyncError("Upstream has no such release")
    if version_key(version) <= version_key(state["version"]):
        return "", f"main already contains upstream {state['version']}; the latest is {version}"
    tip, holder = branch_state("HEAD")
    if holder == "theirs":
        return "", f"{BRANCH} has a person's commits; not touching it"
    if holder == "current" and required_state(tip)["version"] == version:
        return "", f"{BRANCH} already holds {version} on the current main"
    return version, f"upstream {version} is new (main contains {state['version']})"


# ---------------------------------------------------------------- publish

def check_result(result, main):
    """Check what `prepare` handed over before it is pushed: it handled untrusted content."""
    valid_version(result["version"])
    state = required_state(main)
    if version_key(result["version"]) <= version_key(state["version"]):
        raise SyncError("The result is not newer than main")
    if git_text("rev-parse", main) != result["main"]:
        raise SyncError("main moved since the merge; the next run rebuilds it")
    base = result["base"]
    if not SHA.fullmatch(base) or git_text("show", "-s", "--format=%P", base) != state["base"]:
        raise SyncError("The upstream commit is not a history-free commit on the previous one")
    if git_text("rev-parse", f"{base}:.github") != git_text("rev-parse", f"{state['base']}:.github"):
        raise SyncError("The upstream commit changes .github")
    head = result.get("head")
    if head is None:
        return
    if result["conflicts"] or result["problems"]:
        raise SyncError("A merge with conflicts has no commit to push")
    if not SHA.fullmatch(head) or git_text("show", "-s", "--format=%P", head) != result["main"]:
        raise SyncError("The sync commit is not a single commit on main")
    if git_text("diff", "--name-only", main, head, "--", ".github").splitlines() != [STATE]:
        raise SyncError("The sync commit changes .github beyond its state file")
    pushed = required_state(head)
    if (pushed["version"], pushed["base"], pushed["repository"]) != (result["version"], base, state["repository"]):
        raise SyncError("The sync commit records another release")
    entries, before = read_tree(head), read_tree(main)
    changed = [entry[1] for path, entry in entries.items() if entry != before.get(path) and entry[0] != "160000"]
    if any(len(MARKER.findall(blob)) > 1 for blob in read_blobs(changed).values()):
        raise SyncError("The sync commit contains conflict markers")


def file_list(paths, limit=200):
    """Names from upstream as inert Markdown: one code span each, no mention or link."""
    shown = [f"- `{re.sub(r'[^ -~]|`', '?', str(path))[:200]}`" for path in paths[:limit]]
    return "\n".join(shown + ([f"- and {len(paths) - limit} more"] if len(paths) > limit else []))


def section(title, paths, note=""):
    return f"\n### {title} ({len(paths)})\n{note}{chr(10) if note else ''}\n{file_list(paths)}\n" if paths else ""


def describe(result):
    version, previous = result["version"], result["previous"]
    clean = "head" in result
    if clean:
        text = (f"Brings upstream VectorCraft {previous} to {version} into Bezio as one commit, without upstream's history. "
                "The merge had no conflicts, but nobody has reviewed it.\n\n"
                "**Merge only when the checks pass and the changes are reviewed**: this is third-party code, and the release "
                "workflow builds main with the signing secrets. Nothing merges this pull request automatically. The sync workflow "
                "started the checks on this branch; approving the waiting pull-request runs adds a second run on the merge "
                "result.\n\nPush fixes to this branch: once it has a person's commit, the workflow leaves it alone.\n")
    else:
        text = (f"Upstream VectorCraft {version} does not merge into Bezio (which contains {previous}) by itself. "
                "Nothing was pushed to main or to a branch.\n\nTo resolve it, in a clean checkout of main:\n\n"
                f"```\ngit switch -c {BRANCH}\npython3 .github/scripts/upstream-sync.py resolve --version {version}\n```\n\n"
                "The conflicted files are then unmerged in the index, with the renames and the clean files already done. "
                "Commit the result as one ordinary commit and open a pull request that closes this issue.\n")
    return (text + section("Conflicts", result["conflicts"]) + section("Problems", result["problems"])
            + section("Names to check", result["check_names"], "New lines here still name upstream: a file format, a link or a brand.")
            + section("New dependency sources", result["new_sources"])
            + section("Left out", result["kept_deleted"], "Bezio removed these files or their folder; upstream changed or added them.")
            + section("Upstream changes under .github, never taken", result["upstream_github"]))[:60000]


def gh(*args, check=True):
    done = subprocess.run(["gh", *args], capture_output=True, text=True, encoding="utf-8")
    if check and done.returncode:
        raise SyncError(f"gh {args[0]} {args[1]} failed: {done.stderr.strip()[-600:]}")
    return done


def upsert(kind, label, title, body, create=()):
    """Create or update the open issue or pull request with `label`. Returns the `gh` result."""
    selector = ("--head", BRANCH) if kind == "pr" else ("--label", label)
    found = json.loads(gh(kind, "list", "--state", "open", *selector, "--json", "number").stdout)
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "body.md"
        path.write_text(body, encoding="utf-8")
        if found:
            return gh(kind, "edit", str(found[0]["number"]), "--title", title, "--body-file", str(path))
        return gh(kind, "create", "--title", title, "--body-file", str(path), "--label", label, *create, check=False)


def close_conflict_issues(version):
    for issue in json.loads(gh("issue", "list", "--state", "open", "--label", CONFLICT_LABEL, "--json", "number").stdout):
        gh("issue", "close", str(issue["number"]), "--comment", f"Upstream {version} merges without conflicts.")


def workflows_to_start(changed):
    """The checks a person's pull request with these changes would start."""
    start = ["ci.yml", "affinity-corpus.yml", "print.yml"]
    for workflow, folders in (("packaging-lint.yml", ("packaging", "assets/brand")),
                              ("freebsd.yml", ("packaging/freebsd", "packaging/env.sh")),
                              ("windows-arm64.yml", ("packaging/windows",))):
        if any(under(path, folder) for path in changed for folder in folders):
            start.append(workflow)
    return start


def declined(version):
    """Whether a person closed this release's pull request without merging it."""
    closed = json.loads(gh("pr", "list", "--state", "closed", "--head", BRANCH, "--json", "title,mergedAt").stdout)
    return any(pr["title"] == pr_title(version) and not pr["mergedAt"] for pr in closed)


def pr_title(version):
    return f"Sync with upstream VectorCraft {version}"


def publish(folder, main, manual):
    result = json.loads((folder / "result.json").read_text())
    # The bundle builds on the previous release's commit, which must be reachable to unpack it.
    previous = base_ref(required_state(main)["version"])
    fetch("origin", f"{previous}:{previous}")
    fetch_base(required_state(main))
    git("fetch", "--quiet", "--no-tags", str(folder / "sync.bundle"), "refs/sync/*:refs/sync/*")
    check_result(result, main)
    version, body = result["version"], describe(result)

    ref = base_ref(version)
    existing = git_text("ls-remote", "origin", ref).split("\t")[0]
    if existing and existing != result["base"]:
        raise SyncError(f"{ref} exists with another tree: upstream moved its v{version} tag")
    if not existing:
        git("push", "--quiet", "origin", f"{result['base']}:{ref}")
    for label, color, about in ((LABEL, "1d76db", "Sync with an upstream release"),
                                (CONFLICT_LABEL, "b60205", "An upstream release needs a manual merge")):
        gh("label", "create", label, "--color", color, "--description", about, "--force")

    if "head" not in result:
        done = upsert("issue", CONFLICT_LABEL, f"Upstream VectorCraft {version} needs a manual merge", body)
        if done.returncode:
            raise SyncError("The issue could not be opened: " + done.stderr.strip()[-600:])
        return "issue"

    if not manual and declined(version):
        print(f"The pull request for {version} was closed without merging; run the workflow by hand to reopen the question")
        return "declined"
    tip, holder = branch_state(main)
    if holder == "theirs":
        raise SyncError(f"{BRANCH} has a person's commits; not touching it")
    git("push", "--quiet", f"--force-with-lease=refs/heads/{BRANCH}:{tip}", "origin", f"{result['head']}:refs/heads/{BRANCH}")
    done = upsert("pr", LABEL, pr_title(version), body, ("--head", BRANCH, "--base", "main"))
    outcome = "pr"
    if done.returncode:
        # Repository setting: "Allow GitHub Actions to create and approve pull requests".
        print(done.stderr.strip()[-600:], file=sys.stderr)
        link = f"{GITHUB}/{os.environ['GITHUB_REPOSITORY']}/compare/main...{BRANCH}?expand=1"
        note = f"The workflow could not open the pull request itself. [Open it here]({link}).\n\n"
        done = upsert("issue", LABEL, f"Upstream VectorCraft {version} is ready for a pull request", note + body)
        if done.returncode:
            raise SyncError("Neither a pull request nor an issue could be opened: " + done.stderr.strip()[-600:])
        outcome = "issue"
    close_conflict_issues(version)
    changed = git_text("diff", "--name-only", main, result["head"]).splitlines()
    failed = [name for name in workflows_to_start(changed) if gh("workflow", "run", name, "--ref", BRANCH, check=False).returncode]
    if failed:
        raise SyncError("These checks did not start: " + ", ".join(failed))
    return outcome


# ---------------------------------------------------------------- ci.yml

def ci_env(event, ref_name):
    """The environment of a CI run whose change moves the recorded upstream release: test-lint judges
    Bezio's lines over the upstream tree, not all of upstream's, and the tests don't stop at the
    first failure."""
    head = git_text("rev-parse", "HEAD")
    if event == "workflow_dispatch" and ref_name != "main":
        git("fetch", "--quiet", "--no-tags", "--depth=1", "origin", "refs/heads/main")
        before = git_text("rev-parse", "FETCH_HEAD")
    else:
        if git("rev-parse", "--verify", "--quiet", "HEAD^1", check=False).returncode:
            git("fetch", "--quiet", "--no-tags", "--depth=2", "origin", head)
        before = git_text("rev-parse", "HEAD^1")
    state, old = read_state("HEAD"), read_state(before)
    if state is None or (old and old["version"] == state["version"]):
        return {}
    return {"TEST_LINT_BASE": fetch_base(state), "NEXTEST_PROFILE": "sync"}


def append(variable, lines):
    path = os.environ.get(variable)
    if path:
        with open(path, "a", encoding="utf-8") as out:
            out.writelines(line + "\n" for line in lines)


def main(argv):
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("detect").add_argument("--version", default="")
    for name in ("prepare", "resolve"):
        commands.add_parser(name).add_argument("--version", required=True, type=valid_version)
    commands.choices["prepare"].add_argument("--out", required=True, type=Path)
    commands.choices["prepare"].add_argument("--no-cargo", action="store_true")
    commands.add_parser("publish").add_argument("--in", dest="folder", required=True, type=Path)
    commands.choices["publish"].add_argument("--manual", action="store_true")
    commands.add_parser("ci-env")
    args = parser.parse_args(argv)
    if args.command == "detect":
        version, reason = detect(args.version)
        print(reason)
        append("GITHUB_OUTPUT", [f"version={version}"])
        append("GITHUB_STEP_SUMMARY", [reason])
    elif args.command == "prepare":
        append("GITHUB_STEP_SUMMARY", [describe(prepare(args.version, args.out, not args.no_cargo))])
    elif args.command == "resolve":
        resolve(args.version)
    elif args.command == "publish":
        print(publish(args.folder, "HEAD", args.manual))
    else:
        values = ci_env(os.environ.get("GITHUB_EVENT_NAME", ""), os.environ.get("GITHUB_REF_NAME", ""))
        print(values or "Not an upstream sync")
        append("GITHUB_ENV", [f"{name}={value}" for name, value in values.items()])


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except SyncError as error:
        sys.exit(f"upstream-sync: {error}")
