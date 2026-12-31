"""Move the workspace's Artic pin or check its members in layer order."""

import argparse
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


def diagnostic(text):
    line = " ".join(text.split())
    line = "".join(c for c in line if c.isprintable())
    line = re.sub(r"([\\`*_{}\[\]()<>#!|~])", r"\\\1", line)
    return line.replace("@", "＠").replace("::", "∷").encode()[:2048].decode(errors="ignore")


def github(endpoint, *args):
    result = subprocess.run(
        ["gh", "api", "--hostname", "github.com", f"repos/wolfware-labs/artic/{endpoint}", *args],
        capture_output=True,
    )
    if result.returncode:
        raise ValueError("cannot read Artic history or manifest from GitHub")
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
            entries[name][key] = value
        lines[index] = line
        remaining.remove(name)
    updated = "".join(lines)
    if remaining or tomllib.loads(updated) != manifest:
        raise ValueError("unexpected Artic manifest layout")
    return updated.encode()


def cargo(*args):
    env = os.environ.copy()
    env.pop("ARTIC_UPDATE_GOLDENS", None)
    env["ARTIC_REQUIRE_GPU"] = "1"
    return subprocess.run(["cargo", *args], env=env, capture_output=True)


def metadata(*args):
    result = cargo("metadata", "--format-version", "1", "--all-features", *args)
    if result.returncode:
        raise ValueError("resolution failed: " + result.stderr.decode(errors="replace"))
    data = json.loads(result.stdout)
    if data["version"] != 1 or Path(data["workspace_root"]) != Path.cwd():
        raise ValueError("unexpected Cargo workspace or metadata version")
    return data


def packages_reachable_without_artic(graph, revision, version):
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
    pending = list(graph["workspace_members"])
    seen = set()
    while pending:
        package = pending.pop()
        if package not in seen and package not in artic:
            seen.add(package)
            pending.extend(edges[package])
    return seen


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
    if compare(old, revision) != "ahead" or compare(revision, "main") not in ("ahead", "identical"):
        raise ValueError("Artic history requires a newer revision on main")

    upstream = github(f"contents/Cargo.toml?ref={revision}", "-H", "Accept: application/vnd.github.raw+json")
    version = tomllib.loads(upstream)["workspace"]["package"]["version"]
    if not VERSION.fullmatch(version):
        raise ValueError("invalid Artic version")
    updated = update_manifest(original.decode(), manifest, entries, revision, version)
    before = packages_reachable_without_artic(metadata("--locked"), old, previous)
    try:
        MANIFEST.write_bytes(updated)
        if packages_reachable_without_artic(metadata(), revision, version) != before:
            raise ValueError("resolution changed unrelated packages")
    except BaseException:
        MANIFEST.write_bytes(original)
        LOCK.write_bytes(lock)
        raise
    print(f"Artic {old} -> {revision} (version {version})")


def ordered_members(names):
    lines = Path("docs/architecture.md").read_text(encoding="utf-8").splitlines()
    headers = [i for i, line in enumerate(lines) if re.match(r"^\|\s*Layer\s*\|\s*Crate\s*\|", line)]
    if len(headers) != 1:
        raise ValueError("expected one architecture layer table")
    layers = {}
    for line in lines[headers[0] + 2:]:
        if not line.startswith("|"):
            break
        match = re.match(r"^\|\s*(dev|[0-9]+)\s*\|\s*`([a-zA-Z0-9_-]+)`", line)
        if not match:
            raise ValueError("unknown layer or crate in the architecture table")
        layer, name = match.groups()
        if name in layers:
            raise ValueError(f"duplicate layer for {name}")
        layers[name] = (layer == "dev", 0 if layer == "dev" else int(layer), name)
    if set(layers) != set(names) or len(layers) != len(names) or not layers:
        raise ValueError("architecture layers do not match workspace members")
    return sorted(layers, key=layers.get)


def build_failure(output, packages, members):
    for line in output.splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-message" and event["message"]["level"] == "error":
            owner = event["package_id"]
            kind = "crate" if owner in members else "dependency"
            message = event["message"]
            return f"build failed in {kind} {packages[owner]}: {message.get('rendered') or message['message']}"
    return None


def check():
    graph = metadata("--locked")
    packages = {p["id"]: p["name"] for p in graph["packages"]}
    members = graph["workspace_members"]
    order = ordered_members([packages[p] for p in members])
    for name in order:
        build = cargo("build", "--locked", "-p", name, "--all-targets", "--message-format=json")
        if build.returncode:
            failure = build_failure(build.stdout, packages, members)
            if failure is None:
                raise ValueError("build incomplete: " + build.stderr.decode(errors="replace"))
            print(diagnostic(failure), file=sys.stderr)
            return 1
        test = cargo("test", "--locked", "-p", name)
        if test.returncode:
            output = test.stdout.decode(errors="replace")
            _, marker, failures = output.partition("failures:")
            stderr = test.stderr.decode(errors="replace")
            if not marker and "test failed" not in stderr:
                raise ValueError("test run incomplete: " + stderr)
            detail = failures if marker else stderr
            print(diagnostic(f"test failed in crate {name}: {detail}"), file=sys.stderr)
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
