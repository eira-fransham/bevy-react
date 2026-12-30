//! What a drag is over: which elements with `onDragEnter`/`onDragLeave`
//! handlers ([`DropArea`]) each pointer's drag has under it. The drags
//! themselves are [`super::pointer`]'s, which sends the events in order with
//! its own.
//!
//! Picking is per event here: an element that hears nothing of drags lets
//! them through to the area behind it, whatever else it handles. Only
//! `focusPolicy: "block"` hides what is behind.

use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::picking::backend::HitData;
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::{Location, PointerId, PointerLocation};
use bevy::prelude::*;

use super::events::climb;
use super::picking::{Geometry, cursor_gone, device, event_pos, sample_pointer};
use crate::bridge::{DropArea, ReactNode};
use crate::ext::EventLocalPos;
use crate::layer::pick3d::Transform3dPointer;

/// Who hears an event, innermost first: the topmost hit that `hears` it,
/// itself or by an ancestor, and that one's ancestors that do too.
pub(crate) fn event_path(
    hits: &EntityHashMap<HitData>,
    parents: &Query<&ChildOf>,
    hears: impl Fn(Entity) -> bool,
) -> Vec<Entity> {
    let mut hits: Vec<_> = hits.iter().map(|(&hit, data)| (data.depth, hit)).collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let topmost = hits
        .into_iter()
        .find_map(|(_, hit)| climb(hit, parents, &hears));
    topmost
        .into_iter()
        .flat_map(|area| std::iter::once(area).chain(parents.iter_ancestors(area)))
        .filter(|&area| hears(area))
        .collect()
}

/// The areas under a drag, and where the pointer that found them is.
pub(super) struct Under {
    /// Innermost first.
    pub areas: Vec<Entity>,
    location: Option<Location>,
}

impl Under {
    /// Nothing: the drag is over, or has nowhere to be.
    pub(super) fn nothing() -> Self {
        Self {
            areas: Vec::new(),
            location: None,
        }
    }
}

/// What finding the areas under a drag takes.
#[derive(SystemParam)]
pub struct DropAreas<'w, 's> {
    // `Option`: an app without picking has no hover.
    hover_map: Option<Res<'w, HoverMap>>,
    windows: Query<'w, 's, &'static Window>,
    parents: Query<'w, 's, &'static ChildOf>,
    areas: Query<
        'w,
        's,
        (
            &'static ReactNode,
            &'static DropArea,
            Option<&'static EventLocalPos>,
            Geometry,
        ),
    >,
}

impl DropAreas<'_, '_> {
    /// The areas under the drag of `pointer`: those the pointers of its
    /// device hover. None while the cursor is outside the window.
    pub(super) fn under(
        &self,
        pointer: PointerId,
        pointers: &Query<(&PointerId, &PointerLocation)>,
        transform3d: Option<&Transform3dPointer>,
    ) -> Under {
        let device = device(pointer, transform3d);
        // The mouse can be dragging from a 3D-transformed layer to what is
        // around it, or back: what the remapped pointer hits is in front.
        let remapped = transform3d
            .map(|remapped| remapped.id)
            .filter(|_| device == PointerId::Mouse);
        for pointer in remapped.into_iter().chain([device]) {
            let location = sample_pointer(pointer, pointers, transform3d).map(|at| at.location);
            if pointer == PointerId::Mouse && cursor_gone(location.as_ref(), &self.windows) {
                continue;
            }
            let hits = self.hover_map.as_ref().and_then(|map| map.get(&pointer));
            let areas = hits.map_or_else(Vec::new, |hits| {
                event_path(hits, &self.parents, |entity| self.areas.contains(entity))
            });
            if !areas.is_empty() {
                return Under { areas, location };
            }
        }
        Under::nothing()
    }

    /// Tells the areas of `over` that aren't in `under` that the drag left
    /// them, innermost first, and then those it entered, outermost first.
    /// `last` is where the drag is, and `send` takes the event's kind and the
    /// position in the area. An area that is gone hears nothing.
    pub(super) fn cross(
        &self,
        over: &mut Vec<Entity>,
        under: Under,
        last: Option<&Location>,
        cameras: &Query<&Camera>,
        send: impl Fn(&ReactNode, &'static str, Vec2),
    ) {
        let tell = |area: Entity, kind, at: Option<&Location>, hears: fn(&DropArea) -> bool| {
            if let Ok((rnode, area, user, geometry)) = self.areas.get(area)
                && hears(area)
            {
                let pos = at.and_then(|at| event_pos(user, geometry, cameras, at));
                send(rnode, kind, pos.unwrap_or(Vec2::ZERO));
            }
        };
        for &area in over.iter().filter(|area| !under.areas.contains(area)) {
            tell(area, "dragLeave", last, |area| area.leave);
        }
        let entered = under.areas.iter().rev().filter(|area| !over.contains(area));
        for &area in entered {
            let at = under.location.as_ref().or(last);
            tell(area, "dragEnter", at, |area| area.enter);
        }
        *over = under.areas;
    }
}

#[cfg(test)]
mod tests;
