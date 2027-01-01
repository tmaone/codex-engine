//! The pane grid: binary split tree, ratios, min sizes, focus ring, adjacency, zoom, tabs
//! (§21.2; D31).

use ratatui::layout::Rect;

/// A pane identifier.
pub type PaneId = u32;

/// The minimum pane size (§21.2): 20×4; a split whose child would go below refuses to move.
pub const MIN_PANE_WIDTH: u16 = 20;
pub const MIN_PANE_HEIGHT: u16 = 4;

/// Which way a split divides its rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDir {
    /// first = left, second = right.
    Horizontal,
    /// first = top, second = bottom.
    Vertical,
}

/// A direction of movement on the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// The kind of a pane (§21.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneKind {
    /// The prompt pane (`input`): the only pane carrying a command.
    Prompt,
    /// A native view over the graph.
    Native,
    /// A hosted external TUI (§21.5).
    Host,
    /// A pinned micro-pane (a rule pane that left the dock).
    Micro,
}

/// Tabs of a pane leaf (§21.2: the tree, the ratios and each pane's cell path are state).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tabs {
    /// Tab titles; the first is the leaf's own view.
    pub titles: Vec<String>,
    /// The active tab index.
    pub active: usize,
}

impl Tabs {
    /// One tab with `title`.
    pub fn single(title: impl Into<String>) -> Self {
        Self {
            titles: vec![title.into()],
            active: 0,
        }
    }

    /// The active title.
    pub fn active_title(&self) -> &str {
        self.titles
            .get(self.active)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Next tab (wrapping).
    pub fn next(&mut self) {
        if !self.titles.is_empty() {
            self.active = (self.active + 1) % self.titles.len();
        }
    }
}

/// One pane: its kind and tabs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    pub id: PaneId,
    pub kind: PaneKind,
    pub tabs: Tabs,
}

