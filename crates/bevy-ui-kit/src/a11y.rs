//! AccessKit helpers shared by every widget (task K9): names, roles, descriptions, values, state flags, live regions with a
//! rate limiter, set size and position, levels, text runs, bounds, root window name and focus assignment, plus a headless
//! tree harness (`tree_of`) with query helpers for tests.
//!
//! How the pieces meet: with egui's `accesskit` feature on, egui builds one tree per pass (a root `Window` node plus a node per
//! widget). Every node here is written into it with `Context::accesskit_node_builder`,
//! either on a widget's own id or on an id made only for the tree. When AccessKit is off the builder does nothing, so the
//! helpers cost nothing then.
//!
//! * the root node has no name in egui 0.33 but its id is public, so `window_name` sets it;
//! * rich text is read as ONE node: a labelled node whose children are `TextRun` nodes, with character lengths in UTF-8 bytes
//!   (`text_runs`);
//! * egui reports its own widget focus as the tree's focus; `assign_focus` points it at a named node when egui has none.

use std::collections::HashMap;

use crate::egui::{self, Id, Rect, Ui, accesskit};

/// The node id AccessKit uses for an egui id.
pub fn node_id(id: Id) -> accesskit::NodeId {
    id.value().into()
}

/// A rect as AccessKit bounds (logical pixels).
pub fn bounds(r: Rect) -> accesskit::Rect {
    accesskit::Rect {
        x0: r.min.x.into(),
        y0: r.min.y.into(),
        x1: r.max.x.into(),
        y1: r.max.y.into(),
    }
}

// ---------------------------------------------------------------- the generic node

/// Sets the role of node `id`, then its name (skipped when empty: an empty label is not a name), then lets `f` set the rest.
/// Does nothing while AccessKit is off.
pub fn publish(
    ctx: &egui::Context,
    id: Id,
    role: accesskit::Role,
    name: &str,
    f: impl FnOnce(&mut accesskit::Node),
) {
    ctx.accesskit_node_builder(id, |n| {
        n.set_role(role);
        if !name.is_empty() {
            n.set_label(name);
        }
        f(n);
    });
}

/// Like `publish`, plus the bounds and the focus action when `focusable`.
pub fn publish_at(
    ctx: &egui::Context,
    id: Id,
    rect: Rect,
    focusable: bool,
    role: accesskit::Role,
    name: &str,
    f: impl FnOnce(&mut accesskit::Node),
) {
    publish(ctx, id, role, name, |n| {
        n.set_bounds(bounds(rect));
        if focusable {
            n.add_action(accesskit::Action::Focus);
        }
        f(n);
    });
}

/// A control: role, name, bounds and flags. Enabled controls take focus and click; a disabled one is marked disabled and takes
/// no action. `busy` marks work in progress.
#[allow(clippy::too_many_arguments)] // one node write: context, id, bounds, role, name, two flags and the extras are all needed
pub fn control(
    ctx: &egui::Context,
    id: Id,
    rect: Rect,
    role: accesskit::Role,
    name: &str,
    enabled: bool,
    busy: bool,
    f: impl FnOnce(&mut accesskit::Node),
) {
    publish_at(ctx, id, rect, false, role, name, |n| {
        if enabled {
            n.add_action(accesskit::Action::Focus);
            n.add_action(accesskit::Action::Click);
        } else {
            n.set_disabled();
        }
        if busy {
            n.set_busy();
        }
        f(n);
    });
}

// ---------------------------------------------------------------- single properties on an existing node

/// Name the window: the root node of egui's tree.
pub fn window_name(ctx: &egui::Context, name: &str) {
    ctx.accesskit_node_builder(egui::accesskit_root_id(), |n| n.set_label(name));
}

/// The accessible name of a node already in the tree.
pub fn name(ctx: &egui::Context, id: Id, name: &str) {
    ctx.accesskit_node_builder(id, |n| n.set_label(name));
}

/// A description: text a reader gives on request, not as part of the name.
pub fn describe(ctx: &egui::Context, id: Id, description: &str) {
    ctx.accesskit_node_builder(id, |n| n.set_description(description));
}

