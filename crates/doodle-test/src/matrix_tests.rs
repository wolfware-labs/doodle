use crate::{Matrix, looks, run_settings, swatch::Swatch};
use artic_render::PhysicalSize;
use artic_render::testing::FirstColor;
use artic_test::golden::{Golden, Image};
use artic_vello::testing::with_renderer;
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Instant;
use std::{env, fs};

const SIZE: PhysicalSize = PhysicalSize::new(32, 24);
const SETTINGS: [&str; 16] = [
    "daylight.compact",
    "daylight.comfortable",
    "daylight.touch",
    "midnight.compact",
    "midnight.comfortable",
    "midnight.touch",
    "controlroom.compact",
    "controlroom.comfortable",
    "controlroom.touch",
    "soft.compact",
    "soft.comfortable",
    "soft.touch",
    "instrument.controlroom.touch",
    "friendly.soft.comfortable",
    "technical.midnight.compact",
    "classic.daylight.compact",
];

pub(crate) struct Scratch(pub(crate) PathBuf);

impl Scratch {
    pub(crate) fn new(case: &str) -> Self {
        assert_ne!(env::var("ARTIC_UPDATE_GOLDENS").as_deref(), Ok("1"));
        let pid = std::process::id();
        for attempt in 0..100 {
            let dir = env::temp_dir().join(format!("doodle-{case}-{pid}-{attempt}"));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create {}: {error}", dir.display()),
            }
        }
        panic!("no free scratch directory for {case} after 100 attempts");
    }

    fn path(&self, stem: &str) -> PathBuf {
        self.0.join(format!("{stem}.png"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn scratch_directories_do_not_reuse_a_previous_run() {
    let first = Scratch::new("repeat");
    let second = Scratch::new("repeat");
    assert_ne!(first.0, second.0);
    assert!(first.0.is_dir());
    assert!(second.0.is_dir());
}

fn solid(color: [u8; 4]) -> Image {
    let count = (SIZE.width * SIZE.height) as usize;
    Image::new(SIZE.width, SIZE.height, vec![color; count])
}

#[test]
fn each_setting_gets_a_fresh_tree_and_a_distinct_golden_in_order() {
    let dir = Scratch::new("names");
    let red = solid([255, 0, 0, 255]);
    let stems = SETTINGS.map(|setting| format!("swatch.{setting}"));
    for stem in &stems {
        let path = dir.path(stem);
        red.save(&path).unwrap();
        fs::write(path.with_extension("actual.png"), b"stale").unwrap();
        fs::write(path.with_extension("diff.png"), b"stale").unwrap();
    }

    let builds = Cell::new(0);
    let visits = Cell::new(0);
    run_settings(
        &mut FirstColor,
        "swatch",
        SIZE,
        &SETTINGS,
        |tree| {
            assert!(tree.is_empty());
            builds.set(builds.get() + 1);
            Swatch::with_children(tree).id()
        },
        |stem| {
            assert_eq!(stem, stems[visits.get()]);
            visits.set(visits.get() + 1);
            Golden::at(dir.path(stem))
        },
    )
    .unwrap();
    assert_eq!(builds.get(), stems.len());
    assert_eq!(visits.get(), stems.len());
    for stem in &stems {
        let path = dir.path(stem);
        assert!(!path.with_extension("actual.png").exists());
        assert!(!path.with_extension("diff.png").exists());
    }
}

#[test]
fn reports_both_mismatches_and_a_missing_golden() {
    let dir = Scratch::new("failures");
    let settings = &SETTINGS[12..15];
    let blue = solid([0, 0, 255, 255]);
    let paths = [dir.path("first"), dir.path("missing"), dir.path("last")];
    blue.save(&paths[0]).unwrap();
    blue.save(&paths[2]).unwrap();

    let next = Cell::new(0);
    let error = run_settings(
        &mut FirstColor,
        "swatch",
        SIZE,
        settings,
        Swatch::build,
        |_| {
            let index = next.get();
            next.set(index + 1);
            Golden::at(paths[index].as_path())
        },
    )
    .unwrap_err();
    for setting in settings {
        assert!(error.contains(&format!("swatch.{setting}")), "{error}");
    }
    for path in [&paths[0], &paths[2]] {
        let actual = Image::load(&path.with_extension("actual.png")).unwrap();
        assert_eq!(actual, solid([255, 0, 0, 255]));
        Image::load(&path.with_extension("diff.png")).expect("a readable difference image");
        assert_eq!(Image::load(path).unwrap(), blue);
    }
    assert!(!paths[1].exists());
    assert!(error.ends_with("Resolve the other failures before recording missing images. Recording rewrites every image in this test."), "{error}");
    assert!(!error.contains("ARTIC_UPDATE_GOLDENS"), "{error}");
}

#[test]
fn prints_the_recording_command_once_when_every_failure_is_missing() {
    let dir = Scratch::new("missing");
    let error = run_settings(
        &mut FirstColor,
        "swatch",
        SIZE,
        &["one", "two"],
        Swatch::build,
        |stem| Golden::at(dir.path(stem)),
    )
    .unwrap_err();
    let thread = std::thread::current();
    let name = thread.name().expect("a named test");
    let command = format!(
        "\nTo record, run the command below. If another test target of the package has a test with this name, add --test <target> or --lib after the package.\n\
         ARTIC_UPDATE_GOLDENS=1 cargo test --locked -p doodle-test -- {name} --exact"
    );
    assert_eq!(error.matches("ARTIC_UPDATE_GOLDENS").count(), 1, "{error}");
    assert!(error.ends_with(&command), "{error}");
    for stem in ["swatch.one", "swatch.two"] {
        let path = dir.path(stem);
        assert!(
            error.contains(&format!("{stem}: no golden at {}", path.display())),
            "{error}"
        );
        assert!(!path.exists());
    }
}

#[test]
fn a_panic_is_one_settings_failure() {
    let dir = Scratch::new("panic");
    let blue = solid([0, 0, 255, 255]);
    let settings = ["a", "b", "c"];
    for setting in settings {
        blue.save(&dir.path(&format!("swatch.{setting}"))).unwrap();
    }
    let builds = Cell::new(0);
    let error = run_settings(
        &mut FirstColor,
        "swatch",
        SIZE,
        &settings,
        |tree| {
            builds.set(builds.get() + 1);
            if builds.get() == 2 {
                panic!("second swatch failed to build");
            }
            Swatch::build(tree)
        },
        |stem| Golden::at(dir.path(stem)),
    )
    .unwrap_err();
    assert_eq!(builds.get(), 3);
    for setting in settings {
        assert!(error.contains(&format!("swatch.{setting}: ")), "{error}");
    }
    assert!(error.contains("second swatch failed to build"), "{error}");
    assert!(!error.contains("ARTIC_UPDATE_GOLDENS"), "{error}");
    assert!(!error.contains("before recording"), "{error}");
}

#[test]
#[ignore = "time the synthetic matrix in release mode with the approved swatch.png"]
fn time_swatch_matrix() {
    let dir = Scratch::new("timing");
    let source = artic_test::golden!("swatch").path();
    for setting in SETTINGS {
        fs::copy(&source, dir.path(&format!("swatch.{setting}"))).unwrap();
    }

    with_renderer(|renderer| {
        let count = Cell::new(0);
        let start = Instant::now();
        run_settings(renderer, "swatch", SIZE, &SETTINGS, Swatch::build, |stem| {
            count.set(count.get() + 1);
            Golden::at(dir.path(stem))
        })
        .unwrap();
        let elapsed = start.elapsed();
        let comparisons = count.get();
        assert_eq!(comparisons, SETTINGS.len());
        eprintln!(
            "swatch synthetic comparisons={comparisons} elapsed_ns={}",
            elapsed.as_nanos()
        );
    })
    .expect("timing requires a usable GPU adapter");
}

#[test]
fn both_matrices_use_one_unnamed_setting() {
    let dir = Scratch::new("unnamed");
    let path = dir.path("empty");
    solid([255, 0, 0, 255]).save(&path).unwrap();
    for matrix in [Matrix::Full, Matrix::One] {
        let calls = Cell::new(0);
        looks(
            &mut FirstColor,
            "empty",
            SIZE,
            matrix,
            Swatch::build,
            |stem| {
                assert_eq!(stem, "empty");
                calls.set(calls.get() + 1);
                Golden::at(&path)
            },
        )
        .unwrap();
        assert_eq!(calls.get(), 1);
    }
}

#[test]
fn size_mismatch_keeps_only_the_actual_image() {
    let dir = Scratch::new("size");
    let path = dir.path("larger");
    Image::new(1, 1, vec![[255, 0, 0, 255]])
        .save(&path)
        .unwrap();
    let error = looks(
        &mut FirstColor,
        "larger",
        SIZE,
        Matrix::One,
        Swatch::build,
        |_| Golden::at(&path),
    )
    .unwrap_err();
    assert!(error.contains("larger"), "{error}");
    assert!(path.with_extension("actual.png").is_file());
    assert!(!path.with_extension("diff.png").exists());
}

#[test]
fn unreadable_image_is_not_a_missing_golden() {
    let dir = Scratch::new("invalid");
    let path = dir.path("damaged");
    fs::write(&path, b"invalid png").unwrap();
    let error = looks(
        &mut FirstColor,
        "damaged",
        SIZE,
        Matrix::One,
        Swatch::build,
        |_| Golden::at(&path),
    )
    .unwrap_err();
    assert!(error.contains("damaged.png"), "{error}");
    assert!(!error.contains("ARTIC_UPDATE_GOLDENS"), "{error}");
}
