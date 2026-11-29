//! An expandable tree (task K2) on the virtual list. The caller gives every node in depth-first order with its level;
//! the tree keeps which are expanded and builds only the rows on screen.
//!
//! Keys: Up and Down move, Right expands a closed node or steps into its first child, Left collapses an open node or
//! steps to its parent, Space toggles, Home and End jump. AccessKit: `Role::Tree` with `Role::TreeItem` rows that carry
//! the level, the expanded flag (only on nodes with children), and the set size and position among siblings.

use std::collections::HashSet;

use crate::egui;
use crate::list::ListState;
use crate::virtual_list::{Kind, ListOutput, RowCtx, RowInfo, VirtualOptions, color, virtual_list};
use bevy_ui_core::tokens::{SPACING, Tokens};

/// One node of the flattened tree. `level` is 0 for roots; a node's children follow it with `level + 1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub key: u64,
    pub level: usize,
    pub label: String,
    pub has_children: bool,
}

/// Points of indent per level, from the spacing tokens.
pub const LEVEL_INDENT: f32 = SPACING[4];
/// The width reserved for the disclosure chevron.
pub const CHEVRON_W: f32 = 22.0;

/// Indices into `nodes` of the rows on screen: every node except those under a collapsed ancestor.
pub fn visible_rows(nodes: &[TreeNode], expanded: &HashSet<u64>) -> Vec<usize> {
    let mut out = Vec::with_capacity(nodes.len());
    let mut hidden_below: Option<usize> = None;
    for (i, n) in nodes.iter().enumerate() {
        if let Some(l) = hidden_below {
            if n.level > l {
                continue;
            }
            hidden_below = None;
        }
        out.push(i);
        if n.has_children && !expanded.contains(&n.key) {
            hidden_below = Some(n.level);
        }
    }
    out
}

/// Set size and 1-based position of `nodes[idx]` among its siblings.
pub fn siblings(nodes: &[TreeNode], idx: usize) -> (usize, usize) {
    let level = nodes[idx].level;
    let mut pos = 1;
    for n in nodes[..idx].iter().rev() {
        if n.level < level {
            break;
        }
        if n.level == level {
            pos += 1;
        }
    }
    let mut size = pos;
    for n in &nodes[idx + 1..] {
        if n.level < level {
            break;
        }
        if n.level == level {
            size += 1;
        }
    }
    (size, pos)
}

/// A tree key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKey {
    Left,
    Right,
    Toggle,
}

/// What a tree key does to the row at `pos` of the visible rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TreeEdit {
    /// Select this position among the visible rows.
    pub select: Option<usize>,
    /// Set the node's expanded state: `(key, expanded)`.
    pub set_expanded: Option<(u64, bool)>,
}

pub fn tree_key(
    nodes: &[TreeNode],
    vis: &[usize],
    expanded: &HashSet<u64>,
    pos: usize,
    key: TreeKey,
) -> TreeEdit {
    let Some(&idx) = vis.get(pos) else {
        return TreeEdit::default();
    };
    let n = &nodes[idx];
    let open = n.has_children && expanded.contains(&n.key);
    match key {
        TreeKey::Right => {
            if n.has_children && !open {
                TreeEdit {
                    set_expanded: Some((n.key, true)),
                    ..TreeEdit::default()
                }
            } else if open && vis.get(pos + 1).is_some_and(|&c| nodes[c].level > n.level) {
                TreeEdit {
                    select: Some(pos + 1),
                    ..TreeEdit::default()
                }
            } else {
                TreeEdit::default()
            }
        }
        TreeKey::Left => {
            if open {
                TreeEdit {
                    set_expanded: Some((n.key, false)),
                    ..TreeEdit::default()
                }
            } else {
                let parent = (0..pos).rev().find(|&p| nodes[vis[p]].level < n.level);
                TreeEdit {
                    select: parent,
                    ..TreeEdit::default()
                }
            }
        }
        TreeKey::Toggle => {
            if n.has_children {
                TreeEdit {
                    set_expanded: Some((n.key, !open)),
                    ..TreeEdit::default()
                }
            } else {
                TreeEdit::default()
            }
        }
    }
}

/// What a tree remembers between frames. `list.selected` is a position among the visible rows; `list.selected_key`
/// is the node key, so a selection survives its ancestors collapsing and the data changing.
#[derive(Clone, Debug, Default)]
pub struct TreeState {
    pub list: ListState,
    pub expanded: HashSet<u64>,
}

impl TreeState {
    pub fn set_expanded(&mut self, key: u64, open: bool) {
        if open {
            self.expanded.insert(key);
        } else {
            self.expanded.remove(&key);
        }
    }

    pub fn selected_node<'a>(&self, nodes: &'a [TreeNode], vis: &[usize]) -> Option<&'a TreeNode> {
        self.list
            .selected
            .and_then(|p| vis.get(p))
            .map(|&i| &nodes[i])
    }
}

