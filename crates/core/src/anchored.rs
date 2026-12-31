//! Nodes that span another node's extent, wherever that is in the tree.
//!
//! An [`Anchored`] node lines up with its anchor in the frame that the anchor
//! is laid out in: once Bevy has laid the UI out, [`follow_anchors`] turns
//! where the anchors are into insets, and if any of those changed, lays the
//! UI out again.
//!
//! Nothing here but [`names`] knows of names, styles or React.

mod layout_params;
pub(crate) mod names;

use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::system::{SystemParam, SystemParamFunction, SystemState};
use bevy::prelude::*;
use bevy::ui::experimental::UiChildren;
use bevy::ui::ui_surface::UiSurface;
use bevy::ui::{
    ComputedUiRenderTargetInfo, ComputedUiTargetCamera, IgnoreScroll, LayoutConfig, UiSystems,
    ui_layout_system,
};

use layout_params::LayoutParams;

/// Makes an absolute node span another's extent on the axes chosen, less its
/// own margins.
///
/// This writes both of the node's insets on those axes: automatic ones while
/// the anchor can't be followed, as when it is hidden or on another camera.
/// What follows can't itself be an anchor or hold one, nor hold another
/// follower, which rules out cycles.
///
/// The anchor's place is where it is laid out and scrolled to. Transforms
/// don't move it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Anchored {
    pub anchor: Option<Entity>,
    pub x: bool,
    pub y: bool,
}

/// Adds the pass to `PostUpdate`.
pub(crate) fn add_anchoring(app: &mut App) {
    app.add_systems(
        PostUpdate,
        follow_anchors(ui_layout_system)
            .run_if(any_with_component::<Anchored>)
            .after(ui_layout_system)
            .in_set(UiSystems::Layout)
            .before(crate::transition::layout::drive_layout_transitions),
    );
    names::add_names(app);
}

/// Bevy's layout pass has just run. It can't simply be run again: it takes
/// each text's measure as it reads it, so a second system, for which every
/// change of this frame is new, would find none and drop the text's size.
/// And one that reads this frame's removals would detach children that were
/// replaced in it. So the first fetch of `layout` here passes over all that.
///
/// `pass` is `ui_layout_system`, always. That this is generic over it is a
/// hack, which [`layout_params`] explains.
fn follow_anchors<Marker, Pass>(
    mut pass: Pass,
) -> impl FnMut(&mut World, &mut SystemState<Pass::Param>, &mut SystemState<Links>, Local<EntityHashSet>)
where
    Pass: SystemParamFunction<Marker, In = (), Out = ()>,
    Pass::Param: LayoutParams,
{
    move |world, layout, links, mut warned| {
        let Ok(params) = layout.get_mut(world) else {
            return;
        };
        <Pass::Param as LayoutParams>::skip_removals(params);

        if !links
            .get_mut(world)
            .is_ok_and(|mut links| links.follow(&mut warned))
        {
            return;
        }
        if let Ok(params) = layout.get_mut(world) {
            pass.run((), params);
        }
    }
}

/// How far past where an edge should be it is put, in physical pixels, for
/// nodes rounded to them. What is exactly between two pixels then always
/// rounds the same way, whatever error its place was computed with.
const NUDGE: f32 = 0.01;

/// What is known of a node from the first layout pass.
#[derive(SystemParam)]
#[expect(clippy::type_complexity, reason = "a query of what layout reads")]
struct Links<'w, 's> {
    surface: ResMut<'w, UiSurface>,
    followers: Query<'w, 's, (Entity, &'static Anchored)>,
    nodes: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static ComputedNode,
            &'static ComputedUiTargetCamera,
            &'static ComputedUiRenderTargetInfo,
            Option<&'static LayoutConfig>,
            Option<&'static IgnoreScroll>,
            Has<FixedNode>,
            Has<Anchored>,
        ),
    >,
    parents: Query<'w, 's, &'static ChildOf>,
    /// For the parent that layout sees, which is past any ghost nodes.
    tree: UiChildren<'w, 's>,
}

/// Where a node is in its window, in physical pixels and before transforms.
struct Place {
    at: Vec2,
    size: Vec2,
    rounded: bool,
}

/// What a node's insets are measured from: the inside of its parent's border,
/// or its window.
struct Frame {
    /// Where that begins, less how far it is scrolled.
    at: Vec2,
    /// Before it is rounded, as layout uses it.
    size: Vec2,
}

