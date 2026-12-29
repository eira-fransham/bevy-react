//! The Units page's "Root font size" control: React reads and sets Bevy's
//! [`RemSize`], the size every `rem` — and, on an element with no font, every
//! `em` — is a multiple of.

use bevy::prelude::*;
use bevy_react::prelude::*;

/// Sets the root font size, in logical px.
#[derive(Event, Reflect)]
struct SetRemSize(f32);

/// Register the resource and its event (shared by the live app and the
/// `--export-bindings` exporter).
pub fn register_bindings(app: &mut App) {
    app.register_react_resource::<RemSize>()
        .register_react_event::<SetRemSize>()
        .add_observer(set_rem_size);
}

fn set_rem_size(set: On<SetRemSize>, mut rem: ResMut<RemSize>) {
    // Compare first: a write lays the whole UI out again.
    rem.set_if_neq(RemSize(set.0.clamp(8.0, 48.0)));
}