/// The value of a node (a field's text, a slider's reading).
pub fn value(ctx: &egui::Context, id: Id, value: &str) {
    ctx.accesskit_node_builder(id, |n| n.set_value(value));
}

/// A row that is chosen, not switched: `Toggled`, which `WidgetInfo::selected` sets, is cleared and `selected` is set.
pub fn selected(ctx: &egui::Context, id: Id, on: bool) {
    ctx.accesskit_node_builder(id, |n| {
        n.clear_toggled();
        n.set_selected(on);
    });
}

/// A check box, switch or radio state.
pub fn checked(ctx: &egui::Context, id: Id, on: bool) {
    ctx.accesskit_node_builder(id, |n| n.set_toggled(toggled(on)));
}

/// `Toggled` from a bool.
pub fn toggled(on: bool) -> accesskit::Toggled {
    if on {
        accesskit::Toggled::True
    } else {
        accesskit::Toggled::False
    }
}

pub fn disabled(ctx: &egui::Context, id: Id) {
    ctx.accesskit_node_builder(id, |n| n.set_disabled());
}

pub fn busy(ctx: &egui::Context, id: Id) {
    ctx.accesskit_node_builder(id, |n| n.set_busy());
}

pub fn expanded(ctx: &egui::Context, id: Id, open: bool) {
    ctx.accesskit_node_builder(id, |n| n.set_expanded(open));
}

/// A modal node (a dialog): content behind it is inert for a reader.
pub fn modal(ctx: &egui::Context, id: Id) {
    ctx.accesskit_node_builder(id, |n| n.set_modal());
}

/// "Item `position` of `size`" (both one-based as a reader says them), and the nesting `level` when there is one.
pub fn set_position(
    ctx: &egui::Context,
    id: Id,
    size: usize,
    position: usize,
    level: Option<usize>,
) {
    ctx.accesskit_node_builder(id, |n| {
        n.set_size_of_set(size);
        n.set_position_in_set(position);
        if let Some(l) = level {
            n.set_level(l);
        }
    });
}

/// A heading of `level` (1 is the top) named `text`.
pub fn heading(ctx: &egui::Context, id: Id, level: usize, text: &str) {
    publish(ctx, id, accesskit::Role::Heading, text, |n| {
        n.set_level(level)
    });
}

/// The bounds of a node already in the tree.
pub fn set_bounds(ctx: &egui::Context, id: Id, rect: Rect) {
    ctx.accesskit_node_builder(id, |n| n.set_bounds(bounds(rect)));
}

// ---------------------------------------------------------------- text

/// The length in UTF-8 bytes of every character of `s` (what AccessKit's `character_lengths` carries; each is at most 4).
pub fn character_lengths(s: &str) -> Vec<u8> {
    s.chars().map(|c| c.len_utf8() as u8).collect()
}

/// The words of a line, as lengths in characters (a run of word characters, then the separators after it), the way egui's own
/// text runs are cut. The lengths add up to the characters of the line.
pub fn word_lengths(line: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut run = 0usize;
    let mut at_end = false;
    for c in line.chars() {
        let word = c.is_alphanumeric() || c == '_';
        if word && at_end {
            out.push(run.min(255) as u8);
            run = 0;
        }
        at_end = !word;
        run += 1;
    }
    if run > 0 || out.is_empty() {
        out.push(run.min(255) as u8);
    }
    out
}

