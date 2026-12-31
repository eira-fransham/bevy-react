//! `anchorName`, `positionAnchor` and `positionArea` on [`Anchored`]: which
//! entity a name stands for.
//!
//! The style writers leave what an element's style says ([`AnchorName`],
//! [`PositionAnchor`]), and [`resolve_anchors`] looks the names up before
//! each layout.

use std::sync::Arc;

use bevy::app::PropagateSet;
use bevy::prelude::*;
use bevy::ui::experimental::UiChildren;
use bevy::ui::{ComputedUiTargetCamera, ui_layout_system};

use super::Anchored;
use crate::protocol::decode_warn;

/// A name of the author's own, which begins with `--` as in CSS.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DashedIdent(Arc<str>);

/// Warns of what is no such name, and drops it.
pub(crate) fn decode_dashed_ident(
    d: &mut dyn erased_serde::Deserializer<'_>,
) -> Result<Option<DashedIdent>, erased_serde::Error> {
    let Some(name) = erased_serde::deserialize::<Option<String>>(d)? else {
        return Ok(None);
    };
    if name.len() > 2 && name.starts_with("--") {
        return Ok(Some(DashedIdent(name.into())));
    }
    decode_warn(
        "anchorName",
        &name,
        &format!("invalid anchor name {name:?}: it must begin with \"--\""),
    );
    Ok(None)
}

/// The axes on which an element spans its anchor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PositionArea {
    #[default]
    None,
    X,
    Y,
    Both,
}

impl PositionArea {
    pub(crate) fn x(self) -> bool {
        matches!(self, Self::X | Self::Both)
    }

    pub(crate) fn y(self) -> bool {
        matches!(self, Self::Y | Self::Both)
    }
}

/// The element can be followed by this name.
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct AnchorName(pub DashedIdent);

/// The element follows the anchor of this name.
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct PositionAnchor {
    pub name: DashedIdent,
    pub area: PositionArea,
}

pub(super) fn add_names(app: &mut App) {
    app.add_systems(
        PostUpdate,
        resolve_anchors
            .run_if(any_with_component::<PositionAnchor>)
            .after(PropagateSet::<ComputedUiTargetCamera>::default())
            .before(ui_layout_system),
    );
}

/// Points each follower at the last element in the tree that has the name it
/// follows, among those that are shown by the same camera.
fn resolve_anchors(
    mut commands: Commands,
    followers: Query<(Entity, &PositionAnchor, Option<&Anchored>)>,
    names: Query<(Entity, &AnchorName)>,
    cameras: Query<&ComputedUiTargetCamera>,
    nodes: Query<&Node>,
    (parents, children, tree): (Query<&ChildOf>, Query<&Children>, UiChildren),
) {
    let shown = |entity| {
        // Past any ghost nodes, which have no `Node`.
        std::iter::successors(Some(entity), |&entity| tree.get_parent(entity)).all(|entity| {
            nodes
                .get(entity)
                .is_ok_and(|node| node.display != Display::None)
        })
    };
    let camera = |entity| cameras.get(entity).ok().map(ComputedUiTargetCamera::get);
    // The place in its parent of each element from the root to this one.
    let place = |entity| {
        let mut place: Vec<_> = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .map_while(|entity| {
                let siblings = children.get(parents.get(entity).ok()?.parent()).ok()?;
                siblings.iter().position(|sibling| sibling == entity)
            })
            .collect();
        place.reverse();
        place
    };
    for (entity, wanted, current) in &followers {
        let anchor = names
            .iter()
            .filter(|(anchor, name)| {
                name.0 == wanted.name && camera(*anchor) == camera(entity) && shown(*anchor)
            })
            .map(|(anchor, _)| anchor)
            .max_by_key(|anchor| place(*anchor));
        let anchored = Anchored {
            anchor,
            x: wanted.area.x(),
            y: wanted.area.y(),
        };
        if current != Some(&anchored) {
            commands.entity(entity).insert(anchored);
        }
    }
}

#[cfg(test)]
mod tests;