/// A node of the split tree.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Leaf(PaneId),
    Split {
        dir: SplitDir,
        /// The share of `first` (0.0–1.0); the default is 0.5.
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

/// The workspace layout state.
#[derive(Debug, Clone)]
pub struct Workspace {
    root: Node,
    panes: std::collections::BTreeMap<PaneId, Pane>,
    focus: PaneId,
    zoomed: Option<PaneId>,
    next_id: PaneId,
    /// The pane whose border refused a resize (flashes; no layout change).
    pub flash: Option<PaneId>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    /// The starting layout: a native view on the left and the prompt pane on the right.
    pub fn new() -> Self {
        let mut panes = std::collections::BTreeMap::new();
        panes.insert(
            1,
            Pane {
                id: 1,
                kind: PaneKind::Native,
                tabs: Tabs::single("graph"),
            },
        );
        panes.insert(
            2,
            Pane {
                id: 2,
                kind: PaneKind::Prompt,
                tabs: Tabs::single("prompt"),
            },
        );
        Self {
            root: Node::Split {
                dir: SplitDir::Horizontal,
                ratio: 0.5,
                first: Box::new(Node::Leaf(1)),
                second: Box::new(Node::Leaf(2)),
            },
            panes,
            focus: 2,
            zoomed: None,
            next_id: 3,
            flash: None,
        }
    }

    /// The starting layout from `workspace.toml` (ORD-196): which of the two starter panes are
    /// open (`panes.graph`, `panes.prompt`) and the split direction (`layout.split`). With one
    /// pane open the root is that pane alone; with both the focus starts on the prompt (the
    /// default layout).
    pub fn from_panes(split: SplitDir, graph: bool, prompt: bool) -> Self {
        let mut panes = std::collections::BTreeMap::new();
        let mut next_id: PaneId = 1;
        let mut graph_id: Option<PaneId> = None;
        let mut prompt_id: Option<PaneId> = None;
        if graph {
            let id = next_id;
            next_id += 1;
            panes.insert(
                id,
                Pane {
                    id,
                    kind: PaneKind::Native,
                    tabs: Tabs::single("graph"),
                },
            );
            graph_id = Some(id);
        }
        if prompt {
            let id = next_id;
            next_id += 1;
            panes.insert(
                id,
                Pane {
                    id,
                    kind: PaneKind::Prompt,
                    tabs: Tabs::single("prompt"),
                },
            );
            prompt_id = Some(id);
        }
        let (root, focus) = match (graph_id, prompt_id) {
            (Some(graph), Some(prompt)) => (
                Node::Split {
                    dir: split,
                    ratio: 0.5,
                    first: Box::new(Node::Leaf(graph)),
                    second: Box::new(Node::Leaf(prompt)),
                },
                prompt,
            ),
            (Some(graph), None) => (Node::Leaf(graph), graph),
            (None, Some(prompt)) => (Node::Leaf(prompt), prompt),
            (None, None) => (Node::Leaf(1), 1),
        };
        Self {
            root,
            panes,
            focus,
            zoomed: None,
            next_id,
            flash: None,
        }
    }

    /// The pane map.
    pub fn panes(&self) -> &std::collections::BTreeMap<PaneId, Pane> {
        &self.panes
    }

    /// A pane by id.
    pub fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes.get(&id)
    }

    /// A pane mutably by id.
    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes.get_mut(&id)
    }

    /// The focused pane.
    pub fn focus(&self) -> PaneId {
        self.focus
    }

    /// The kind of the focused pane.
    pub fn focus_kind(&self) -> PaneKind {
        self.panes
            .get(&self.focus)
            .map(|pane| pane.kind)
            .unwrap_or(PaneKind::Native)
    }

    /// The zoomed pane, when the grid is zoomed.
    pub fn zoomed(&self) -> Option<PaneId> {
        self.zoomed
    }

    /// The root node.
    pub fn root(&self) -> &Node {
        &self.root
    }

    /// Add a pane of `kind` with `title` (not yet placed in the tree).
    pub fn add_pane(&mut self, kind: PaneKind, title: impl Into<String>) -> PaneId {
        let id = self.next_id;
        self.next_id += 1;
        self.panes.insert(
            id,
            Pane {
                id,
                kind,
                tabs: Tabs::single(title),
            },
        );
        id
    }

    /// Split the focused pane along `dir`, giving the new pane `kind` (the new pane takes focus).
    pub fn split_focused(&mut self, dir: SplitDir, kind: PaneKind, title: &str) -> PaneId {
        let target = self.zoomed.take().unwrap_or(self.focus);
        let new_id = self.add_pane(kind, title);
        let root = std::mem::replace(&mut self.root, Node::Leaf(target));
        let (root, inserted) = split_leaf(root, target, dir, 0.5, new_id);
        self.root = root;
        if inserted {
            self.focus = new_id;
        } else {
            self.panes.remove(&new_id);
            self.next_id -= 1;
        }
        new_id
    }

    /// Close the focused pane (never the last one; the prompt is closed only with another pane).
    pub fn close_focused(&mut self) -> bool {
        if self.panes.len() <= 1 {
            return false;
        }
        let target = self.focus;
        let root = std::mem::replace(&mut self.root, Node::Leaf(target));
        match remove_leaf(root, target) {
            Some(new_root) => {
                self.root = new_root;
                self.panes.remove(&target);
                if self.zoomed == Some(target) {
                    self.zoomed = None;
                }
                // focus the first leaf in reading order
                if let Some(first) = self.order().into_iter().next() {
                    self.focus = first;
                }
                true
            }
            None => false,
        }
    }

    /// Focus `id`, whenever it is a live pane. Any focus change unzooms (§21.2).
    pub fn set_focus(&mut self, id: PaneId) -> bool {
        if self.panes.contains_key(&id) {
            if self.focus != id {
                self.zoomed = None;
            }
            self.focus = id;
            true
        } else {
            false
        }
    }

    /// The panes in reading order (depth-first leaves).
    pub fn order(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        collect_leaves(&self.root, &mut out);
        out
    }

    /// Next pane in reading order (wrapping).
    pub fn focus_next(&mut self) {
        let order = self.order();
        if let Some(index) = order.iter().position(|id| *id == self.focus) {
            let next = order[(index + 1) % order.len()];
            self.set_focus(next);
        }
    }

    /// Previous pane in reading order (wrapping).
    pub fn focus_prev(&mut self) {
        let order = self.order();
        if let Some(index) = order.iter().position(|id| *id == self.focus) {
            let prev = order[(index + order.len() - 1) % order.len()];
            self.set_focus(prev);
        }
    }

    /// Focus the neighbour in `dir` by adjacency: the pane whose edge is nearest in that
    /// direction (§21.2), not a fixed order.
    pub fn focus_dir(&mut self, area: Rect, dir: Direction) -> bool {
        let rects = self.rects(area);
        let Some(current) = rect_of(&rects, self.focus) else {
            return false;
        };
        let mut best: Option<(u16, PaneId)> = None;
        for (id, rect) in &rects {
            if *id == self.focus {
                continue;
            }
            let (distance, overlaps) = match dir {
                Direction::Left => {
                    if rect.x + rect.width <= current.x {
                        (
                            current.x - (rect.x + rect.width),
                            ranges_overlap(rect.y, rect.height, current.y, current.height),
                        )
                    } else {
                        continue;
                    }
                }
                Direction::Right => {
                    if rect.x >= current.x + current.width {
                        (
                            rect.x - (current.x + current.width),
                            ranges_overlap(rect.y, rect.height, current.y, current.height),
                        )
                    } else {
                        continue;
                    }
                }
                Direction::Up => {
                    if rect.y + rect.height <= current.y {
                        (
                            current.y - (rect.y + rect.height),
                            ranges_overlap(rect.x, rect.width, current.x, current.width),
                        )
                    } else {
                        continue;
                    }
                }
                Direction::Down => {
                    if rect.y >= current.y + current.height {
                        (
                            rect.y - (current.y + current.height),
                            ranges_overlap(rect.x, rect.width, current.x, current.width),
                        )
                    } else {
                        continue;
                    }
                }
            };
            let score = distance.saturating_mul(2) + if overlaps { 0 } else { 100 };
            if best.is_none_or(|(best_score, _)| score < best_score) {
                best = Some((score, *id));
            }
        }
        if let Some((_, id)) = best {
            self.set_focus(id)
        } else {
            false
        }
    }

    /// Toggle zoom on the focused pane; any focus change restores the tree (§21.2).
    pub fn zoom_toggle(&mut self) {
        if self.zoomed == Some(self.focus) {
            self.zoomed = None;
        } else {
            self.zoomed = Some(self.focus);
        }
    }

    /// Resize the focused pane's parent split by `delta` in the direction's axis; refuses and
    /// sets `flash` when a child would go below the 20×4 minimum (§21.2).
    pub fn resize_focused(&mut self, area: Rect, axis: Direction, delta: f32) -> bool {
        let target = self.focus;
        let dir = match axis {
            Direction::Left | Direction::Right => SplitDir::Horizontal,
            Direction::Up | Direction::Down => SplitDir::Vertical,
        };
        let sign = match axis {
            Direction::Left | Direction::Up => -1.0,
            Direction::Right | Direction::Down => 1.0,
        };
        let step = sign * delta;
        let mut moved = false;
        let mut refused = false;
        self.root = adjust_split(
            std::mem::replace(&mut self.root, Node::Leaf(target)),
            target,
            dir,
            step,
            area,
            &mut moved,
            &mut refused,
        );
        if refused {
            self.flash = Some(target);
            false
        } else {
            self.flash = None;
            moved
        }
    }

    /// The pane rectangles inside `area` (zoom gives the focused pane the whole grid).
    pub fn rects(&self, area: Rect) -> Vec<(PaneId, Rect)> {
        if let Some(zoomed) = self.zoomed {
            return vec![(zoomed, area)];
        }
        let mut out = Vec::new();
        layout_node(&self.root, area, &mut out);
        out
    }
}

