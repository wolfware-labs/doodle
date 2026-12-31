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
URL = "https://github.com/wolfware-labs/artic.git"
PINS = ("artic-core", "artic-test")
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
        self.toml.write_text(manifest(OLD, "0.1.0"))
        self.lock = Path("Cargo.lock")
        self.lock.write_text(self.lock_text(OLD, "0.1.0"))
        self.layers = Path("docs/architecture.md")
        self.layers.parent.mkdir()
        rows = "".join(f"| {layer} | `{name}` | Test | |\n" for name, layer in MEMBERS.items())
        self.layers.write_text(
            "| Layer | Crate | Holds | Must not know |\n|---|---|---|---|\n" + rows
        )
        self.history = {OLD: "ahead", NEW: "identical"}
        self.problem = None

    def package(self, directory):
        (directory / "src").mkdir(parents=True)
        (directory / "src/lib.rs").write_text("")
        (directory / "Cargo.toml").write_text(
            f'[package]\nname = "{directory.name}"\nversion = "0.1.0"\nedition = "2024"\n'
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
            endpoint = args[4]
            prefix = "repos/wolfware-labs/artic/"
            if endpoint == f"{prefix}contents/Cargo.toml?ref={NEW}":
                output = '[workspace.package]\nversion = "0.2.0"\n'
            else:
                self.assertIn(endpoint, (f"{prefix}compare/{OLD}...{NEW}?per_page=1",
                                         f"{prefix}compare/{NEW}...main?per_page=1"))
                base = endpoint.split("/")[-1].split("...")[0]
                output = json.dumps({"status": self.history[base]})
        else:
            self.assertEqual(args[:2], ["cargo", "metadata"])
            if "--locked" not in args:
                self.assertEqual(self.toml.read_text(), manifest(NEW, "0.2.0"))
                self.lock.write_text(self.lock_text(NEW, "0.2.0"))
                if self.problem == "resolution":
                    return subprocess.CompletedProcess(args, 101, b"", b"could not resolve fixture")
            packages = tomllib.loads(self.lock.read_text())["package"]
            for package in packages:
                package["id"] = package["name"]
            extra = "other-2" if self.problem == "unrelated" and "--locked" not in args else "other-1"
            if self.problem == "mixed" and "--locked" not in args:
                packages[0]["source"] = f"git+{URL}?rev={OLD}#{OLD}"
            packages.extend([{"id": "member", "name": "member", "source": None},
                             {"id": extra, "name": "other", "source": "registry+fixture"}])
            nodes = [{"id": p["id"], "dependencies": []} for p in packages]
            nodes[-2]["dependencies"] = [*PINS, extra]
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
        self.assertEqual(self.toml.read_text(), manifest(NEW, "0.2.0"))
        self.assertEqual(self.lock.read_text(), self.lock_text(NEW, "0.2.0"))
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
        self.toml.write_text(self.toml.read_text().replace(OLD, NEW, 1))
        before = self.snapshot()
        self.assertIn("Artic", self.prepare(NEW, 2))
        self.assertEqual(before, self.snapshot())

    def test_wrong_repository_and_missing_entries_do_not_change_files(self):
        original = self.toml.read_text()
        for changed in [original.replace(URL, URL + ".other"),
                        original.split("[workspace.dependencies]")[0]]:
            self.toml.write_text(changed)
            before = self.snapshot()
            self.assertIn("Artic", self.prepare(NEW, 2))
            self.assertEqual(before, self.snapshot())

    def test_resolution_or_validation_failure_restores_both_files(self):
        for problem, reason in [("resolution", "could not resolve fixture"),
                                ("mixed", "Artic"), ("unrelated", "unrelated")]:
            with self.subTest(problem=problem):
                before = self.snapshot()
                self.problem = problem
                self.assertIn(reason, self.prepare(NEW, 2))
                self.assertEqual({p: data for p, (data, _) in before.items()},
                                 {p: data for p, (data, _) in self.snapshot().items()})

    def check(self, code=1):
        self.assertTrue(SCRIPT.is_file(), "missing check command for the workspace")
        subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True)
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(SCRIPT), "check"],
            capture_output=True, text=True, env={**os.environ, "ARTIC_UPDATE_GOLDENS": "1"},
        )
        self.assertEqual(result.returncode, code, result.stderr)
        return result.stdout + result.stderr

    def test_lowest_layer_then_name_wins(self):
        for name in ("doodle-theme", "doodle-controls", "doodle-core"):
            Path(f"crates/{name}/src/lib.rs").write_text(f'compile_error!("broken {name}");')
        error = self.check()
        self.assertIn("build failed in crate doodle-core", error)
        self.assertIn("broken doodle-core", error)
        self.assertNotIn("broken doodle-controls", error)
        Path("crates/doodle-core/src/lib.rs").write_text("")
        self.assertIn("build failed in crate doodle-controls", self.check())

    def test_broken_dev_dependency_names_its_own_workspace_crate(self):
        with Path("crates/doodle-controls/Cargo.toml").open("a") as file:
            file.write('[dev-dependencies]\ndoodle-test = { path = "../doodle-test" }\n')
        Path("crates/doodle-test/src/lib.rs").write_text('compile_error!("dev failed");')
        self.assertIn("build failed in crate doodle-test", self.check())

    def test_external_failure_names_the_dependency_without_a_workspace_crate(self):
        self.package(Path("../outside"))
        Path("../outside/src/lib.rs").write_text('compile_error!("outside failed");')
        with Path("crates/doodle-core/Cargo.toml").open("a") as file:
            file.write('[dependencies]\noutside = { path = "../../../outside" }\n')
        error = self.check()
        self.assertIn("build failed in dependency outside", error)
        self.assertNotIn("crate doodle-core", error)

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
    panic!("different image");
}
""")
        error = self.check()
        self.assertIn("test failed in crate doodle-core", error)
        self.assertIn("different image", error)
        self.assertEqual(golden.read_bytes(), b"expected")

    def test_only_the_layer_table_can_assign_members(self):
        self.layers.write_text(self.layers.read_text().replace("| Layer | Crate |", "| Rank | Name |"))
        self.assertIn("layer", self.check(2))

    def test_diagnostic_is_one_short_plain_line(self):
        message = "@doodle ::error:: **broken** " + "界" * 900
        Path("crates/doodle-core/src/lib.rs").write_text(f'compile_error!("{message}");')
        error = self.check().strip()
        self.assertIn("broken", error)
        self.assertLessEqual(len(error.encode()), 2048)
        self.assertEqual(len(error.splitlines()), 1)
        for unsafe in ("@doodle", "::", "**broken**"):
            self.assertNotIn(unsafe, error)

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
        self.layers.write_text(self.layers.read_text().replace("| dev |", "| unknown |"))
        self.assertIn("layer", self.check(2))

    def test_all_members_pass(self):
        self.assertIn("Checked 4", self.check(0))


if __name__ == "__main__":
    unittest.main()
