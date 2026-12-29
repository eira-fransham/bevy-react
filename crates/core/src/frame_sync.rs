//! The place in the frame where React runs (see [`crate::ecs`]): once the
//! input collectors have run, and before `apply_js_ops` applies its commits.

use std::time::Duration;

use bevy::prelude::*;

/// The pause in `Update` in which React runs. Send
/// [`ReactEvents`](crate::ReactEvents) `.before` it for React's answer to show
/// in the same frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReactSyncSet;

/// How the last pause went, for diagnostics.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct ReactSyncStats {
    /// How long the last frame waited for React.
    pub waited: Duration,
    /// Frames in which React didn't start in time; its work waits for a later
    /// one.
    pub timeouts: u64,
}
