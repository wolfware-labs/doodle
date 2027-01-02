# Doodle architecture

This is the planned layout. The table says what each crate will hold, and some of it is not written yet. The gallery named in the dependency rules is also planned.

| Layer | Crate | Holds | Must not know |
|---|---|---|---|
| 0 | `doodle-engine` | Logic with no user interface: scales, geometry, series, rows, masks, dates, colors | Artic, pixels, files, the clock |
| 1 | `doodle-core` | The [shared vocabulary](spec/01-vocabulary.md): property groups, density, theme-key declarations, control information | Any one control, any palette or look but the defaults |
| 2 | `doodle-theme` | The other palettes and looks, and the types that choose them | Any one control |
| 3 | `doodle-controls` | The controls, one module per category | The palettes and looks in `doodle-theme`, except in its own tests |
| 4 | `doodle-ui` (library name `doodle`) | Re-exports and the XAML address. No logic | |
| dev | `doodle-test` (unpublished) | Test tools that any control crate can use | |
| dev | `doodle-registration-fixture` (unpublished) | A control crate outside Doodle, for the registration tests | |

Daylight will be the default palette and Modern will be the default look. Both will live in `doodle-core`, so controls have defaults even when an app links no other palettes or looks.

## Dependency rules

- Normal, build and dev dependencies between numbered layers point to a lower layer.
- A crate may depend on itself only as a dev-dependency to enable features for its own tests.
- A numbered crate may use a dev crate only as a dev-dependency.
- Every dependency on `doodle-test` must be a dev-dependency.
- `doodle-test` cannot depend on `doodle-controls` or `doodle-ui`.
- `doodle-engine` cannot depend on Artic, directly or indirectly, even in tests. It cannot use `doodle-test`.
- `doodle-controls` may depend on `doodle-theme` only as a dev-dependency.
- Only the gallery and dev-dependencies may use `artic-launch`, `artic-winit` or `artic-vello`.

## Changing crates and dependencies

Add each new crate to the table when it joins the workspace. The test in `crates/doodle-test/tests/boundaries.rs` checks the table and the rules against Cargo's dependency graph. When you change a rule, change it here and in that test. Keep all Artic dependencies on the same Git revision in the root manifest. Member crates inherit them with `workspace = true`. Two revisions would give the workspace incompatible copies of types such as `Property`.
