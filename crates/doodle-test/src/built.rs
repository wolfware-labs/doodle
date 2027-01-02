//! The owner of a control that a test, an image or a benchmark builds.

use artic_core::dispatcher::Dispatcher;
use artic_core::reactive::{Scope, flush_effects};
use artic_core::tree::{NodeId, UiTree};
use artic_element::{ElementTypes, TemplateLimits, apply_templates};
use artic_layout::LayoutManager;
use artic_platform::Pipeline;
use std::mem::take;
use std::thread::panicking;

/// A control's tree and what layout and drawing keep for it. An element can store any value in the
/// layout results, so they belong to the control too.
#[derive(Default)]
pub(crate) struct Parts {
    /// For layout without drawing. Frames use the one inside `pipeline`.
    pub(crate) layout: LayoutManager,
    pub(crate) pipeline: Pipeline,
    pub(crate) tree: UiTree,
}

/// A control and the scope that owns what it creates outside its tree, such as an effect. Its parts
/// can only be reached inside the scope, through [`run`](Self::run) and [`read`](Self::read). Never
/// move a part out, because it would then end outside the scope. The compiler cannot catch that.
///
/// Queued work runs in the scope that is active at that moment. So end a control before you build
/// another, and run the queue only through this type.
///
/// A part may still read a signal of the scope, so the parts end first, inside the scope. That
/// holds when code of the control panics too.
#[derive(Default)]
pub(crate) struct Built {
    parts: Parts,
    scope: BuildScope,
}

impl Built {
    /// Runs code of the control. What it creates meanwhile ends with the control.
    pub(crate) fn run<T>(&mut self, code: impl FnOnce(&mut Parts) -> T) -> T {
        self.scope.0.run(|| code(&mut self.parts))
    }

    /// Lends the parts for reading. This enters the scope too, because a shared tree is enough to
    /// draw an element.
    pub(crate) fn read<T>(&self, code: impl FnOnce(&Parts) -> T) -> T {
        self.scope.0.run(|| code(&self.parts))
    }

    pub(crate) fn build<N: Into<NodeId>>(
        &mut self,
        build: impl FnOnce(&mut UiTree) -> N,
    ) -> NodeId {
        self.run(|parts| build(&mut parts.tree).into())
    }

    /// Does the work that waits for a frame, in the order of Artic's runner: it drains pending work
    /// on both sides of the template pass.
    pub(crate) fn settle(&mut self, types: &ElementTypes, root: NodeId) {
        self.run(|parts| {
            drain();
            apply_templates(&mut parts.tree, types, root, TemplateLimits::default());
            drain();
        });
    }
}

/// What ends may still queue work, and queued work may still use what ends after it. So the queue
/// runs empty before the tree drops, before the scope ends and after it. What layout keeps goes
/// first, because the work it queues may use the tree.
impl Drop for Built {
    fn drop(&mut self) {
        self.run(|parts| {
            // If a step panics, the parts that are left still end here, inside the scope.
            let parts = take(parts);
            drop((parts.layout, parts.pipeline));
            finish();
            drop(parts.tree);
            finish();
        });
    }
}

struct BuildScope(Scope);

impl Default for BuildScope {
    fn default() -> Self {
        Self(Scope::new_root())
    }
}

impl Drop for BuildScope {
    fn drop(&mut self) {
        // Inside itself, so it also owns what its values create as they drop.
        self.0.run(|| self.0.dispose());
        finish();
    }
}

/// Runs the work a control left in the queue, unless its thread is panicking.
fn finish() {
    if !panicking() {
        drain();
    }
}

fn drain() {
    loop {
        Dispatcher::run_pending();
        flush_effects();
        if Dispatcher::is_idle() {
            break;
        }
    }
}