/// Rich text read as ONE node: `id` becomes a node of `role` named `name` with bounds `rect`, and one `TextRun` child per entry
/// of `lines` (a child `Ui` whose accessibility parent is `id`, the pattern A1 proved). Each run carries its text, its
/// character lengths in UTF-8 bytes and its word lengths; every run but the last ends in a newline so the runs read as a
/// paragraph. The caller draws the visible text with the painter or a label, which then needs no node of its own.
pub fn text_runs(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    role: accesskit::Role,
    name: &str,
    focusable: bool,
    lines: &[String],
) {
    let ctx = ui.ctx().clone();
    publish_at(&ctx, id, rect, focusable, role, name, |_| {});
    let row_h = if lines.is_empty() {
        rect.height()
    } else {
        rect.height() / lines.len() as f32
    };
    for (i, line) in lines.iter().enumerate() {
        let last = i + 1 == lines.len();
        // A child `Ui` whose node is the text run: its accessibility parent is `id`.
        let run = ui.new_child(
            egui::UiBuilder::new()
                .id_salt((id, "a11y-text-run", i))
                .max_rect(rect)
                .accessibility_parent(id),
        );
        let row = Rect::from_min_size(
            rect.min + egui::vec2(0.0, row_h * i as f32),
            egui::vec2(rect.width(), row_h),
        );
        ctx.accesskit_node_builder(run.unique_id(), |n| {
            let mut text = line.clone();
            if !last {
                text.push('\n');
            }
            let lengths = character_lengths(&text);
            let words = word_lengths(&text);
            n.set_role(accesskit::Role::TextRun);
            n.set_bounds(bounds(row));
            n.set_text_direction(accesskit::TextDirection::LeftToRight);
            n.set_value(text);
            n.set_character_lengths(lengths);
            n.set_word_lengths(words);
        });
    }
}

// ---------------------------------------------------------------- live regions

/// How urgent an announcement is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Politeness {
    /// Spoken when the reader is idle.
    Polite,
    /// Interrupts speech: errors only.
    Assertive,
}

impl Politeness {
    const fn live(self) -> accesskit::Live {
        match self {
            Politeness::Polite => accesskit::Live::Polite,
            Politeness::Assertive => accesskit::Live::Assertive,
        }
    }
}

/// The shortest time between two polite announcements, in seconds.
pub const ANNOUNCE_EVERY: f64 = 1.0;

/// Decides what a live region says and when: at most one polite announcement a second (the newest text wins, older ones that
/// arrived inside the interval are dropped), and an assertive one always goes through at once (it is rare and urgent).
#[derive(Debug, Default, Clone)]
pub struct LiveLimiter {
    last_polite: Option<f64>,
    pending: Option<String>,
    seq: u64,
    current: Option<(u64, String, Politeness)>,
}

impl LiveLimiter {
    /// Queue `text`. `now` is in seconds.
    pub fn say(&mut self, text: &str, politeness: Politeness, now: f64) {
        match politeness {
            Politeness::Assertive => {
                self.seq += 1;
                self.current = Some((self.seq, text.to_owned(), politeness));
            }
            Politeness::Polite => self.pending = Some(text.to_owned()),
        }
        self.tick(now);
    }

    /// Release the pending polite text when the interval has passed. Call every frame. Returns the announcement now in the
    /// tree: `(sequence, text, politeness)`.
    pub fn tick(&mut self, now: f64) -> Option<&(u64, String, Politeness)> {
        if self.pending.is_some()
            && self.last_polite.is_none_or(|t| now - t >= ANNOUNCE_EVERY)
            && let Some(text) = self.pending.take()
        {
            self.seq += 1;
            self.last_polite = Some(now);
            self.current = Some((self.seq, text, Politeness::Polite));
        }
        self.current.as_ref()
    }

    /// The announcement in the tree, if any.
    pub fn current(&self) -> Option<&(u64, String, Politeness)> {
        self.current.as_ref()
    }