impl Links<'_, '_> {
    /// Writes the followers' insets. Whether any changed.
    fn follow(&mut self, warned: &mut EntityHashSet) -> bool {
        let followers: Vec<_> = self
            .followers
            .iter()
            .map(|(entity, anchored)| (entity, *anchored))
            .collect();
        warned.retain(|entity| self.followers.contains(*entity));
        let mut changed = false;
        for (entity, anchored) in followers {
            if !self.follows(entity) {
                continue;
            }
            let insets = self.insets(entity, anchored, warned);
            let Ok((mut node, ..)) = self.nodes.get_mut(entity) else {
                continue;
            };
            let (from, to) = insets.map_or((None, None), |(from, to)| (Some(from), Some(to)));
            let val = |inset: Option<Vec2>, axis: usize| {
                inset.map_or(Val::Auto, |inset| Val::Px(inset[axis]))
            };
            let mut wanted = UiRect {
                left: node.left,
                right: node.right,
                top: node.top,
                bottom: node.bottom,
            };
            if anchored.x {
                (wanted.left, wanted.right) = (val(from, 0), val(to, 0));
            }
            if anchored.y {
                (wanted.top, wanted.bottom) = (val(from, 1), val(to, 1));
            }
            if (node.left, node.right, node.top, node.bottom)
                != (wanted.left, wanted.right, wanted.top, wanted.bottom)
            {
                node.left = wanted.left;
                node.right = wanted.right;
                node.top = wanted.top;
                node.bottom = wanted.bottom;
                changed = true;
            }
        }
        changed
    }

    fn follows(&self, entity: Entity) -> bool {
        self.nodes.get(entity).is_ok_and(|(node, .., anchored)| {
            anchored && node.position_type == PositionType::Absolute
        })
    }

    /// The top left and bottom right insets, in logical pixels, or `None` if
    /// there is nothing to follow.
    fn insets(
        &mut self,
        entity: Entity,
        anchored: Anchored,
        warned: &mut EntityHashSet,
    ) -> Option<(Vec2, Vec2)> {
        let anchor = anchored.anchor?;
        let inside = |links: &Self, entity| {
            links
                .parents
                .iter_ancestors(entity)
                .any(|ancestor| links.follows(ancestor))
        };
        if inside(self, entity) || self.follows(anchor) || inside(self, anchor) {
            #[cfg(debug_assertions)]
            if warned.insert(entity) {
                tracing::warn!(
                    "{entity} doesn't follow its anchor {anchor}: what follows an anchor can't \
                     hold another follower, or be or hold an anchor"
                );
            }
            return None;
        }
        warned.remove(&entity);

        let camera = |entity| self.nodes.get(entity).ok().map(|node| node.2.get());
        if camera(entity)? != camera(anchor)? {
            return None;
        }
        let place = self.place(anchor)?;
        let own = self.place(entity)?;
        let frame = self.frame(entity)?;
        let nudge = if own.rounded { NUDGE } else { 0.0 };
        let from = place.at - frame.at + nudge;
        let to = frame.size - from - place.size;
        let scale = self.nodes.get(entity).ok()?.3.scale_factor();
        Some((from / scale, to / scale))
    }

    /// Where `entity` is, or `None` if it isn't laid out or shown.
    fn place(&mut self, entity: Entity) -> Option<Place> {
        let mut chain = vec![entity];
        while !self.nodes.get(*chain.last()?).ok()?.6
            && let Some(parent) = self.tree.get_parent(*chain.last()?)
        {
            chain.push(parent);
        }
        let mut place = Place {
            at: Vec2::ZERO,
            size: Vec2::ZERO,
            rounded: true,
        };
        let mut scroll = Vec2::ZERO;
        for entity in chain.into_iter().rev() {
            let (node, computed, _, _, config, ignore_scroll, ..) = self.nodes.get(entity).ok()?;
            if node.display == Display::None {
                return None;
            }
            place.rounded = config.map_or(place.rounded, |config| config.use_rounding);
            let (layout, _) = self.surface.get_layout(entity, place.rounded).ok()?;
            let scrolls = ignore_scroll.map_or(Vec2::ONE, |ignore| Vec2::from(!ignore.0));
            place.at += Vec2::new(layout.location.x, layout.location.y) - scroll * scrolls;
            place.size = Vec2::new(layout.size.width, layout.size.height);
            scroll = computed.scroll_position;
        }
        Some(place)
    }

    fn frame(&mut self, entity: Entity) -> Option<Frame> {
        let (.., target, _, ignore_scroll, fixed, _) = self.nodes.get(entity).ok()?;
        let scrolls = ignore_scroll.map_or(Vec2::ONE, |ignore| Vec2::from(!ignore.0));
        let window = target.physical_size().as_vec2();
        let parent = self.tree.get_parent(entity);
        let Some(parent) = parent.filter(|_| !fixed) else {
            return Some(Frame {
                at: Vec2::ZERO,
                size: window,
            });
        };
        let place = self.place(parent)?;
        let scroll = self.nodes.get(parent).ok()?.1.scroll_position;
        let (layout, _) = self.surface.get_layout(parent, false).ok()?;
        let border = layout.border;
        let begins = Vec2::new(border.left, border.top);
        let ends = Vec2::new(
            border.right + layout.scrollbar_size.width,
            border.bottom + layout.scrollbar_size.height,
        );
        Some(Frame {
            at: place.at + begins - scroll * scrolls,
            size: Vec2::new(layout.size.width, layout.size.height) - begins - ends,
        })
    }
}

#[cfg(test)]
mod tests;
