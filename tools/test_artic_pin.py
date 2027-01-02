import contextlib
import io
import json
import os
from pathlib import Path
import re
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
ARTIC = ("artic-core", "artic-layout", "artic-test")
CREDENTIALS = (
    "GH_TOKEN", "GITHUB_TOKEN", "GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN",
    "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_RUNTIME_TOKEN",
)
MEMBERS = ("doodle-controls", "doodle-core", "doodle-test", "doodle-theme")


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
        # Every test starts without the caller's Cargo, Git and Rust settings. Rustup needs these two to find the toolchain.
        env = {key: value for key, value in os.environ.items()
               if not key.startswith(("CARGO", "GIT_", "RUST")) or key in ("RUSTUP_HOME", "RUSTUP_TOOLCHAIN")}
        env.update(CARGO_HOME=str(Path(folder) / "home"), CARGO_TARGET_DIR=str(Path(folder) / "build"),
                   CARGO_NET_OFFLINE="true", CARGO_BUILD_JOBS="1")
        self.enterContext(patch.dict(os.environ, env, clear=True))
        for name in MEMBERS:
            self.package(Path("crates") / name)
            if name != "doodle-core":
                self.append(name, '[dependencies]\ndoodle-core = { path = "../doodle-core" }\n')
        self.toml = Path("Cargo.toml")
        self.toml.write_text(manifest(OLD, "0.1.0"), encoding="utf-8")
        self.lock = Path("Cargo.lock")
        self.lock.write_text(self.lock_text(OLD, "0.1.0"), encoding="utf-8")
        self.history = {OLD: "ahead", NEW: "identical"}
        self.problem = None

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
            f'source = "git+{URL}?rev={revision}#{revision}"\n' for name in ARTIC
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
            if args[:2] == ["cargo", "update"]:
                self.assertEqual(args[2:], [f"git+{URL}?rev={OLD}#{name}@0.1.0" for name in ARTIC])
                self.assertEqual(self.toml.read_text(encoding="utf-8"), manifest(NEW, "0.2.0"))
                self.lock.write_text(self.lock_text(NEW, "0.2.0"), encoding="utf-8")
                if self.problem == "resolution":
                    return subprocess.CompletedProcess(args, 101, b"", b"note: earlier line\nerror: could not resolve fixture\n")
                return subprocess.CompletedProcess(args, 0, b"", b"")
            self.assertEqual(args[:2], ["cargo", "metadata"])
            self.assertIn("--locked", args)
            updated = NEW in self.lock.read_text(encoding="utf-8")
            if self.problem == "metadata" and updated:
                return subprocess.CompletedProcess(args, 101, b"", b"error: lock file needs an update\n")
            packages = tomllib.loads(self.lock.read_text(encoding="utf-8"))["package"]
            for package in packages:
                package["id"] = f"{package['source'].split('#')[0]}#{package['name']}@{package['version']}"
            if self.problem == "mixed" and updated:
                packages[0]["source"] = f"git+{URL}?rev={OLD}#{OLD}"
            if self.problem == "version" and updated:
                packages[0]["version"] = "0.1.0"
            output = json.dumps({"version": 1, "workspace_root": str(self.root), "packages": packages})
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

    def test_resolution_or_validation_failure_restores_both_files(self):
        for problem, reason in [
            ("resolution", "resolution failed: note: earlier line\nerror: could not resolve fixture\n"),
            ("metadata", "resolution failed: error: lock file needs an update\n"),
            ("mixed", "unexpected Artic source or version for artic-core"),
            ("version", "unexpected Artic source or version for artic-core"),
            ("github", "gh: Not [31mFound (HTTP 404)"),
        ]:
            with self.subTest(problem=problem):
                before = self.snapshot()
                self.problem = problem
                self.assertIn(reason, self.prepare(NEW, 2))
                self.assertEqual({p: data for p, (data, _) in before.items()},
                                 {p: data for p, (data, _) in self.snapshot().items()})

    def release(self, name, version, **needs):
        folder = self.root.parent / "crates-io" / f"{name}-{version}"
        self.package(folder)
        dependencies = "".join(f'{need} = "{wanted}"\n' for need, wanted in needs.items())
        (folder / "Cargo.toml").write_text(
            f'[package]\nname = "{name}"\nversion = "{version}"\nedition = "2024"\n[dependencies]\n{dependencies}', encoding="utf-8")
        (folder / ".cargo-checksum.json").write_text('{"files": {}}', encoding="utf-8")

    def release_newer_versions(self):
        self.release("shared", "1.1.0", extra="1")
        self.release("user", "1.1.0", shared="1.1")

    def commit_artic(self, version, dependencies):
        artic = self.root.parent / "artic"
        layout = f'artic-layout = {{ path = "../artic-layout", version = "{version}" }}'
        for name in ARTIC:
            (artic / name / "src").mkdir(parents=True, exist_ok=True)
            (artic / name / "src/lib.rs").write_text("", encoding="utf-8")
            (artic / name / "Cargo.toml").write_text(
                f'[package]\nname = "{name}"\nversion = "{version}"\nedition = "2024"\n[dependencies]\n'
                f'{dependencies if name == "artic-layout" else layout}\n', encoding="utf-8")
        return self.commit(artic)

    def commit(self, folder):
        for args in (["init", "-q"], ["add", "."], ["commit", "-qm", "fixture"]):
            subprocess.run(["git", *args], cwd=folder, check=True)
        return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=folder).decode().strip()

    def prepare_with_cargo(self, code, before, after, newest=False):
        """Move Artic with real Cargo and Git. `before` and `after` are Artic's dependencies. Doodle uses `user`.

        Nothing leaves the machine: Git reads Artic's address from a local repository and may use no other protocol.
        Cargo reads crates.io from a folder.
        """
        home = self.root.parent
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(home / "key")], check=True)
        (home / "gitconfig").write_text(
            f'[user]\nname = fixture\nemail = fixture@example.com\nsigningKey = "{(home / "key.pub").as_posix()}"\n'
            '[gpg]\nformat = ssh\n[commit]\ngpgSign = true\n'
            f'[url "{(home / "artic").as_uri()}"]\ninsteadOf = {URL}\n', encoding="utf-8")
        self.enterContext(patch.dict(os.environ, GIT_CONFIG_GLOBAL=str(home / "gitconfig"), GIT_CONFIG_NOSYSTEM="1", GIT_ALLOW_PROTOCOL="file",
                                     CARGO_NET_GIT_FETCH_WITH_CLI="true", CARGO_NET_OFFLINE="false"))
        Path(".cargo").mkdir()
        Path(".cargo/config.toml").write_text(
            f'[source.crates-io]\nreplace-with = "folder"\n[source.folder]\ndirectory = "{(home / "crates-io").as_posix()}"\n',
            encoding="utf-8")
        self.append("doodle-core", '[dependencies]\nartic-core.workspace = true\nartic-test.workspace = true\nuser = "1"\n')
        self.release("leaf", "1.0.0")
        self.release("extra", "1.0.0")
        self.release("shared", "1.0.0", leaf="1")
        self.release("user", "1.0.0", shared="1")
        self.package(home / "forked")
        self.commit(home / "forked")
        old, new = self.commit_artic("0.1.0", before), self.commit_artic("0.2.0", after)
        self.toml.write_text(manifest(old, "0.1.0"), encoding="utf-8")
        if newest:
            self.release_newer_versions()
        subprocess.run(["cargo", "generate-lockfile"], check=True)
        if not newest:
            self.release_newer_versions()
        files, run = self.snapshot(), subprocess.run

        def forge(args, **kwargs):
            if args[0] != "gh":
                return run(args, **kwargs)
            return self.response([arg.replace(old, OLD).replace(new, NEW) for arg in args])

        report = self.invoke(forge, code, "prepare", new)
        if code:
            self.assertEqual({p: data for p, (data, _) in files.items()},
                             {p: data for p, (data, _) in self.snapshot().items()})
            return report
        self.assertEqual(self.toml.read_text(encoding="utf-8"), manifest(new, "0.2.0"))
        title, *changes = report.splitlines()
        self.assertEqual(title, f"Artic {old} -> {new} (version 0.2.0)")
        return changes

    def test_cargo_moves_a_shared_package_that_artic_needs_newer(self):
        self.assertEqual(self.prepare_with_cargo(0, 'shared = "1"', 'shared = "1.1"'), [
            "Added package: extra 1.0.0",
            "Removed package: leaf 1.0.0",
            "Changed package: shared 1.0.0 -> 1.1.0",
        ])

    def test_cargo_moves_a_package_that_artic_stopped_using(self):
        changes = self.prepare_with_cargo(0, 'shared = "1"\nuser = "1"', 'shared = "=1.0.0"', newest=True)
        self.assertEqual(changes, [
            "Removed package: extra 1.0.0",
            "Added package: leaf 1.0.0",
            "Changed package: shared 1.1.0 -> 1.0.0",
            "Changed package: user 1.1.0 -> 1.0.0",
        ])

    def test_changes_to_packages_only_artic_uses_are_listed(self):
        for version in ("0.1.0", "1.0.0", "1.1.0", "2.0.0", "2.1.0"):
            self.release("pair", version)
        self.release("forked", "0.1.0")
        self.release("fresh", "1.0.0")
        self.release("gone", "1.0.0")
        forked = self.root.parent / "forked"
        pairs = 'pair = "0.1"\none = {{ package = "pair", version = "{}" }}\ntwo = {{ package = "pair", version = "{}" }}\n'
        changes = self.prepare_with_cargo(
            0,
            pairs.format("=1.0.0", "=2.0.0") + 'forked = "0.1"\ngone = "1"',
            pairs.format("1.1", "2.1") + f'forked = {{ git = "{forked.as_uri()}" }}\nfresh = "1"',
        )
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=forked).decode().strip()
        self.assertEqual(changes, [
            f"Changed package: forked 0.1.0 -> 0.1.0 (git+{forked.as_uri()}#{revision})",
            "Added package: fresh 1.0.0",
            "Removed package: gone 1.0.0",
            "Changed package: pair 1.0.0, 2.0.0 -> 1.1.0, 2.1.0",
        ])

    def test_cargo_keeps_versions_that_still_fit(self):
        self.assertEqual(self.prepare_with_cargo(0, 'shared = "1"\nuser = "1"', 'shared = "1"'), ["No other package changed."])

    def test_cargo_refuses_to_move_a_package_only_doodle_used(self):
        self.assertIn("(locked to 1.0.0)", self.prepare_with_cargo(2, "", 'shared = "1.1"'))

    def pin_files(self):
        return self.toml.read_bytes(), self.lock.read_bytes()

    def prepare_steps(self, code, stop=None, error=None):
        """Run `prepare`, raise `error` at the step `stop`, and return the steps that ran.

        A step is the start or the end of a call the script makes after a file changed and before the report.
        The profiler finds the calls, so a call added later is a step too. Only `print` is not: one call prints the report.
        """
        report = f"Artic {OLD} -> {NEW} (version 0.2.0)"
        before = self.pin_files()
        steps = []

        def profile(frame, event, arg):
            builtin = event.startswith("c_")
            caller = frame if builtin else frame.f_back
            if (arg is not print and caller and caller.f_code.co_filename == str(SCRIPT)
                    and self.pin_files() != before and report not in sys.stdout.getvalue().splitlines()):
                callee = arg.__name__ if builtin else frame.f_code.co_name
                steps.append(f"{caller.f_code.co_name}, line {caller.f_lineno}: {event} {callee}")
                if steps[-1] == stop:
                    raise error

        sys.setprofile(profile)
        try:
            self.assertIn("stopped" if error else report, self.prepare(NEW, code))
        finally:
            sys.setprofile(None)
        return steps

    def test_a_stop_at_any_step_restores_both_files(self):
        before = self.pin_files()
        steps = dict.fromkeys(self.prepare_steps(0))
        self.assertTrue(steps)
        for step in steps:
            for error, outcome in [(OSError("stopped"), contextlib.nullcontext()),
                                   (KeyboardInterrupt(), self.assertRaises(KeyboardInterrupt))]:
                with self.subTest(step=step, error=type(error).__name__):
                    self.toml.write_bytes(before[0])
                    self.lock.write_bytes(before[1])
                    with outcome:
                        self.prepare_steps(2, step, error)
                    self.assertEqual(self.pin_files(), before)

    def check(self, code=1):
        self.assertTrue(SCRIPT.is_file(), "missing check command for the workspace")
        subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True)
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(SCRIPT), "check"],
            capture_output=True, text=True, encoding="utf-8",
            env={**os.environ, "ARTIC_UPDATE_GOLDENS": "1", "CARGO_TERM_COLOR": "always",
                 "CARGO_BUILD_WARNINGS": "allow",
                 **dict.fromkeys(CREDENTIALS, "dummy")},
        )
        self.assertEqual(result.returncode, code, result.stderr)
        return result.stdout + result.stderr

    def append(self, name, text):
        with Path(f"crates/{name}/Cargo.toml").open("a", encoding="utf-8") as file:
            file.write(text)

    def fail_tests(self, *names):
        for name in names:
            Path(f"crates/{name}/src/lib.rs").write_text(f'#[test] fn fails() {{ panic!("broken {name}"); }}', encoding="utf-8")

    @contextlib.contextmanager
    def started_with(self, **settings):
        """Set up a second test case as if the caller had these settings."""
        case = PinTests()
        with patch.dict(os.environ, settings):
            try:
                case.setUp()
                yield case
            finally:
                case.doCleanups()

    def test_caller_settings_do_not_change_a_report(self):
        home = self.root.parent / "caller"
        home.mkdir()
        (home / "config.toml").write_text('[env]\nRUST_BACKTRACE = "full"\n', encoding="utf-8")
        reports = []
        for settings in ({}, dict(RUST_BACKTRACE="full", RUST_TEST_NOCAPTURE="1", CARGO_LOG="debug", CARGO_HOME=str(home))):
            with self.started_with(**settings) as case:
                case.fail_tests("doodle-core")
                text = case.check().replace(str(case.root.parent), "")
                reports.append(re.sub(r"\(\d+\) panicked|finished in [0-9.]+s", "", text))
        self.assertIn("broken doodle-core", reports[0])
        self.assertEqual(reports[1], reports[0])

    def test_only_the_toolchain_settings_of_the_caller_are_kept(self):
        kept = {"PATH": "caller path", "RUSTUP_HOME": "caller home", "RUSTUP_TOOLCHAIN": "caller toolchain"}
        dropped = dict.fromkeys(("CARGO", "CARGO_BUILD_TARGET", "GIT_DIR", "RUSTC", "RUSTFLAGS", "RUSTUP_LOG"), "caller")
        with self.started_with(**kept, **dropped):
            self.assertEqual({key: os.environ.get(key) for key in kept}, kept)
            self.assertEqual(os.environ.keys() & dropped, set())

    def test_dependencies_come_first_then_names(self):
        self.fail_tests("doodle-controls", "doodle-core")
        Path("crates/doodle-theme/src/lib.rs").write_text('compile_error!("broken doodle-theme");', encoding="utf-8")
        error = self.check()
        self.assertIn("test failed in crate doodle-core", error)
        self.assertIn("broken doodle-core", error)
        self.assertNotIn("broken doodle-controls", error)
        Path("crates/doodle-core/src/lib.rs").write_text("", encoding="utf-8")
        self.assertIn("test failed in crate doodle-controls", self.check())

    def test_dev_dependency_comes_before_its_user(self):
        self.append("doodle-controls", '[dev-dependencies]\ndoodle-theme = { path = "../doodle-theme" }\n')
        self.fail_tests("doodle-controls", "doodle-theme")
        self.assertIn("test failed in crate doodle-theme", self.check())

    def test_dev_dependency_that_closes_a_cycle_is_not_counted(self):
        self.append("doodle-core", '[dev-dependencies]\ndoodle-test = { path = "../doodle-test" }\n')
        self.fail_tests("doodle-core", "doodle-test")
        self.assertIn("test failed in crate doodle-core", self.check())

    def test_broken_dev_dependency_names_its_own_workspace_crate(self):
        self.append("doodle-core", '[dev-dependencies]\ndoodle-test = { path = "../doodle-test" }\n')
        Path("crates/doodle-test/src/lib.rs").write_text('compile_error!("dev failed");', encoding="utf-8")
        self.assertIn("build failed in crate doodle-test", self.check())

    def outside_dependency(self):
        outside = Path("../outside")
        self.package(outside)
        self.append("doodle-core", '[dependencies]\noutside = { path = "../../../outside" }\n')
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
        self.assertTrue(error.startswith(f"build failed in {owner}:"), error)
        self.assertIn("fixture build script failed", error)
        self.assertNotIn("Compiling", error)

    def test_member_build_script_failure_names_the_crate(self):
        self.check_build_script_failure(Path("crates/doodle-core"), "crate doodle-core")

    def test_external_build_script_failure_names_the_dependency(self):
        self.check_build_script_failure(self.outside_dependency(), "dependency outside")

    def test_all_output_of_every_failed_command_is_shown(self):
        subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True)
        run = subprocess.run
        graph = json.loads(run(["cargo", "metadata", "--format-version", "1", "--no-deps"], check=True, capture_output=True).stdout)
        ids = {package["name"]: package["id"] for package in graph["packages"]}
        events = "".join(json.dumps({
            "reason": "compiler-message", "package_id": ids[name],
            "message": {"level": level, "message": message, "rendered": rendered},
        }) + "\n" for name, level, message, rendered in [
            ("doodle-core", "warning", "unused", "warning: unused\n"),
            ("doodle-theme", "error", "short", "error: theme\n"),
            ("doodle-controls", "error", "error: controls\n", None),
        ])
        script = "error: failed to run custom build command for `outside v0.1.0`"
        output = f"first line \ufffd\nerror: one\n{script}\n  --- stdout\n  cause\n  --- stderr\nfailures:\nerror: two\nlast line"
        rerun = output + "\nerror: test failed, to rerun pass `--lib`"
        doctest = output + "\nerror: doctest failed, to rerun pass `--doc`"
        for command, stdout, text, code, title in [
            ("metadata", "", output, 2, "Artic update incomplete: resolution failed: "),
            ("build", "", output.replace(script, "no name"), 2, "Artic update incomplete: build incomplete: "),
            ("build", "", output, 1, "build failed in dependency outside: "),
            ("build", events, output, 1, "build failed in crate doodle-theme: error: theme\nerror: controls\n"),
            ("test", "", output, 2, "Artic update incomplete: test run incomplete: "),
            ("test", "", rerun, 1, "test failed in crate doodle-core: "),
            ("test", "", doctest, 1, "test failed in crate doodle-core: "),
        ]:
            def fail(args, **kwargs):
                if args[:2] != ["cargo", command]:
                    return run(args, **kwargs)
                merged = kwargs.get("stderr") == subprocess.STDOUT
                data = text.encode().replace("\ufffd".encode(), b"\xff")
                return subprocess.CompletedProcess(args, 101, data if merged else stdout.encode(), None if merged else data)

            with self.subTest(command=command, title=title, last=text.splitlines()[-1]):
                self.assertEqual(self.invoke(fail, code, "check"), f"{title}{text}\n")

    def test_check_refuses_a_stale_lockfile_and_keeps_it(self):
        before = self.snapshot()
        self.assertIn("resolution failed", self.invoke(subprocess.run, 2, "check"))
        self.assertEqual(before, self.snapshot())

    def test_check_refuses_unexpected_metadata_and_a_missing_cargo(self):
        graph = {"version": 1, "workspace_root": str(self.root), "workspace_members": [],
                 "packages": [], "resolve": {"nodes": []}}
        for change, code, text in [
            ({}, 0, "Checked 0 workspace members."),
            ({"version": 2}, 2, "Artic update incomplete: unexpected Cargo workspace"),
            ({"workspace_root": str(self.root.parent)}, 2, "Artic update incomplete: unexpected Cargo workspace"),
            ({"resolve": None}, 2, "Artic update incomplete: "),
        ]:
            def run(args, **kwargs):
                return subprocess.CompletedProcess(args, 0, json.dumps({**graph, **change}).encode(), b"")

            with self.subTest(change=change):
                self.assertIn(text, self.invoke(run, code, "check"))
        self.assertIn("Artic update incomplete: no cargo", self.invoke(FileNotFoundError("no cargo"), 2, "check"))

    def test_malformed_branch_tip_is_refused_before_writing(self):
        before = self.snapshot()
        with patch.dict(globals(), TIP="main"):
            self.assertIn("invalid revision for Artic main", self.prepare(NEW, 2))
        self.assertEqual(before, self.snapshot())

    def check_cause(self, file, text, *causes):
        core = Path("crates/doodle-core")
        (core / file).parent.mkdir(exist_ok=True)
        (core / file).write_text(text, encoding="utf-8")
        error = self.check()
        kind = "build" if file == "build.rs" else "test"
        self.assertTrue(error.startswith(f"{kind} failed in crate doodle-core:"), error)
        for cause in causes:
            self.assertIn(cause, error)

    def test_cause_in_an_error_line_of_a_script_that_succeeds(self):
        self.check_cause("build.rs", 'fn main() { println!("cargo::error=ROOT CAUSE"); }', "ROOT CAUSE")

    def test_cause_in_an_error_line_of_a_script_that_fails(self):
        self.check_cause("build.rs", 'fn main() { println!("cargo::error=ROOT CAUSE"); eprintln!("note"); std::process::exit(1); }',
                         "error: doodle-core@0.1.0: ROOT CAUSE")

    def test_cause_on_the_stdout_of_a_script(self):
        self.check_cause("build.rs", 'fn main() { println!("ROOT CAUSE"); eprintln!("note"); std::process::exit(1); }', "ROOT CAUSE", "note")

    def test_cause_after_long_stderr_of_a_script(self):
        self.check_cause("build.rs", 'fn main() { for i in 0..600 { eprintln!("log line {i}"); } panic!("ROOT CAUSE"); }', "ROOT CAUSE", "bytes left out")

    def test_cause_before_long_stdout_of_a_script(self):
        self.check_cause("build.rs", """
fn main() {
    println!("cargo::error=ROOT CAUSE");
    for i in 0..400 {
        println!("cargo::rerun-if-changed=src/{i}");
    }
    eprintln!("note");
    std::process::exit(1);
}
""", "error: doodle-core@0.1.0: ROOT CAUSE", "bytes left out")

    def test_cause_of_an_abort_among_passing_tests(self):
        many = "".join(f"#[test] fn passes_{i}() {{}}\n" for i in range(200))
        self.check_cause("src/lib.rs", many + r"""
#[test]
fn z() {
    use std::io::Write;
    std::io::stderr().write_all(b"driver lost: ROOT CAUSE\n").unwrap();
    std::process::abort();
}
""", "driver lost: ROOT CAUSE")

    def test_cause_of_a_stack_overflow(self):
        self.check_cause("src/lib.rs", """
#[test]
fn z() {
    fn f(n: u64) -> u64 {
        if n == 0 { 0 } else { f(n + 1) + std::hint::black_box(n) }
    }
    f(1);
}
""", "overflowed its stack")

    def test_first_and_last_of_fifty_failures(self):
        pictures = "".join(f'#[test] fn picture_{i}() {{ panic!("picture {i} differs in 812 pixels"); }}\n' for i in range(10, 60))
        with patch.dict(os.environ, RUST_TEST_THREADS="1"):
            self.check_cause("src/lib.rs", pictures, "picture 10 differs", "picture 59 differs", "bytes left out")

    def check_custom_runner(self, macro):
        self.append("doodle-core", '[[test]]\nname = "pictures"\nharness = false\n')
        self.check_cause("tests/pictures.rs", "fn main() { " + macro + '!("picture lamp differs in 812 pixels"); std::process::exit(1); }',
                         "picture lamp differs in 812 pixels")

    def test_stderr_of_a_custom_test_runner(self):
        self.check_custom_runner("eprintln")

    def test_stdout_of_a_custom_test_runner(self):
        self.check_custom_runner("println")

    def test_verbose_cargo_config_is_accepted(self):
        Path(".cargo").mkdir()
        Path(".cargo/config.toml").write_text("[term]\nverbose = true\n", encoding="utf-8")
        self.fail_tests("doodle-core")
        self.assertIn("test failed in crate doodle-core", self.check())

    def test_verbose_cargo_variable_is_accepted(self):
        self.fail_tests("doodle-core")
        with patch.dict(os.environ, CARGO_TERM_VERBOSE="true"):
            self.assertIn("test failed in crate doodle-core", self.check())

    def test_progress_bar_is_turned_off(self):
        Path(".cargo").mkdir()
        Path(".cargo/config.toml").write_text('[term]\nprogress = { when = "always", width = 80 }\n', encoding="utf-8")
        self.check_build_script_failure(Path("crates/doodle-core"), "crate doodle-core")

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
        Path(".cargo").mkdir()
        Path(".cargo/config.toml").write_text('[env]\nARTIC_UPDATE_GOLDENS = "1"\nARTIC_REQUIRE_GPU = "0"\n', encoding="utf-8")
        Path("crates/doodle-core/src/lib.rs").write_text("""
#[test]
fn image() {
    if std::env::var("ARTIC_UPDATE_GOLDENS").as_deref() == Ok("1") {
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

    def test_diagnostic_preserves_terminal_text_and_limits_bytes(self):
        script = runpy.run_path(str(SCRIPT))
        diagnostic, limit = script["diagnostic"], script["LIMIT"]
        self.assertEqual(limit, 8192)
        self.assertEqual(diagnostic("a\x1b[31m `b` **c** @d x::y\r\n\tf\u202e\n"), "a[31m `b` **c** @d x::y\n    f")
        self.assertEqual(diagnostic("x" * limit), "x" * limit)
        for text in ("start" + "x" * 9000 + "end", "start" + "界" * limit + "end"):
            cut = diagnostic(text)
            self.assertLessEqual(len(cut.encode()), limit)
            first, marker, last = cut.split("\n")
            self.assertTrue(text.startswith(first) and text.endswith(last), cut)
            left_out = len(text.encode()) - len(first.encode()) - len(last.encode())
            self.assertEqual(marker, f"[... {left_out} bytes left out ...]")
            self.assertGreater(min(len(first.encode()), len(last.encode())), limit // 2 - 30)

    def test_interrupted_test_run_is_incomplete(self):
        subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True)
        run = subprocess.run

        def interrupt(args, **kwargs):
            if args[:2] == ["cargo", "test"]:
                return subprocess.CompletedProcess(args, 101, b"cannot start test runner")
            return run(args, **kwargs)

        error = self.invoke(interrupt, 2, "check")
        self.assertIn("cannot start test runner", error)
        self.assertNotIn("test failed in crate", error)

    def test_all_members_pass(self):
        self.assertIn("Checked 4", self.check(0))


if __name__ == "__main__":
    unittest.main()