fn collect_leaves(node: &Node, out: &mut Vec<PaneId>) {
    match node {
        Node::Leaf(id) => out.push(*id),
        Node::Split { first, second, .. } => {
            collect_leaves(first, out);
            collect_leaves(second, out);
        }
    }
}

fn layout_node(node: &Node, area: Rect, out: &mut Vec<(PaneId, Rect)>) {
    match node {
        Node::Leaf(id) => out.push((*id, area)),
        Node::Split {
            dir,
            ratio,
            first,
            second,
        } => {
            let ratio = ratio.clamp(0.05, 0.95);
            let (first_area, second_area) = match dir {
                SplitDir::Horizontal => {
                    let first_width = ((f32::from(area.width)) * ratio).round() as u16;
                    let first_width = first_width.min(area.width);
                    (
                        Rect {
                            x: area.x,
                            y: area.y,
                            width: first_width,
                            height: area.height,
                        },
                        Rect {
                            x: area.x + first_width,
                            y: area.y,
                            width: area.width.saturating_sub(first_width),
                            height: area.height,
                        },
                    )
                }
                SplitDir::Vertical => {
                    let first_height = ((f32::from(area.height)) * ratio).round() as u16;
                    let first_height = first_height.min(area.height);
                    (
                        Rect {
                            x: area.x,
                            y: area.y,
                            width: area.width,
                            height: first_height,
                        },
                        Rect {
                            x: area.x,
                            y: area.y + first_height,
                            width: area.width,
                            height: area.height.saturating_sub(first_height),
                        },
                    )
                }
            };
            layout_node(first, first_area, out);
            layout_node(second, second_area, out);
        }
    }
}