    /// Whether text is waiting for the interval to pass.
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// The id of a live node. Two ids take turns by `seq`: an announcement is a node that was not in the tree before, which is what
/// a reader announces, even when its text equals the one before.
pub fn live_id(base: impl std::hash::Hash, seq: u64) -> Id {
    Id::new(("bevy_ui_kit::a11y::live", base, seq % 2))
}

/// The live node: a status whose name is the announcement. `rect` is where the announcement belongs (its bounds shrink to a
/// point at the top left, so a reader does not draw attention to a region of the screen).
pub fn live(ui: &Ui, base: impl std::hash::Hash, rect: Rect, seq: u64, text: &str, p: Politeness) {
    let id = live_id(base, seq);
    ui.ctx().accesskit_node_builder(id, |n| {
        n.set_role(accesskit::Role::Status);
        n.set_live(p.live());
        n.set_label(text);
        n.set_bounds(bounds(Rect::from_min_size(rect.min, egui::vec2(1.0, 1.0))));
    });
}

/// A live region that holds `text` itself (a stable node whose text changes; the toast stack uses this): polite or assertive,
/// atomic so the whole text is read.
pub fn live_region(ctx: &egui::Context, id: Id, text: &str, p: Politeness) {
    ctx.accesskit_node_builder(id, |n| {
        n.set_role(accesskit::Role::Status);
        n.set_live(p.live());
        n.set_live_atomic();
        if !text.is_empty() {
            n.set_label(text);
        }
    });
}

// ---------------------------------------------------------------- focus

/// `update` (the tree egui built) has the focus on the root when egui has none; point it at `id` when the tree has that node.
/// A window system that runs between egui's output and the platform adapter calls this.
pub fn assign_focus(update: &mut accesskit::TreeUpdate, id: Id) {
    let root = node_id(egui::accesskit_root_id());
    let want = node_id(id);
    if update.focus == root && update.nodes.iter().any(|(n, _)| *n == want) {
        update.focus = want;
    }
}

// ---------------------------------------------------------------- reading a tree back

/// One node of a tree, as a test or a gate reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeInfo {
    pub id: u64,
    pub role: accesskit::Role,
    pub name: Option<String>,
    pub value: Option<String>,
    pub description: Option<String>,
    pub live: Option<accesskit::Live>,
    pub selected: Option<bool>,
    pub toggled: Option<accesskit::Toggled>,
    pub expanded: Option<bool>,
    pub disabled: bool,
    pub busy: bool,
    pub modal: bool,
    pub level: Option<usize>,
    pub size_of_set: Option<usize>,
    pub position_in_set: Option<usize>,
    pub bounds: Option<accesskit::Rect>,
    pub actions: Vec<accesskit::Action>,
    pub focused: bool,
    pub parent: Option<u64>,
    pub children: Vec<u64>,
}

impl NodeInfo {
    /// The node has a non-blank name.
    pub fn named(&self) -> bool {
        self.name.as_deref().is_some_and(|n| !n.trim().is_empty())
    }

    /// A reader can act on the node: it takes a click, focus or set-value action. Static text is not a control even when
    /// egui makes it selectable (that gives it a click action): labels, headings, paragraphs, code blocks, text runs and
    /// status nodes are read, not operated.
    pub fn interactive(&self) -> bool {
        use accesskit::Role::{Heading, Image, Label, Paragraph, Pre, Status, TextRun};
        !matches!(
            self.role,
            Label | Heading | Paragraph | Pre | TextRun | Status | Image
        ) && self.actions.iter().any(|a| {
            matches!(
                a,
                accesskit::Action::Click | accesskit::Action::Focus | accesskit::Action::SetValue
            )
        })
    }

    /// Width and height of the bounds, when it has them.
    pub fn size(&self) -> Option<(f64, f64)> {
        self.bounds.map(|b| (b.x1 - b.x0, b.y1 - b.y0))
    }
}

/// The nodes of a tree update, the root first, in a stable order.
pub fn describe_tree(update: &accesskit::TreeUpdate) -> Vec<NodeInfo> {
    let mut parents = HashMap::new();
    for (id, node) in &update.nodes {
        for child in node.children() {
            parents.insert(child.0, id.0);
        }
    }
    let mut out: Vec<NodeInfo> = update
        .nodes
        .iter()
        .map(|(id, n)| NodeInfo {
            id: id.0,
            role: n.role(),
            name: n.label().map(str::to_string),
            value: n.value().map(str::to_string),
            description: n.description().map(str::to_string),
            live: n.live(),
            selected: n.is_selected(),
            toggled: n.toggled(),
            expanded: n.is_expanded(),
            disabled: n.is_disabled(),
            busy: n.is_busy(),
            modal: n.is_modal(),
            level: n.level(),
            size_of_set: n.size_of_set(),
            position_in_set: n.position_in_set(),
            bounds: n.bounds(),
            actions: [
                accesskit::Action::Click,
                accesskit::Action::Focus,
                accesskit::Action::SetValue,
            ]
            .into_iter()
            .filter(|a| n.supports_action(*a))
            .collect(),
            focused: update.focus == *id,
            parent: parents.get(&id.0).copied(),
            children: n.children().iter().map(|c| c.0).collect(),
        })
        .collect();
    out.sort_by_key(|n| (n.parent.is_some(), n.id));
    out
}

