//! Layout writers: `Node`, stacking, rounding, the scrollbar shell.

use bevy::prelude::*;
use bevy::ui::LayoutConfig;

use crate::anchored::Anchored;
use crate::anchored::names::{AnchorName, PositionAnchor, PositionArea};
use crate::fixed::PositionFixed;
use crate::protocol::animatable::Animatable;
use crate::protocol::units::Length;
use crate::scrollbar::ScrollbarConfig;
use crate::style::Style;
use crate::style::props::*;
use crate::style::{Writer, WriterCtx, owns};
use crate::ui_map::{node_from, remove_unless_fresh, set_if_neq_or_insert};

/// `Node` from every layout property. A guarded in-place update, not a
/// re-insert: re-inserting `Node` marks it changed and relays out the
/// subtree even for a paint-only restyle; this relays out only when the
/// layout actually changed.
pub static LAYOUT_WRITER: Writer = Writer {
    reads: &[
        &DISPLAY,
        &BOX_SIZING,
        &POSITION_TYPE,
        &OVERFLOW_X,
        &OVERFLOW_Y,
        &SCROLLBAR_WIDTH,
        &SCROLLBAR,
        &LEFT,
        &RIGHT,
        &TOP,
        &BOTTOM,
        &POSITION_ANCHOR,
        &POSITION_AREA,
        &WIDTH,
        &HEIGHT,
        &MIN_WIDTH,
        &MIN_HEIGHT,
        &MAX_WIDTH,
        &MAX_HEIGHT,
        &ASPECT_RATIO,
        &ALIGN_ITEMS,
        &JUSTIFY_ITEMS,
        &ALIGN_SELF,
        &JUSTIFY_SELF,
        &ALIGN_CONTENT,
        &JUSTIFY_CONTENT,
        &MARGIN,
        &PADDING,
        &BORDER,
        &FLEX_DIRECTION,
        &FLEX_WRAP,
        &FLEX_GROW,
        &FLEX_SHRINK,
        &FLEX_BASIS,
        &GAP,
        &ROW_GAP,
        &COLUMN_GAP,
        &GRID_AUTO_FLOW,
        &GRID_TEMPLATE_ROWS,
        &GRID_TEMPLATE_COLUMNS,
        &GRID_AUTO_ROWS,
        &GRID_AUTO_COLUMNS,
        &GRID_ROW,
        &GRID_COLUMN,
        &BORDER_RADIUS,
    ],
    attrs: &[],
    writes: &[owns::<Node>],
    apply: apply_layout,
};

fn apply_layout(ctx: &WriterCtx, s: &Style, ec: &mut EntityCommands) {
    let node = node_from(Some(s));
    let area = followed_area(ctx, s);
    if area == PositionArea::None {
        ec.queue(set_if_neq_or_insert(node));
        return;
    }
    // `Anchored` owns the insets on those axes: written over, they would be
    // wrong for a layout pass, and mark the node changed each time.
    ec.queue(move |entity: EntityWorldMut| {
        let mut node = node;
        if let Some(current) = entity.get::<Node>() {
            if area.x() {
                (node.left, node.right) = (current.left, current.right);
            }
            if area.y() {
                (node.top, node.bottom) = (current.top, current.bottom);
            }
        }
        set_if_neq_or_insert(node).apply(entity);
    });
}

/// The axes on which this style has the element follow an anchor. A detached
/// element (see [`POSITION_FIXED_WRITER`]) owns its placement.
fn followed_area(ctx: &WriterCtx, s: &Style) -> PositionArea {
    let out_of_flow = matches!(
        s.get(&POSITION_TYPE),
        Some(PositionMode::Absolute | PositionMode::Fixed)
    );
    match s.get(&POSITION_AREA) {
        Some(area) if out_of_flow && !ctx.flags.detached && s.get(&POSITION_ANCHOR).is_some() => {
            *area
        }
        _ => PositionArea::None,
    }
}

/// `anchorName`.
pub static ANCHOR_NAME_WRITER: Writer = Writer {
    reads: &[&ANCHOR_NAME],
    attrs: &[],
    writes: &[owns::<AnchorName>],
    apply: |ctx, s, ec| match s.get(&ANCHOR_NAME) {
        Some(name) => {
            ec.insert(AnchorName(name.clone()));
        }
        None => remove_unless_fresh::<AnchorName>(ec, ctx.fresh),
    },
};

