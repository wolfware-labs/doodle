import contextlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import tomllib
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).resolve().with_name("artic_pin.py")
OLD = "1" * 40
NEW = "2" * 40
TIP = "3" * 40
URL = "https://github.com/wolfware-labs/artic.git"
PINS = ("artic-core", "artic-test")
CREDENTIALS = (
    "GH_TOKEN", "GITHUB_TOKEN", "GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN",
    "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_RUNTIME_TOKEN",
)
MEMBERS = {"doodle-theme": 2, "doodle-controls": 2, "doodle-core": 1, "doodle-test": "dev"}


def manifest(revision, version):
    pins = "\n".join(
        f'{name} = {{ version = "{version}", git = "{URL}", rev = "{revision}" }}'
        for name in PINS
    )
    return (
        '[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n'
        '[workspace.package]\nversion = "0.1.0"\n'
        f'[workspace.dependencies]\n{pins}\n# {OLD} stays in this comment\n'
        '[workspace.lints.rust]\nunsafe_code = "deny"\n'
    )


class PinTests(unittest.TestCase):
    def setUp(self):
        target = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve()
        target.mkdir(parents=True, exist_ok=True)
        folder = self.enterContext(tempfile.TemporaryDirectory(dir=target))
        self.root = Path(folder) / "workspace"
        self.root.mkdir()
        self.enterContext(contextlib.chdir(self.root))
        self.enterContext(patch.dict(os.environ, CARGO_TARGET_DIR=str(Path(folder) / "build"),
                                     CARGO_NET_OFFLINE="true", CARGO_BUILD_JOBS="1"))
        for name in MEMBERS:
            self.package(Path("crates") / name)
        self.toml = Path("Cargo.toml")
        self.toml.write_text(manifest(OLD, "0.1.0"), encoding="utf-8")
        self.lock = Path("Cargo.lock")
        self.lock.write_text(self.lock_text(OLD, "0.1.0"), encoding="utf-8")
        self.layers = Path("docs/architecture.md")
        self.layers.parent.mkdir()
        rows = "".join(f"| {layer} | `{name}` | Test | |\n" for name, layer in MEMBERS.items())
        self.layers.write_text(
            "| Layer | Crate | Holds | Must not know |\n|---|---|---|---|\n" + rows,
            encoding="utf-8",
        )
        self.history = {OLD: "ahead", NEW: "identical"}
        self.problem = None
        self.locked = []
        self.resolved = []

    def package(self, directory):
        (directory / "src").mkdir(parents=True)
        (directory / "src/lib.rs").write_text("", encoding="utf-8")
        (directory / "Cargo.toml").write_text(
            f'[package]\nname = "{directory.name}"\nversion = "0.1.0"\nedition = "2024"\n',
            encoding="utf-8",
        )

    @staticmethod
    def lock_text(revision, version):
        return "version = 4\n" + "".join(
            f'[[package]]\nname = "{name}"\nversion = "{version}"\n'
            f'source = "git+{URL}?rev={revision}#{revision}"\n' for name in PINS
        )

    def snapshot(self):
        return {p: (p.read_bytes(), p.stat().st_mtime_ns)
                for p in self.root.rglob("*") if p.is_file()}

    def response(self, args, **kwargs):
        if args[0] == "gh":
            self.assertEqual(args[:4], ["gh", "api", "--hostname", "github.com"])
            if self.problem == "github":
                return subprocess.CompletedProcess(args, 1, b"", b"gh: Not \x1b[31mFound (HTTP 404)")
            endpoint = args[4]
            prefix = "repos/wolfware-labs/artic/"
            if endpoint == f"{prefix}git/ref/heads/main":
                output = json.dumps({"object": {"sha": TIP}})
            elif endpoint == f"{prefix}contents/Cargo.toml?ref={NEW}":
                output = '[workspace.package]\nversion = "0.2.0"\n'
            else:
                self.assertIn(endpoint, (f"{prefix}compare/{OLD}...{NEW}?per_page=1",
                                         f"{prefix}compare/{NEW}...{TIP}?per_page=1"))
                base = endpoint.split("/")[-1].split("...")[0]
                output = json.dumps({"status": self.history[base]})
        else:
            self.assertEqual(args[:2], ["cargo", "metadata"])
            if "--locked" not in args:
                self.assertEqual(self.toml.read_text(encoding="utf-8"), manifest(NEW, "0.2.0"))
                self.lock.write_text(self.lock_text(NEW, "0.2.0"), encoding="utf-8")
                if self.problem == "interrupt":
                    raise KeyboardInterrupt
                if self.problem == "resolution":
                    return subprocess.CompletedProcess(args, 101, b"", b"could not resolve fixture")
            packages = tomllib.loads(self.lock.read_text(encoding="utf-8"))["package"]
            for package in packages:
                package["id"] = package["name"]
            if self.problem == "mixed" and "--locked" not in args:
                packages[0]["source"] = f"git+{URL}?rev={OLD}#{OLD}"
            packages.append({"id": "member", "name": "member", "version": "0.1.0", "source": None})
            edges = {p["id"]: [] for p in packages}
            edges["member"].extend(PINS)
            extras = self.locked if "--locked" in args else self.resolved
            for name, version, users in extras:
                key = f"{name}-{version}"
                packages.append({"id": key, "name": name, "version": version, "source": "registry+fixture"})
                edges[key] = []
                for user in users:
                    edges[user].append(key)
            nodes = [{"id": key, "dependencies": deps} for key, deps in edges.items()]
            output = json.dumps({"version": 1, "workspace_root": str(self.root),
                                 "workspace_members": ["member"], "packages": packages,
                                 "resolve": {"nodes": nodes}})
        return subprocess.CompletedProcess(args, 0, output.encode(), b"")

    def prepare(self, revision, code):
        self.assertTrue(SCRIPT.is_file(), "missing prepare command for an Artic revision")
        return self.invoke(self.response, code, "prepare", revision)

    def invoke(self, run, code, *args):
        out, err = io.StringIO(), io.StringIO()
        with (
            patch("subprocess.run", side_effect=run),
            patch.object(sys, "argv", [str(SCRIPT), *args]),
            contextlib.redirect_stdout(out),
            contextlib.redirect_stderr(err),
            self.assertRaises(SystemExit) as exit,
        ):
            runpy.run_path(str(SCRIPT), run_name="__main__")
        self.assertEqual(exit.exception.code, code, err.getvalue())
        return out.getvalue() + err.getvalue()

    def test_identical_revision_writes_nothing(self):
        before = self.snapshot()
        self.assertIn("unchanged", self.prepare(OLD, 0))
        self.assertEqual(before, self.snapshot())

    def test_new_revision_updates_all_entries_and_only_the_two_files(self):
        before = self.snapshot()
        self.prepare(NEW, 0)
        self.assertEqual(self.toml.read_text(encoding="utf-8"), manifest(NEW, "0.2.0"))
        self.assertEqual(self.lock.read_text(encoding="utf-8"), self.lock_text(NEW, "0.2.0"))
        after = self.snapshot()
        for file in (self.toml, self.lock):
            del before[file.resolve()], after[file.resolve()]
        self.assertEqual(before, after)

    def test_invalid_history_is_refused_before_writing(self):
        before = self.snapshot()
        for base, relation in [(OLD, "behind"), (OLD, "diverged"), (NEW, "diverged"),
                               (NEW, "behind"), (OLD, "unknown")]:
            with self.subTest(base=base, relation=relation):
                self.history = {OLD: "ahead", NEW: "identical", base: relation}
                self.assertIn("history", self.prepare(NEW, 2))
                self.assertEqual(before, self.snapshot())
        self.assertIn("revision", self.prepare("main", 2))
        self.assertEqual(before, self.snapshot())

    def test_mixed_input_is_refused_before_writing(self):
        original = self.toml.read_text(encoding="utf-8")
        self.toml.write_text(original.replace(OLD, NEW, 1), encoding="utf-8")
        before = self.snapshot()
        self.assertIn("Artic", self.prepare(NEW, 2))
        self.assertEqual(before, self.snapshot())

    def test_wrong_repository_and_missing_entries_do_not_change_files(self):
        original = self.toml.read_text(encoding="utf-8")
        for changed in [original.replace(URL, URL + ".other"),
                        original.split("[workspace.dependencies]")[0]]:
            self.toml.write_text(changed, encoding="utf-8")
            before = self.snapshot()
            self.assertIn("Artic", self.prepare(NEW, 2))
            self.assertEqual(before, self.snapshot())

    def test_shared_changes_are_listed_by_name(self):
        both = ("member", "artic-core")
        old = ("other", "1.0.0", both)
        new = ("other", "1.1.0", both)
        member = ("other", "1.0.0", ("member",))
        moved = ("other", "1.1.0", ("member",))
        separate = ("other", "2.0.0", ("artic-core",))
        part = ("part", "0.3.0", ("other-1.0.0",))
        changed = ["Shared package: other 1.0.0 (registry+fixture) -> 1.1.0 (registry+fixture)"]
        for case, locked, resolved, expected in [
            ("moved", [old], [new], changed),
            ("new user", [member], [new], changed),
            ("former user", [old], [moved], changed),
            ("two versions", [member, separate], [moved, separate], changed),
            ("added", [old], [old, part], ["Shared package: part added -> 0.3.0 (registry+fixture)"]),
            ("removed", [old, part], [old], ["Shared package: part 0.3.0 (registry+fixture) -> removed"]),
            ("unchanged", [member], [old], []),
        ]:
            with self.subTest(case=case):
                self.locked, self.resolved = locked, resolved
                self.toml.write_text(manifest(OLD, "0.1.0"), encoding="utf-8")
                self.lock.write_text(self.lock_text(OLD, "0.1.0"), encoding="utf-8")
                self.assertEqual(self.prepare(NEW, 0).splitlines(),
                                 [f"Artic {OLD} -> {NEW} (version 0.2.0)", *expected])

    def test_resolution_or_validation_failure_restores_both_files(self):
        for problem, reason in [
            ("resolution", "could not resolve fixture"),
            ("mixed", "Artic"),
            ("github", "gh: Not [31mFound (HTTP 404)"),
            ("unrelated", "other 1.0.0 (registry+fixture) -> 1.1.0 (registry+fixture)"),
        ]:
            with self.subTest(problem=problem):
                before = self.snapshot()
                self.problem = problem
                if problem == "unrelated":
                    self.locked = [("other", "1.0.0", ("member",))]
                    self.resolved = [("other", "1.1.0", ("member",))]
                self.assertIn(reason, self.prepare(NEW, 2))
                self.assertEqual({p: data for p, (data, _) in before.items()},
                                 {p: data for p, (data, _) in self.snapshot().items()})

    def test_interrupt_after_lock_update_restores_both_files(self):
        original = self.toml.read_bytes(), self.lock.read_bytes()
        self.problem = "interrupt"
        with self.assertRaises(KeyboardInterrupt):
            self.prepare(NEW, 2)
        self.assertEqual((self.toml.read_bytes(), self.lock.read_bytes()), original)

    def check(self, code=1):
        self.assertTrue(SCRIPT.is_file(), "missing check command for the workspace")
        subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True)
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(SCRIPT), "check"],
            capture_output=True, text=True, encoding="utf-8",
            env={**os.environ, "ARTIC_UPDATE_GOLDENS": "1", **dict.fromkeys(CREDENTIALS, "dummy")},
        )
        self.assertEqual(result.returncode, code, result.stderr)
        return result.stdout + result.stderr

    def break_crates(self, *names):
        for name in names:
            Path(f"crates/{name}/src/lib.rs").write_text(f'compile_error!("broken {name}");', encoding="utf-8")

    def test_dev_layer_comes_last(self):
        self.break_crates("doodle-test", "doodle-theme")
        self.assertIn("build failed in crate doodle-theme", self.check())

    def test_layers_sort_as_numbers(self):
        table = self.layers.read_text(encoding="utf-8").replace("| 2 | `doodle-controls`", "| 10 | `doodle-controls`")
        self.layers.write_text(table, encoding="utf-8")
        self.break_crates("doodle-controls", "doodle-theme")
        self.assertIn("build failed in crate doodle-theme", self.check())

    def test_each_member_needs_exactly_one_row(self):
        table = self.layers.read_text(encoding="utf-8")
        row = next(line for line in table.splitlines(keepends=True) if "`doodle-core`" in line)
        for replacement, reason in [("", "do not match"), (row * 2, "duplicate layer")]:
            with self.subTest(reason=reason):
                self.layers.write_text(table.replace(row, replacement), encoding="utf-8")
                self.assertIn(reason, self.check(2))

    def test_lowest_layer_then_name_wins(self):
        self.break_crates("doodle-theme", "doodle-controls", "doodle-core")
        error = self.check()
        self.assertIn("build failed in crate doodle-core", error)
        self.assertIn("broken doodle-core", error)
        self.assertNotIn("broken doodle-controls", error)
        Path("crates/doodle-core/src/lib.rs").write_text("", encoding="utf-8")
        self.assertIn("build failed in crate doodle-controls", self.check())

    def test_broken_dev_dependency_names_its_own_workspace_crate(self):
        with Path("crates/doodle-controls/Cargo.toml").open("a", encoding="utf-8") as file:
            file.write('[dev-dependencies]\ndoodle-test = { path = "../doodle-test" }\n')
        Path("crates/doodle-test/src/lib.rs").write_text('compile_error!("dev failed");', encoding="utf-8")
        self.assertIn("build failed in crate doodle-test", self.check())

    def outside_dependency(self):
        outside = Path("../outside")
        self.package(outside)
        with Path("crates/doodle-core/Cargo.toml").open("a", encoding="utf-8") as file:
            file.write('[dependencies]\noutside = { path = "../../../outside" }\n')
        return outside

    def test_external_failure_names_the_dependency_without_a_workspace_crate(self):
        outside = self.outside_dependency()
        (outside / "src/lib.rs").write_text('compile_error!("outside failed");', encoding="utf-8")
        error = self.check()
        self.assertIn("build failed in dependency outside", error)
        self.assertNotIn("crate doodle-core", error)

    def check_build_script_failure(self, directory, owner):
        (directory / "build.rs").write_text("""
fn main() {
    for i in 0..100 {
        println!("cargo::warning=build script warning {i}");
    }
    panic!("fixture build script failed");
}
""", encoding="utf-8")
        error = self.check()
        self.assertTrue(error.startswith(f"build failed in {owner}: error: failed to run"), error)
        self.assertIn("fixture build script failed", error)

    def test_member_build_script_failure_names_the_crate(self):
        self.check_build_script_failure(Path("crates/doodle-controls"), "crate doodle-controls")

    def test_external_build_script_failure_names_the_dependency(self):
        self.check_build_script_failure(self.outside_dependency(), "dependency outside")

    def test_build_script_failure_starts_at_the_cargo_error(self):
        subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True)
        run = subprocess.run
        message = "error: failed to run custom build command for `doodle-core v0.1.0`"

        def fail_build(args, **kwargs):
            if args[:2] == ["cargo", "build"]:
                stderr = f"warning: earlier warning\n{message}\n".encode("utf-8")
                return subprocess.CompletedProcess(args, 101, b"", stderr)
            return run(args, **kwargs)

        self.assertEqual(self.invoke(fail_build, 1, "check"),
                         f"build failed in crate doodle-core: {message}\n")

    def test_macro_output_before_a_compiler_error_is_ignored(self):
        outside = self.outside_dependency()
        with (outside / "Cargo.toml").open("a", encoding="utf-8") as file:
            file.write("[lib]\nproc-macro = true\n")
        (outside / "src/lib.rs").write_text("""
use proc_macro::TokenStream;

#[proc_macro]
pub fn announce(_: TokenStream) -> TokenStream {
    println!("plain macro output");
    TokenStream::new()
}
""", encoding="utf-8")
        core = Path("crates/doodle-core")
        (core / "src/lib.rs").write_text("outside::announce!();\n", encoding="utf-8")
        (core / "tests").mkdir()
        (core / "tests/broken.rs").write_text('compile_error!("broken integration test");\n', encoding="utf-8")
        error = self.check()
        self.assertIn("build failed in crate doodle-core", error)
        self.assertIn("broken integration test", error)

    def test_test_failure_keeps_goldens_and_requires_the_gpu(self):
        golden = Path("crates/doodle-core/golden.png")
        golden.write_bytes(b"expected")
        Path("crates/doodle-core/src/lib.rs").write_text("""
#[test]
fn image() {
    if std::env::var_os("ARTIC_UPDATE_GOLDENS").is_some() {
        std::fs::write("golden.png", b"changed").unwrap();
    }
    assert_eq!(std::env::var("ARTIC_REQUIRE_GPU").unwrap(), "1");
    for key in CREDENTIALS {
        assert!(std::env::var_os(key).is_none(), "{key} was set");
    }
    panic!("different image");
}
""".replace("CREDENTIALS", json.dumps(CREDENTIALS)), encoding="utf-8")
        error = self.check()
        self.assertIn("test failed in crate doodle-core", error)
        self.assertIn("different image", error)
        self.assertEqual(golden.read_bytes(), b"expected")

    def test_only_the_layer_table_can_assign_members(self):
        table = self.layers.read_text(encoding="utf-8")
        self.layers.write_text(table.replace("| Layer | Crate |", "| Rank | Name |"), encoding="utf-8")
        self.assertIn("layer", self.check(2))

    def test_diagnostic_preserves_terminal_text_and_limits_bytes(self):
        diagnostic = runpy.run_path(str(SCRIPT))["diagnostic"]
        self.assertEqual(diagnostic("a\x1b[31m `b` **c** @d x::y\r\n\tf\u202e\n"), "a[31m `b` **c** @d x::y\n    f")
        self.assertEqual(diagnostic("界" * 900), "界" * 682)

    def test_interrupted_test_run_is_incomplete(self):
        subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True)
        run = subprocess.run

        def interrupt(args, **kwargs):
            if args[:2] == ["cargo", "test"]:
                return subprocess.CompletedProcess(args, 101, b"", b"cannot start test runner")
            return run(args, **kwargs)

        error = self.invoke(interrupt, 2, "check")
        self.assertIn("cannot start test runner", error)
        self.assertNotIn("test failed in crate", error)

    def test_unknown_layer_stops_before_build(self):
        table = self.layers.read_text(encoding="utf-8")
        self.layers.write_text(table.replace("| dev |", "| unknown |"), encoding="utf-8")
        self.assertIn("layer", self.check(2))

    def test_all_members_pass(self):
        self.assertIn("Checked 4", self.check(0))


if __name__ == "__main__":
    unittest.main()
