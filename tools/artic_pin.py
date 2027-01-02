"""Move the workspace's Artic pin or check its members in dependency order."""

import argparse
import copy
from graphlib import TopologicalSorter
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib


ARTIC = "https://github.com/wolfware-labs/artic.git"
MANIFEST = Path("Cargo.toml")
LOCK = Path("Cargo.lock")
REVISION = re.compile("[0-9a-f]{40}")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?")
FAILED_SCRIPT = re.compile(r"^error: (?:failed to run custom build command for `)?([^\s`@]+)(?: v|@)[0-9]", re.MULTILINE)
LIMIT = 8192
MARKER_BYTES = 48


def diagnostic(text):
    """Untrusted terminal text. Do not put it in Markdown. Long text keeps its start and end."""
    text = text.replace("\t", "    ")
    data = "".join(c for c in text if c == "\n" or c.isprintable()).rstrip().encode()
    if len(data) <= LIMIT:
        return data.decode()
    half = (LIMIT - MARKER_BYTES) // 2
    start, end = (part.decode(errors="ignore") for part in (data[:half], data[-half:]))
    left_out = len(data) - len(start.encode()) - len(end.encode())
    return f"{start}\n[... {left_out} bytes left out ...]\n{end}"


def github(endpoint, *args):
    result = subprocess.run(
        ["gh", "api", "--hostname", "github.com", f"repos/wolfware-labs/artic/{endpoint}", *args],
        capture_output=True,
    )
    if result.returncode:
        raise ValueError("cannot read Artic from GitHub: " + result.stderr.decode(errors="replace"))
    return result.stdout.decode()


def compare(base, head):
    return json.loads(github(f"compare/{base}...{head}?per_page=1"))["status"]


def is_artic(name):
    return name == "artic" or name.startswith("artic-")


def pins(manifest):
    entries = {}
    for name, spec in manifest["workspace"]["dependencies"].items():
        if not isinstance(spec, dict):
            if is_artic(name):
                raise ValueError(f"missing Git pin for {name}")
            continue
        if is_artic(spec.get("package", name)) or spec.get("git") == ARTIC:
            if spec.get("git") != ARTIC or not REVISION.fullmatch(spec.get("rev", "")):
                raise ValueError(f"invalid Artic pin for {name}")
            entries[name] = spec
    versions = {(spec["rev"], spec["version"]) for spec in entries.values()}
    if len(versions) != 1:
        raise ValueError("expected one Artic revision and version across all entries")
    return entries, versions.pop()


def update_manifest(text, manifest, entries, revision, version):
    lines = text.splitlines(keepends=True)
    starts = [i for i, line in enumerate(lines) if line.strip() == "[workspace.dependencies]"]
    if len(starts) != 1:
        raise ValueError("expected one [workspace.dependencies] section")
    expected = copy.deepcopy(manifest)
    remaining = set(entries)
    for index in range(starts[0] + 1, len(lines)):
        line = lines[index]
        if line.lstrip().startswith("["):
            break
        name = line.partition("=")[0].strip()
        if name not in remaining:
            continue
        for key, value in (("rev", revision), ("version", version)):
            pattern = rf'([{{,]\s*{key}\s*=\s*")[^"]*"'
            line, count = re.subn(pattern, lambda m: m[1] + value + '"', line)
            if count != 1:
                raise ValueError(f"expected one {key} in the Artic entry for {name}")
            expected["workspace"]["dependencies"][name][key] = value
        lines[index] = line
        remaining.remove(name)
    updated = "".join(lines)
    if remaining or tomllib.loads(updated) != expected:
        raise ValueError("unexpected Artic manifest layout")
    return updated.encode()


def cargo(*args, stderr=subprocess.PIPE):
    env = os.environ.copy()
    for key in (
        "GH_TOKEN", "GITHUB_TOKEN", "GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN",
        "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_RUNTIME_TOKEN",
    ):
        env.pop(key, None)
    env["CARGO_TERM_QUIET"] = "true"
    env["CARGO_TERM_VERBOSE"] = "false"
    env["CARGO_TERM_COLOR"] = "never"
    env["CARGO_TERM_PROGRESS_WHEN"] = "never"
    # Set, not removed: Cargo fills in a missing variable from an `[env]` table in the caller's config.
    env["ARTIC_UPDATE_GOLDENS"] = "0"
    env["ARTIC_REQUIRE_GPU"] = "1"
    return subprocess.run(["cargo", *args], env=env, stdout=subprocess.PIPE, stderr=stderr)


def resolution(*args):
    result = cargo(*args)
    if result.returncode:
        raise ValueError("resolution failed: " + result.stderr.decode(errors="replace"))
    return result.stdout


def metadata():
    data = json.loads(resolution("metadata", "--format-version", "1", "--all-features", "--locked"))
    if data["version"] != 1 or Path(data["workspace_root"]) != Path.cwd():
        raise ValueError("unexpected Cargo workspace or metadata version")
    return data


def reachable(edges, roots, excluded=()):
    pending = list(roots)
    seen = set()
    while pending:
        package = pending.pop()
        if package not in seen and package not in excluded:
            seen.add(package)
            pending.extend(edges[package])
    return seen