/// `positionAnchor` and `positionArea`, which only work together, and on an
/// element out of the flow. `Anchored` is added once the name is looked up.
pub static POSITION_ANCHOR_WRITER: Writer = Writer {
    reads: &[
        &POSITION_ANCHOR,
        &POSITION_AREA,
        &POSITION_TYPE,
        &LEFT,
        &RIGHT,
        &TOP,
        &BOTTOM,
    ],
    attrs: &[],
    writes: &[owns::<PositionAnchor>, owns::<Anchored>],
    apply: apply_position_anchor,
};

fn apply_position_anchor(ctx: &WriterCtx, s: &Style, ec: &mut EntityCommands) {
    let area = followed_area(ctx, s);
    let Some(name) = s
        .get(&POSITION_ANCHOR)
        .filter(|_| area != PositionArea::None)
    else {
        remove_unless_fresh::<(PositionAnchor, Anchored)>(ec, ctx.fresh);
        return;
    };
    ec.insert(PositionAnchor {
        name: name.clone(),
        area,
    });
    for (follows, insets) in [(area.x(), [&LEFT, &RIGHT]), (area.y(), [&TOP, &BOTTOM])] {
        for inset in insets {
            let set = s
                .get(inset)
                .is_some_and(|value| *value != Animatable::Static(Length::Auto));
            if follows && set {
                crate::diag::report(
                    "positionArea",
                    inset.name,
                    &format!(
                        "`{}` is ignored on an axis that follows an anchor: use a margin",
                        inset.name
                    ),
                );
            }
        }
    }
}

/// `positionType: "fixed"` stamps the request for bevy's `FixedNode`
/// (`crate::fixed::sync_fixed_nodes` grants it). A detached element
/// (`<root>`, `<surface>`, `<anchor>`) is already out of its parent's layout
/// and owns its placement: `"fixed"` is plain `"absolute"` there.
pub static POSITION_FIXED_WRITER: Writer = Writer {
    reads: &[&POSITION_TYPE],
    attrs: &[],
    writes: &[owns::<PositionFixed>],
    apply: |ctx, s, ec| {
        if !ctx.flags.detached && s.get(&POSITION_TYPE) == Some(&PositionMode::Fixed) {
            ec.insert(PositionFixed);
        } else {
            remove_unless_fresh::<PositionFixed>(ec, ctx.fresh);
        }
    },
};

/// `ZIndex` — `Node`-required: never removed; absent writes the default.
pub static Z_INDEX_WRITER: Writer = Writer {
    reads: &[&Z_INDEX],
    attrs: &[],
    writes: &[owns::<ZIndex>],
    apply: |_, s, ec| {
        ec.queue(set_if_neq_or_insert(ZIndex(
            s.get(&Z_INDEX).copied().unwrap_or_default(),
        )));
    },
};

/// `GlobalZIndex`.
pub static GLOBAL_Z_INDEX_WRITER: Writer = Writer {
    reads: &[&GLOBAL_Z_INDEX],
    attrs: &[],
    writes: &[owns::<GlobalZIndex>],
    apply: |ctx, s, ec| match s.get(&GLOBAL_Z_INDEX).copied() {
        Some(z) => {
            ec.insert(GlobalZIndex(z));
        }
        None => remove_unless_fresh::<GlobalZIndex>(ec, ctx.fresh),
    },
};

/// `layoutRounding` → bevy's per-subtree `LayoutConfig`. An explicit value
/// (either way) is an override; absent removes it so the node inherits the
/// nearest ancestor's setting. A component write only — no relayout.
pub static LAYOUT_ROUNDING_WRITER: Writer = Writer {
    reads: &[&LAYOUT_ROUNDING],
    attrs: &[],
    writes: &[owns::<LayoutConfig>],
    apply: |ctx, s, ec| match s.get(&LAYOUT_ROUNDING).copied() {
        Some(use_rounding) => {
            ec.insert(LayoutConfig { use_rounding });
        }
        None => remove_unless_fresh::<LayoutConfig>(ec, ctx.fresh),
    },
};

/// A visible `scrollbar` stamps `ScrollbarConfig`; the shell
/// (`crate::scrollbar`) spawns Bevy's scrollbar widget over the container
/// from it. `"none"`/absent clears it (and the shell despawns any bars).
pub static SCROLLBAR_WRITER: Writer = Writer {
    reads: &[&SCROLLBAR],
    attrs: &[],
    writes: &[owns::<ScrollbarConfig>],
    apply: |ctx, s, ec| match s.get(&SCROLLBAR) {
        Some(spec) if spec.is_visible() => {
            ec.insert(ScrollbarConfig(spec.clone()));
        }
        _ => remove_unless_fresh::<ScrollbarConfig>(ec, ctx.fresh),
    },
};
