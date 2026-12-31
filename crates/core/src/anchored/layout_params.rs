//! HACK: running Bevy's layout system without naming what it takes.
//!
//! # What this is for
//!
//! [`follow_anchors`](super::follow_anchors) runs
//! [`ui_layout_system`](bevy::ui::ui_layout_system) a second time in a frame,
//! which Bevy has no API for. To do that right it needs two things of the
//! system's parameters:
//!
//! - To hold them in a [`SystemState`](bevy::ecs::system::SystemState) of its
//!   own, so that the second pass sees only what changed since the first.
//! - To empty the [`RemovedComponents`] of children among them before the
//!   second pass. Those have a cursor for each `SystemState`, so this one would
//!   read again what Bevy's own pass read, and take the children that were
//!   replaced in this frame out of the layout.
//!
//! # Why the parameters aren't simply written out
//!
//! There is no one list of them. Bevy's experimental `ghost_nodes` feature
//! adds a parameter to the system, behind a `#[cfg]`, and a call that is right
//! with the feature doesn't compile without it, or the other way around.
//! bevy-react can't have a `#[cfg]` to match, as Cargo doesn't tell a crate
//! which features its dependencies are built with. Nor would a feature of our
//! own that turns on Bevy's help: features are merged over the whole build, so
//! any other crate in an app could turn on Bevy's without ours, and bevy-react
//! would no longer compile there.
//!
//! # How it works
//!
//! The compiler does know the list: it is the system's
//! [`SystemParamFunction::Param`](bevy::ecs::system::SystemParamFunction), a
//! tuple. What is generic over the system can hold and pass on that tuple, and
//! never says what is in it. Only the removals must be reached, and
//! [`LayoutParams`] does that by *where they are*: it is implemented for any
//! tuple of the shape that the system has with the feature, and of the one it
//! has without. The compiler picks the one that fits.
//!
//! # When Bevy is updated
//!
//! - If a parameter is added or taken away, or the removals move,
//!   `follow_anchors(ui_layout_system)` no longer compiles, with an error that
//!   `LayoutParams` isn't implemented. Change the shapes at the end of this
//!   file to those of the new signature.
//! - **What the compiler can't catch:** a parameter that now holds
//!   `RemovedComponents` where a shape here has any parameter at all. It would
//!   compile, and those removals would be read twice. So compare the signature
//!   with the shapes even if everything compiles.
//! - Run the tests with the feature as well:
//!   `cargo test -p bevy_react_core --lib --features ghost_nodes anchored`.
//!
//! This can go once Bevy can lay out again by itself, or once the system's
//! signature is the same whatever the features.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// What [`ui_layout_system`](bevy::ui::ui_layout_system) takes, whichever of
/// Bevy's features are on. A hack: see the [module](self) for why, and for
/// what to check when Bevy is updated. Not for any other system.
pub(super) trait LayoutParams: SystemParam {
    /// Marks this frame's removals as read, so that a pass with the same
    /// `SystemState` doesn't see them.
    fn skip_removals(params: Self::Item<'_, '_>);
}

type Removed<T> = RemovedComponents<'static, 'static, T>;

/// Implements [`LayoutParams`] for one shape of the tuple: any parameters, then
/// the removals, then any others. A parameter's name stands for its type and,
/// in the function, for its value.
macro_rules! layout_params {
    ($($before:ident)*; $($after:ident)*) => {
        impl<
            $($before: SystemParam,)*
            A: Component,
            B: Component,
            C: Component,
            $($after: SystemParam,)*
        > LayoutParams for (
            $($before,)*
            (Removed<A>, Removed<B>, Removed<C>),
            $($after,)*
        ) {
            #[expect(non_snake_case, reason = "values are named after their types")]
            fn skip_removals(params: Self::Item<'_, '_>) {
                let ($($before,)* (mut a, mut b, mut c), $($after,)*) = params;
                a.clear();
                b.clear();
                c.clear();
                drop(($($before,)* $($after,)*));
            }
        }
    };
}

// Before the removals: the surface, the roots, the fixed nodes, the children,
// the nodes, the added nodes, the added fixed nodes, the computed nodes, the
// texts and the fonts. After them: the rem size.
layout_params!(P0 P1 P2 P3 P4 P5 P6 P7 P8 P9; P11);
// With `ghost_nodes`, the ghosts too. The ghosts removed in this frame are
// among those, and aren't skipped: the second pass then gives their parents
// the children that they have already, which changes nothing.
layout_params!(P0 P1 P2 P3 P4 P5 P6 P7 P8 P9; P11 P12);