pub struct TreeOutput {
    pub list: ListOutput,
    /// A node whose expanded state changed this frame.
    pub toggled: Option<(u64, bool)>,
}

/// Draw the tree. `draw` paints the row's content to the right of the chevron: it gets the row, the node and the x where
/// content starts (after the level indent and the chevron).
#[allow(clippy::too_many_arguments)] // widget entry point: ui, id, tokens, items, state and callbacks are all required
pub fn tree(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    tokens: &Tokens,
    state: &mut TreeState,
    name: &str,
    nodes: &[TreeNode],
    row_height: f32,
    reduced_motion: bool,
    mut draw: impl FnMut(&mut egui::Ui, &RowCtx, &TreeNode, f32),
) -> TreeOutput {
    let vis = visible_rows(nodes, &state.expanded);
    state.list.reconcile(vis.len(), |p| nodes[vis[p]].key);
    let opts = VirtualOptions {
        name,
        row_height,
        count: vis.len(),
        reduced_motion,
        kind: Kind::Tree,
        ..VirtualOptions::default()
    };
    let mut toggled = None;
    let info = |p: usize| {
        let idx = vis[p];
        let n = &nodes[idx];
        let mut ri = RowInfo::new(n.label.as_str()).copyable();
        ri.level = Some(n.level + 1);
        ri.expanded = n
            .has_children
            .then(|| state_expanded(&state.expanded, n.key));
        ri.set = Some(siblings(nodes, idx));
        ri
    };
    let expanded_now = state.expanded.clone();
    let mut out = virtual_list(
        ui,
        id_salt,
        tokens,
        &mut state.list,
        &opts,
        info,
        |ui, rc| {
            let n = &nodes[vis[rc.index]];
            let x0 = rc.rect.left() + 14.0 + n.level as f32 * LEVEL_INDENT;
            let chev = egui::Rect::from_min_size(
                egui::pos2(x0, rc.rect.top()),
                egui::vec2(CHEVRON_W, rc.rect.height()),
            );
            if n.has_children {
                let open = expanded_now.contains(&n.key);
                let resp = ui.interact(
                    chev,
                    ui.unique_id().with(("chev", n.key)),
                    egui::Sense::CLICK,
                );
                if resp.clicked() {
                    toggled = Some((n.key, !open));
                }
                paint_chevron(ui, chev, open, color(tokens.text_dim));
            }
            draw(ui, rc, n, x0 + CHEVRON_W);
        },
    );

    // Tree keys, after the list took Up, Down, Home, End and type-ahead.
    if out.has_focus {
        let now = ui.input(|i| i.time);
        let toggle_ok = !state.list.type_ahead.active(now);
        let keys = ui.input_mut(|i| {
            let mut ks = Vec::new();
            for (k, tk) in [
                (egui::Key::ArrowRight, TreeKey::Right),
                (egui::Key::ArrowLeft, TreeKey::Left),
            ] {
                for _ in 0..i.count_and_consume_key(egui::Modifiers::NONE, k) {
                    ks.push(tk);
                }
            }
            if toggle_ok && i.consume_key(egui::Modifiers::NONE, egui::Key::Space) {
                ks.push(TreeKey::Toggle);
            }
            ks
        });
        for k in keys {
            let vis_now = visible_rows(nodes, &state.expanded);
            let Some(pos) = state.list.selected else {
                break;
            };
            let edit = tree_key(nodes, &vis_now, &state.expanded, pos, k);
            if let Some((key, open)) = edit.set_expanded {
                state.set_expanded(key, open);
                toggled = Some((key, open));
            }
            if let Some(p) = edit.select {
                state.list.selected = Some(p);
                out.selection_changed = true;
                let (t, b) = crate::virtual_list::row_span(p, row_height);
                state.list.scroll.reveal(t, b);
            }
        }
    }
    if let Some((key, open)) = toggled {
        state.set_expanded(key, open);
    }
    // Keep the selection on the same node as rows appear and disappear.
    if out.selection_changed || toggled.is_some() || state.list.selected_key.is_none() {
        let vis_now = visible_rows(nodes, &state.expanded);
        if let Some(p) = state.list.selected {
            let key = vis_now.get(p).map(|&i| nodes[i].key);
            if toggled.is_some() && !out.selection_changed {
                // The rows moved under the selection: find the same node again.
                if let Some(k) = state.list.selected_key
                    && let Some(np) = vis_now.iter().position(|&i| nodes[i].key == k)
                {
                    state.list.selected = Some(np);
                }
            } else {
                state.list.selected_key = key;
            }
        }
    }
    TreeOutput { list: out, toggled }
}

fn state_expanded(set: &HashSet<u64>, key: u64) -> bool {
    set.contains(&key)
}