fn rect_of(rects: &[(PaneId, Rect)], id: PaneId) -> Option<Rect> {
    rects
        .iter()
        .find(|(pane, _)| *pane == id)
        .map(|(_, rect)| *rect)
}

fn ranges_overlap(a_start: u16, a_len: u16, b_start: u16, b_len: u16) -> bool {
    a_start < b_start + b_len && b_start < a_start + a_len
}

/// Insert a split above `target`.
fn split_leaf(
    node: Node,
    target: PaneId,
    dir: SplitDir,
    ratio: f32,
    new_id: PaneId,
) -> (Node, bool) {
    match node {
        Node::Leaf(id) if id == target => (
            Node::Split {
                dir,
                ratio,
                first: Box::new(Node::Leaf(target)),
                second: Box::new(Node::Leaf(new_id)),
            },
            true,
        ),
        Node::Leaf(id) => (Node::Leaf(id), false),
        Node::Split {
            dir: node_dir,
            ratio: node_ratio,
            first,
            second,
        } => {
            let (new_first, a) = split_leaf(*first, target, dir, ratio, new_id);
            if a {
                return (
                    Node::Split {
                        dir: node_dir,
                        ratio: node_ratio,
                        first: Box::new(new_first),
                        second,
                    },
                    true,
                );
            }
            let (new_second, b) = split_leaf(*second, target, dir, ratio, new_id);
            (
                Node::Split {
                    dir: node_dir,
                    ratio: node_ratio,
                    first: Box::new(new_first),
                    second: Box::new(new_second),
                },
                b,
            )
        }
    }
}

/// Remove the leaf `target`, collapsing its parent split.
fn remove_leaf(node: Node, target: PaneId) -> Option<Node> {
    match node {
        Node::Leaf(id) => {
            if id == target {
                None
            } else {
                Some(Node::Leaf(id))
            }
        }
        Node::Split {
            dir,
            ratio,
            first,
            second,
        } => {
            if contains_leaf(&first, target) {
                match remove_leaf(*first, target) {
                    Some(new_first) => Some(Node::Split {
                        dir,
                        ratio,
                        first: Box::new(new_first),
                        second,
                    }),
                    None => Some(*second),
                }
            } else if contains_leaf(&second, target) {
                match remove_leaf(*second, target) {
                    Some(new_second) => Some(Node::Split {
                        dir,
                        ratio,
                        first,
                        second: Box::new(new_second),
                    }),
                    None => Some(*first),
                }
            } else {
                Some(Node::Split {
                    dir,
                    ratio,
                    first,
                    second,
                })
            }
        }
    }
}

fn contains_leaf(node: &Node, id: PaneId) -> bool {
    match node {
        Node::Leaf(leaf) => *leaf == id,
        Node::Split { first, second, .. } => contains_leaf(first, id) || contains_leaf(second, id),
    }
}