/// The tree as a test asks questions of it.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    pub nodes: Vec<NodeInfo>,
}

impl Tree {
    pub fn from_update(update: &accesskit::TreeUpdate) -> Tree {
        Tree {
            nodes: describe_tree(update),
        }
    }

    pub fn by_role(&self, role: accesskit::Role) -> Vec<&NodeInfo> {
        self.nodes.iter().filter(|n| n.role == role).collect()
    }

    /// The nodes with exactly this name (any role).
    pub fn by_name(&self, name: &str) -> Vec<&NodeInfo> {
        self.nodes
            .iter()
            .filter(|n| n.name.as_deref() == Some(name))
            .collect()
    }

    /// The nodes of a role with exactly this name.
    pub fn named(&self, role: accesskit::Role, name: &str) -> Vec<&NodeInfo> {
        self.nodes
            .iter()
            .filter(|n| n.role == role && n.name.as_deref() == Some(name))
            .collect()
    }

    /// The one node of `role` named `name`; panics with the roles and names present when there is not exactly one.
    pub fn one(&self, role: accesskit::Role, name: &str) -> &NodeInfo {
        let found = self.named(role, name);
        assert!(
            found.len() == 1,
            "expected one {role:?} named {name:?}, found {}; the tree has: {:?}",
            found.len(),
            self.nodes
                .iter()
                .map(|n| (n.role, n.name.clone()))
                .collect::<Vec<_>>()
        );
        found[0]
    }

    pub fn node(&self, id: u64) -> Option<&NodeInfo> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn root(&self) -> Option<&NodeInfo> {
        self.nodes.iter().find(|n| n.parent.is_none())
    }

    /// The text of a node: its text runs, in order.
    pub fn text_of(&self, n: &NodeInfo) -> String {
        n.children
            .iter()
            .filter_map(|c| self.node(*c))
            .filter(|c| c.role == accesskit::Role::TextRun)
            .filter_map(|c| c.value.clone())
            .collect()
    }

    /// The live nodes (politeness other than off).
    pub fn live_nodes(&self) -> Vec<&NodeInfo> {
        self.nodes.iter().filter(|n| n.live.is_some()).collect()
    }

    /// Nodes a reader can act on.
    pub fn interactive(&self) -> Vec<&NodeInfo> {
        self.nodes.iter().filter(|n| n.interactive()).collect()
    }

    /// Interactive nodes with no name: what the foundation gate rejects.
    pub fn unnamed_interactive(&self) -> Vec<&NodeInfo> {
        self.interactive()
            .into_iter()
            .filter(|n| !n.named())
            .collect()
    }
}

/// Run one frame headless with AccessKit on and return the tree. `run` draws into the central panel of a `size`d screen.
/// The first frame of a widget may differ from later ones (focus, animation), so `tree_after` runs more.
pub fn tree_of(run: impl FnMut(&mut Ui)) -> Vec<NodeInfo> {
    tree_after(1, egui::vec2(1280.0, 900.0), run)
}

/// Like `tree_of`, with `frames` frames run and a screen of `size`; the tree is the last frame's.
pub fn tree_after(frames: usize, size: egui::Vec2, mut run: impl FnMut(&mut Ui)) -> Vec<NodeInfo> {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut tree = Vec::new();
    for i in 0..frames.max(1) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(1.0 + i as f64 * 0.1),
            focused: true,
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| run(ui));
        });
        if let Some(update) = out.platform_output.accesskit_update {
            tree = describe_tree(&update);
        }
    }
    tree
}