fn paint_chevron(ui: &egui::Ui, rect: egui::Rect, open: bool, c: egui::Color32) {
    let m = rect.center();
    let s = 3.5;
    let pts = if open {
        vec![
            egui::pos2(m.x - s, m.y - s * 0.5),
            egui::pos2(m.x + s, m.y - s * 0.5),
            egui::pos2(m.x, m.y + s * 0.7),
        ]
    } else {
        vec![
            egui::pos2(m.x - s * 0.5, m.y - s),
            egui::pos2(m.x - s * 0.5, m.y + s),
            egui::pos2(m.x + s * 0.7, m.y),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, c, egui::Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(key: u64, level: usize, has_children: bool) -> TreeNode {
        TreeNode {
            key,
            level,
            label: format!("n{key}"),
            has_children,
        }
    }

    // 1
    //   2
    //     3
    //   4
    // 5
    fn sample() -> Vec<TreeNode> {
        vec![
            n(1, 0, true),
            n(2, 1, true),
            n(3, 2, false),
            n(4, 1, false),
            n(5, 0, false),
        ]
    }

    #[test]
    fn visible_rows_skip_collapsed_subtrees() {
        let nodes = sample();
        let mut open = HashSet::new();
        assert_eq!(visible_rows(&nodes, &open), vec![0, 4]);
        open.insert(1);
        assert_eq!(visible_rows(&nodes, &open), vec![0, 1, 3, 4]);
        open.insert(2);
        assert_eq!(visible_rows(&nodes, &open), vec![0, 1, 2, 3, 4]);
        // A child marked open under a closed parent stays hidden.
        open.remove(&1);
        assert_eq!(visible_rows(&nodes, &open), vec![0, 4]);
        assert!(visible_rows(&[], &open).is_empty());
    }

    #[test]
    fn siblings_count_per_level() {
        let nodes = sample();
        assert_eq!(siblings(&nodes, 0), (2, 1));
        assert_eq!(siblings(&nodes, 4), (2, 2));
        assert_eq!(siblings(&nodes, 1), (2, 1));
        assert_eq!(siblings(&nodes, 3), (2, 2));
        assert_eq!(siblings(&nodes, 2), (1, 1));
    }

    #[test]
    fn right_and_left_walk_the_tree() {
        let nodes = sample();
        let mut open = HashSet::new();
        let vis = visible_rows(&nodes, &open);
        // Right on a closed node opens it; on a leaf it does nothing.
        assert_eq!(
            tree_key(&nodes, &vis, &open, 0, TreeKey::Right),
            TreeEdit {
                select: None,
                set_expanded: Some((1, true))
            }
        );
        assert_eq!(
            tree_key(&nodes, &vis, &open, 1, TreeKey::Right),
            TreeEdit::default()
        );
        open.insert(1);
        let vis = visible_rows(&nodes, &open);
        // Right on an open node steps to its first child.
        assert_eq!(
            tree_key(&nodes, &vis, &open, 0, TreeKey::Right).select,
            Some(1)
        );
        // Left on a closed or leaf node steps to the parent; on a root it does nothing.
        assert_eq!(
            tree_key(&nodes, &vis, &open, 1, TreeKey::Left).set_expanded,
            None
        );
        assert_eq!(
            tree_key(&nodes, &vis, &open, 1, TreeKey::Left).select,
            Some(0)
        );
        assert_eq!(
            tree_key(&nodes, &vis, &open, 2, TreeKey::Left).select,
            Some(0)
        );
        assert_eq!(
            tree_key(&nodes, &vis, &open, 3, TreeKey::Left),
            TreeEdit::default()
        );
        // Left on an open node collapses it.
        assert_eq!(
            tree_key(&nodes, &vis, &open, 0, TreeKey::Left).set_expanded,
            Some((1, false))
        );
        // Toggle flips, and leaves leaves alone.
        assert_eq!(
            tree_key(&nodes, &vis, &open, 0, TreeKey::Toggle).set_expanded,
            Some((1, false))
        );
        assert_eq!(
            tree_key(&nodes, &vis, &open, 2, TreeKey::Toggle),
            TreeEdit::default()
        );
        // A position past the end is harmless.
        assert_eq!(
            tree_key(&nodes, &vis, &open, 99, TreeKey::Left),
            TreeEdit::default()
        );
    }

    #[test]
    fn right_on_an_open_node_without_visible_children_stays() {
        // An expanded node with has_children but no following deeper node (data not loaded yet).
        let nodes = vec![n(1, 0, true), n(2, 0, false)];
        let open: HashSet<u64> = [1].into();
        let vis = visible_rows(&nodes, &open);
        assert_eq!(
            tree_key(&nodes, &vis, &open, 0, TreeKey::Right),
            TreeEdit::default()
        );
    }
}