def package_sets(graph, revision, version):
    source = f"git+{ARTIC}?rev={revision}#{revision}"
    artic = set()
    for package in graph["packages"]:
        origin = package["source"] or ""
        if is_artic(package["name"]) or origin.startswith(f"git+{ARTIC}?"):
            if origin != source or package["version"] != version:
                raise ValueError(f"unexpected Artic source or version for {package['name']}")
            artic.add(package["id"])
    if not artic:
        raise ValueError("no Artic packages found in Cargo metadata")

    edges = {node["id"]: node["dependencies"] for node in graph["resolve"]["nodes"]}
    packages = {p["id"]: p for p in graph["packages"]}
    independent = reachable(edges, graph["workspace_members"], excluded=artic)
    doodle = set()
    for key in independent:
        package = packages[key]
        doodle.add((package["name"], f"{package['version']} ({package['source'] or 'path'})"))
    return doodle, {packages[key]["name"] for key in reachable(edges, artic)}, artic


def shared_changes(before, after):
    (old, old_names, _), (new, new_names, _) = before, after
    shared = old_names | new_names
    changes = []
    unrelated = []
    removed, added = old - new, new - old
    for name in sorted({name for name, _ in removed | added}):
        was = ", ".join(sorted(v for n, v in removed if n == name))
        now = ", ".join(sorted(v for n, v in added if n == name))
        change = f"{name} {was or 'added'} -> {now or 'removed'}"
        if name in shared:
            changes.append(change)
        else:
            unrelated.append(change)
    if unrelated:
        raise ValueError("resolution changed packages Artic does not use:\n" + "\n".join(unrelated))
    return changes


def prepare(revision):
    if not REVISION.fullmatch(revision):
        raise ValueError("expected a full 40-digit hexadecimal revision")
    if MANIFEST.is_symlink() or LOCK.is_symlink():
        raise ValueError("expected regular workspace files")
    original = MANIFEST.read_bytes()
    lock = LOCK.read_bytes()
    manifest = tomllib.loads(original.decode())
    entries, (old, previous) = pins(manifest)
    if old == revision:
        print(f"Artic unchanged at {old}")
        return
    tip = json.loads(github("git/ref/heads/main"))["object"]["sha"]
    if not REVISION.fullmatch(tip):
        raise ValueError("invalid revision for Artic main")
    if compare(old, revision) != "ahead" or compare(revision, tip) not in ("ahead", "identical"):
        raise ValueError("Artic history requires a newer revision on main")

    upstream = github(f"contents/Cargo.toml?ref={revision}", "-H", "Accept: application/vnd.github.raw+json")
    version = tomllib.loads(upstream)["workspace"]["package"]["version"]
    if not VERSION.fullmatch(version):
        raise ValueError("invalid Artic version")
    updated = update_manifest(original.decode(), manifest, entries, revision, version)
    before = package_sets(metadata(), old, previous)
    *_, artic = before
    try:
        MANIFEST.write_bytes(updated)
        # Naming Artic's packages unlocks what they used. Cargo still keeps each version that fits.
        resolution("update", *sorted(artic))
        after = package_sets(metadata(), revision, version)
        changes = shared_changes(before, after)
    except BaseException:
        MANIFEST.write_bytes(original)
        LOCK.write_bytes(lock)
        raise
    print(f"Artic {old} -> {revision} (version {version})")
    for change in changes:
        print(f"Shared package: {change}")


def ordered_members(graph, names):
    members = set(graph["workspace_members"])
    needs = {key: set() for key in members}
    dev = []
    for node in graph["resolve"]["nodes"]:
        if node["id"] not in members:
            continue
        for dep in node["deps"]:
            if dep["pkg"] not in members:
                continue
            if any(kind["kind"] != "dev" for kind in dep["dep_kinds"]):
                needs[node["id"]].add(dep["pkg"])
            else:
                dev.append((node["id"], dep["pkg"]))
    for user, used in sorted(dev, key=lambda edge: (names[edge[0]], names[edge[1]])):
        if user not in reachable(needs, [used]):
            needs[user].add(used)
    sorter = TopologicalSorter(needs)
    sorter.prepare()
    order = []
    while sorter.is_active():
        ready = sorted(sorter.get_ready(), key=names.get)
        order.extend(ready)
        sorter.done(*ready)
    return [names[key] for key in order]


def build_failure(build, packages):
    """Return the failed package, if known, plus all compiler errors and Cargo's stderr."""
    owner, text = None, ""
    for line in build.stdout.splitlines():
        if not line.startswith(b"{"):
            continue
        event = json.loads(line)
        if event["reason"] == "compiler-message" and event["message"]["level"] == "error":
            owner = owner or packages[event["package_id"]]
            text += event["message"].get("rendered") or event["message"]["message"]
    stderr = build.stderr.decode(errors="replace")
    script = FAILED_SCRIPT.search(stderr)
    return owner or (script and script[1]), text + stderr


def check():
    graph = metadata()
    packages = {p["id"]: p["name"] for p in graph["packages"]}
    order = ordered_members(graph, packages)
    for name in order:
        build = cargo("build", "--locked", "-p", name, "--all-targets", "--message-format=json")
        if build.returncode:
            owner, text = build_failure(build, packages)
            if not owner:
                raise ValueError("build incomplete: " + text)
            kind = "crate" if owner in order else "dependency"
            print(diagnostic(f"build failed in {kind} {owner}: {text}"), file=sys.stderr)
            return 1
        test = cargo("test", "--locked", "-p", name, stderr=subprocess.STDOUT)
        if test.returncode:
            text = test.stdout.decode(errors="replace")
            if "test failed, to rerun pass" not in text:
                raise ValueError("test run incomplete: " + text)
            print(diagnostic(f"test failed in crate {name}: {text}"), file=sys.stderr)
            return 1
    print(f"Checked {len(order)} workspace members.")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("prepare").add_argument("revision")
    commands.add_parser("check")
    args = parser.parse_args()
    try:
        if args.command == "check":
            return check()
        prepare(args.revision)
        return 0
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(diagnostic(f"Artic update incomplete: {error}"), file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