/// Like `tree_after` for code that wants the whole `Context` (overlays such as dialogs and menus draw through it, not through a
/// panel's `Ui`).
pub fn tree_of_ctx(
    frames: usize,
    size: egui::Vec2,
    mut run: impl FnMut(&egui::Context),
) -> Vec<NodeInfo> {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut tree = Vec::new();
    for i in 0..frames.max(1) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(1.0 + i as f64 * 0.1),
            focused: true,
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| run(ctx));
        if let Some(update) = out.platform_output.accesskit_update {
            tree = describe_tree(&update);
        }
    }
    tree
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_lengths_count_utf8_bytes() {
        assert_eq!(character_lengths("aé€😀"), vec![1, 2, 3, 4]);
        assert!(character_lengths("").is_empty());
    }

    #[test]
    fn word_lengths_add_up_to_the_characters() {
        for s in ["", "hello world", "a  b", "  lead", "x_y z", "naïve café"] {
            let sum: usize = word_lengths(s).iter().map(|l| *l as usize).sum();
            assert_eq!(sum, s.chars().count(), "{s:?}");
        }
        assert_eq!(word_lengths("ab cd"), vec![3, 2]);
    }

    #[test]
    fn polite_announcements_are_rate_limited_and_newest_wins() {
        let mut l = LiveLimiter::default();
        l.say("one", Politeness::Polite, 0.0);
        assert_eq!(l.current().map(|c| c.1.as_str()), Some("one"));
        l.say("two", Politeness::Polite, 0.3);
        l.say("three", Politeness::Polite, 0.6);
        // Inside the second: still "one", with the newest text waiting.
        assert_eq!(l.current().map(|c| c.1.as_str()), Some("one"));
        assert!(l.has_pending());
        assert_eq!(l.tick(0.9).map(|c| c.1.as_str()), Some("one"));
        assert_eq!(l.tick(1.0).map(|c| c.1.as_str()), Some("three"));
        assert!(!l.has_pending());
    }

    #[test]
    fn assertive_announcements_go_through_at_once() {
        let mut l = LiveLimiter::default();
        l.say("quiet", Politeness::Polite, 0.0);
        l.say("failed", Politeness::Assertive, 0.1);
        let c = l.current().unwrap();
        assert_eq!((c.1.as_str(), c.2), ("failed", Politeness::Assertive));
    }

    #[test]
    fn the_live_id_alternates_so_equal_text_is_announced_again() {
        assert_ne!(live_id("x", 1), live_id("x", 2));
        assert_eq!(live_id("x", 1), live_id("x", 3));
    }

    #[test]
    fn a_node_with_text_runs_is_one_node_with_run_children() {
        let lines = vec!["héllo wörld".to_string(), "second line".to_string()];
        let nodes = tree_of(|ui| {
            let rect = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(200.0, 40.0));
            ui.allocate_rect(rect, egui::Sense::hover());
            text_runs(
                ui,
                Id::new("doc"),
                rect,
                accesskit::Role::Paragraph,
                "Doc",
                false,
                &lines,
            );
        });
        let tree = Tree { nodes };
        let doc = tree.one(accesskit::Role::Paragraph, "Doc");
        assert_eq!(doc.children.len(), 2);
        let runs: Vec<_> = doc.children.iter().filter_map(|c| tree.node(*c)).collect();
        assert!(runs.iter().all(|r| r.role == accesskit::Role::TextRun));
        assert_eq!(tree.text_of(doc), "héllo wörld\nsecond line");
    }

    #[test]
    fn the_root_window_takes_a_name() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            window_name(ctx, "bevy-ui");
            egui::CentralPanel::default().show(ctx, |_| {});
        });
        let tree = Tree::from_update(&out.platform_output.accesskit_update.unwrap());
        assert_eq!(
            tree.root().and_then(|r| r.name.as_deref()),
            Some("bevy-ui")
        );
    }

    #[test]
    fn assign_focus_moves_the_root_focus_to_a_present_node() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let target = Id::new("target");
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let r = ui.interact(
                    Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(10.0, 10.0)),
                    target,
                    egui::Sense::focusable_noninteractive(),
                );
                publish(ui.ctx(), r.id, accesskit::Role::Terminal, "T", |_| {});
            });
        });
        let mut update = out.platform_output.accesskit_update.unwrap();
        assign_focus(&mut update, target);
        assert_eq!(update.focus, node_id(target));
        // A node the tree lacks leaves the focus alone.
        let mut update2 = update.clone();
        update2.focus = node_id(egui::accesskit_root_id());
        assign_focus(&mut update2, Id::new("absent"));
        assert_eq!(update2.focus, node_id(egui::accesskit_root_id()));
    }
}
