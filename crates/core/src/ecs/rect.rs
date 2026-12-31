//! Where an element was laid out, as `getBoundingClientRect()` gives it.

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};

use crate::bridge::JsBridge;
use crate::protocol::NodeId;

/// The box around the element `id`, in logical pixels, as it was last laid
/// out. `None` if it is gone or has no layout of its own, as a text's span.
pub(super) fn rect(world: &World, id: NodeId) -> Option<Rect> {
    let entity = *world.get_resource::<JsBridge>()?.nodes.get(&id)?;
    let entity = world.get_entity(entity).ok()?;
    let node = entity.get::<ComputedNode>()?;
    let transform = entity.get::<UiGlobalTransform>()?;
    // The corners furthest along each axis, whichever way it is turned.
    let matrix = transform.matrix2.abs();
    let size = matrix * node.size * node.inverse_scale_factor;
    let center = transform.translation * node.inverse_scale_factor;
    Some(Rect::from_center_size(center, size))
}