/// Adjust the nearest ancestor split on the focused leaf's axis by `delta_ratio`, enforcing the
/// 20×4 minimum on both children.
#[allow(clippy::too_many_arguments)]
fn adjust_split(
    node: Node,
    target: PaneId,
    dir: SplitDir,
    delta_ratio: f32,
    area: Rect,
    moved: &mut bool,
    refused: &mut bool,
) -> Node {
    match node {
        Node::Leaf(id) => Node::Leaf(id),
        Node::Split {
            dir: node_dir,
            ratio,
            first,
            second,
        } => {
            // first: recurse into the child that contains the target
            if contains_leaf(&first, target) {
                let is_leaf_child = matches!(*first, Node::Leaf(_));
                if is_leaf_child && node_dir == dir {
                    let (first_rect, second_rect) = split_rects(area, node_dir, ratio);
                    let (total, min) = match dir {
                        SplitDir::Horizontal => (first_rect.width, MIN_PANE_WIDTH),
                        SplitDir::Vertical => (first_rect.height, MIN_PANE_HEIGHT),
                    };
                    let new_ratio = (ratio + delta_ratio).clamp(0.05, 0.95);
                    let (a, b) = split_rects(area, node_dir, new_ratio);
                    let a_min = match dir {
                        SplitDir::Horizontal => a.width >= min && a.height >= MIN_PANE_HEIGHT,
                        SplitDir::Vertical => a.height >= min && a.width >= MIN_PANE_WIDTH,
                    };
                    let b_min = match dir {
                        SplitDir::Horizontal => b.width >= min && b.height >= MIN_PANE_HEIGHT,
                        SplitDir::Vertical => b.height >= min && b.width >= MIN_PANE_WIDTH,
                    };
                    let _ = (first_rect, second_rect, total);
                    if a_min && b_min {
                        *moved = true;
                        return Node::Split {
                            dir: node_dir,
                            ratio: new_ratio,
                            first,
                            second,
                        };
                    }
                    *refused = true;
                    return Node::Split {
                        dir: node_dir,
                        ratio,
                        first,
                        second,
                    };
                }
                let child_area = if dir == node_dir {
                    let (a, b) = split_rects(area, node_dir, ratio);
                    if child_is_first(&first, target) { a } else { b }
                } else {
                    area
                };
                let new_first =
                    adjust_split(*first, target, dir, delta_ratio, child_area, moved, refused);
                return Node::Split {
                    dir: node_dir,
                    ratio,
                    first: Box::new(new_first),
                    second,
                };
            }
            let child_area = if dir == node_dir {
                let (a, b) = split_rects(area, node_dir, ratio);
                if child_is_first(&second, target) {
                    a
                } else {
                    b
                }
            } else {
                area
            };
            let new_second = adjust_split(
                *second,
                target,
                dir,
                delta_ratio,
                child_area,
                moved,
                refused,
            );
            Node::Split {
                dir: node_dir,
                ratio,
                first,
                second: Box::new(new_second),
            }
        }
    }
}

fn child_is_first(node: &Node, target: PaneId) -> bool {
    contains_leaf(node, target)
}

fn split_rects(area: Rect, dir: SplitDir, ratio: f32) -> (Rect, Rect) {
    let ratio = ratio.clamp(0.05, 0.95);
    match dir {
        SplitDir::Horizontal => {
            let w = ((f32::from(area.width)) * ratio).round() as u16;
            (
                Rect {
                    x: area.x,
                    y: area.y,
                    width: w.min(area.width),
                    height: area.height,
                },
                Rect {
                    x: area.x + w,
                    y: area.y,
                    width: area.width.saturating_sub(w),
                    height: area.height,
                },
            )
        }
        SplitDir::Vertical => {
            let h = ((f32::from(area.height)) * ratio).round() as u16;
            (
                Rect {
                    x: area.x,
                    y: area.y,
                    width: area.width,
                    height: h.min(area.height),
                },
                Rect {
                    x: area.x,
                    y: area.y + h,
                    width: area.width,
                    height: area.height.saturating_sub(h),
                },
            )
        }
    }
}
