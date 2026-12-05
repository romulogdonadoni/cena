//! The hierarchy: groups the user makes (nested, in any order, hidden as a whole) holding the scene's items, as in
//! Unity's Hierarchy window. Nothing here is fixed: a scene starts with every item at the top, and the user groups,
//! reorders and nests them.
//!
//! The items keep their place in `items` (the composition's order: on a depth tie the earlier item wins, so moving
//! an item in the hierarchy must not move it there). An item's group and its place among its siblings live in the
//! item itself (`Item::parent`, `Item::order`); a group's in the group. That keeps the hierarchy right through
//! everything else that edits `items`: a removed item leaves its group, a duplicate lands next to its original, and
//! undo restores both at once.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::Item;

/// A group of the hierarchy, made by the user. Saved in the scene file.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Group {
    /// Unique in the scene; items and groups inside point to it.
    pub id: u32,
    pub name: String,
    /// The group it is in (`None`: the top of the scene).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    /// Hides everything inside (the items keep their own `hidden`, which comes back when the group shows again).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Place among its siblings.
    #[serde(default)]
    pub order: i32,
}

/// A row of the hierarchy: an item (its index in `items`) or a group (its id).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Node {
    Item(usize),
    Group(u32),
}

/// A row as drawn: the node, how deep it is and whether it is a group with something inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub node: Node,
    pub depth: usize,
    pub has_children: bool,
}

/// What is copied (Ctrl+C) and pasted (Ctrl+V): the copied items and groups, a forest of their own (its roots have no
/// parent). It goes to the system clipboard as JSON too, so it can be pasted into another Cena window.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Clip {
    /// Tells a Cena clip apart from any other text on the clipboard.
    pub cena_clipboard: u32,
    pub items: Vec<Item>,
    #[serde(default)]
    pub groups: Vec<Group>,
}

impl Clip {
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// A clip from the system clipboard's text (`None` for any other text).
    pub fn from_text(text: &str) -> Option<Clip> {
        serde_json::from_str::<Clip>(text.trim())
            .ok()
            .filter(|c| c.cena_clipboard == 1 && (!c.items.is_empty() || !c.groups.is_empty()))
    }
}

/// The tree read from `items` and `groups`. A parent that does not exist (or that would loop) counts as the top.
pub struct Tree<'a> {
    items: &'a [Item],
    groups: &'a [Group],
    index: HashMap<u32, usize>,
    group_parent: Vec<Option<u32>>,
    item_parent: Vec<Option<u32>>,
    kids: HashMap<Option<u32>, Vec<Node>>,
}

impl<'a> Tree<'a> {
    pub fn new(items: &'a [Item], groups: &'a [Group]) -> Self {
        let mut index = HashMap::new();
        for (k, g) in groups.iter().enumerate() {
            index.entry(g.id).or_insert(k);
        }
        // a group's parent, unless it is missing or leads back to the group
        let group_parent: Vec<Option<u32>> = groups
            .iter()
            .enumerate()
            .map(|(k, g)| {
                let p = g.parent.filter(|p| index.contains_key(p))?;
                let mut seen = HashSet::from([k]);
                let mut at = Some(p);
                while let Some(id) = at {
                    let Some(&j) = index.get(&id) else { break };
                    if !seen.insert(j) {
                        return None;
                    }
                    at = groups[j].parent.filter(|p| index.contains_key(p));
                }
                Some(p)
            })
            .collect();
        let item_parent: Vec<Option<u32>> = items
            .iter()
            .map(|it| it.parent.filter(|p| index.contains_key(p)))
            .collect();
        let mut kids: HashMap<Option<u32>, Vec<Node>> = HashMap::new();
        for (k, g) in groups.iter().enumerate() {
            if index.get(&g.id) == Some(&k) {
                kids.entry(group_parent[k])
                    .or_default()
                    .push(Node::Group(g.id));
            }
        }
        for (i, p) in item_parent.iter().enumerate() {
            kids.entry(*p).or_default().push(Node::Item(i));
        }
        let key = |n: &Node| -> (bool, i32, u8, usize) {
            match *n {
                Node::Group(id) => {
                    let k = index[&id];
                    (false, groups[k].order, 0, k)
                }
                Node::Item(i) => (items[i].order.is_none(), items[i].order.unwrap_or(0), 1, i),
            }
        };
        for v in kids.values_mut() {
            v.sort_by_key(key);
        }
        Self {
            items,
            groups,
            index,
            group_parent,
            item_parent,
            kids,
        }
    }

    pub fn group(&self, id: u32) -> Option<&'a Group> {
        self.index.get(&id).map(|&k| &self.groups[k])
    }

    pub fn exists(&self, n: Node) -> bool {
        match n {
            Node::Item(i) => i < self.items.len(),
            Node::Group(g) => self.index.contains_key(&g),
        }
    }

    /// The nodes right inside `parent` (`None`: the top), in hierarchy order.
    pub fn children(&self, parent: Option<u32>) -> &[Node] {
        self.kids.get(&parent).map_or(&[], Vec::as_slice)
    }

    pub fn parent(&self, n: Node) -> Option<u32> {
        match n {
            Node::Item(i) => self.item_parent.get(i).copied().flatten(),
            Node::Group(g) => self.index.get(&g).and_then(|&k| self.group_parent[k]),
        }
    }

    /// `group` holds `n`, directly or further down.
    pub fn is_inside(&self, n: Node, group: u32) -> bool {
        let mut at = self.parent(n);
        let mut steps = 0;
        while let Some(p) = at {
            if p == group {
                return true;
            }
            steps += 1;
            if steps > self.groups.len() {
                break;
            }
            at = self.parent(Node::Group(p));
        }
        false
    }

    /// The rows to draw: everything under the top, depth first, skipping what is inside a collapsed group.
    pub fn rows(&self, collapsed: &HashSet<u32>) -> Vec<Row> {
        let mut out = Vec::new();
        self.walk(None, 0, collapsed, &mut out);
        out
    }

    fn walk(
        &self,
        parent: Option<u32>,
        depth: usize,
        collapsed: &HashSet<u32>,
        out: &mut Vec<Row>,
    ) {
        for &n in self.children(parent) {
            let has_children = matches!(n, Node::Group(g) if !self.children(Some(g)).is_empty());
            out.push(Row {
                node: n,
                depth,
                has_children,
            });
            if let Node::Group(g) = n
                && !collapsed.contains(&g)
            {
                self.walk(Some(g), depth + 1, collapsed, out);
            }
        }
    }

    /// Every node in hierarchy order, with every group open.
    pub fn order(&self) -> Vec<Node> {
        self.rows(&HashSet::new())
            .into_iter()
            .map(|r| r.node)
            .collect()
    }

    /// The items inside `group`, at any depth, in hierarchy order.
    pub fn items_in(&self, group: u32) -> Vec<usize> {
        // depth first, in order (`guard` stops a loop the parents could make)
        fn go(t: &Tree, g: u32, out: &mut Vec<usize>, guard: &mut usize) {
            *guard += 1;
            if *guard > t.groups.len() + 1 {
                return;
            }
            for &n in t.children(Some(g)) {
                match n {
                    Node::Item(i) => out.push(i),
                    Node::Group(h) => go(t, h, out, guard),
                }
            }
        }
        let mut out = Vec::new();
        go(self, group, &mut out, &mut 0);
        out
    }

    /// `group` and the groups inside it, at any depth.
    pub fn groups_in(&self, group: u32) -> Vec<u32> {
        let mut out = vec![group];
        let mut k = 0;
        while k < out.len() && out.len() <= self.groups.len() {
            for &n in self.children(Some(out[k])) {
                if let Node::Group(h) = n {
                    out.push(h);
                }
            }
            k += 1;
        }
        out
    }

    /// The items a selection stands for: the items picked, and everything inside the groups picked. In the order
    /// they were picked, each once.
    pub fn expand(&self, nodes: &[Node]) -> Vec<usize> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for &n in nodes {
            let list = match n {
                Node::Item(i) if i < self.items.len() => vec![i],
                Node::Item(_) => Vec::new(),
                Node::Group(g) => self.items_in(g),
            };
            for i in list {
                if seen.insert(i) {
                    out.push(i);
                }
            }
        }
        out
    }

    /// The picked nodes that are not inside another picked group (moving a group takes what is inside along), in
    /// hierarchy order, each once.
    pub fn top_level(&self, nodes: &[Node]) -> Vec<Node> {
        let picked_groups: HashSet<u32> = nodes
            .iter()
            .filter_map(|n| match n {
                Node::Group(g) => Some(*g),
                Node::Item(_) => None,
            })
            .collect();
        let picked: HashSet<Node> = nodes.iter().copied().filter(|n| self.exists(*n)).collect();
        self.order()
            .into_iter()
            .filter(|n| picked.contains(n) && !picked_groups.iter().any(|g| self.is_inside(*n, *g)))
            .collect()
    }

    /// Whether each item shows: its own `hidden` and every group around it.
    pub fn hidden_flags(&self) -> Vec<bool> {
        let mut memo: HashMap<u32, bool> = HashMap::new();
        let mut group_hidden = |g: u32| -> bool {
            if let Some(&h) = memo.get(&g) {
                return h;
            }
            let mut at = Some(g);
            let mut h = false;
            let mut steps = 0;
            while let Some(id) = at {
                if self.group(id).is_some_and(|x| x.hidden) {
                    h = true;
                    break;
                }
                steps += 1;
                if steps > self.groups.len() {
                    break;
                }
                at = self.parent(Node::Group(id));
            }
            memo.insert(g, h);
            h
        };
        self.items
            .iter()
            .enumerate()
            .map(|(i, it)| it.hidden || self.item_parent[i].is_some_and(&mut group_hidden))
            .collect()
    }

    /// A group (or a group around it) is hidden.
    pub fn group_hidden(&self, g: u32) -> bool {
        let mut at = Some(g);
        let mut steps = 0;
        while let Some(id) = at {
            if self.group(id).is_some_and(|x| x.hidden) {
                return true;
            }
            steps += 1;
            if steps > self.groups.len() {
                return false;
            }
            at = self.parent(Node::Group(id));
        }
        false
    }

    /// Where an item sits: its groups from the top down ("Banheiro / Pia").
    pub fn path_of(&self, n: Node) -> Vec<u32> {
        let mut out = Vec::new();
        let mut at = self.parent(n);
        while let Some(g) = at {
            if out.contains(&g) {
                break;
            }
            out.push(g);
            at = self.parent(Node::Group(g));
        }
        out.reverse();
        out
    }
}

/// Makes a hierarchy read from a file usable: a group id used twice keeps its first group, and a parent that does
/// not exist or loops back becomes the top. Returns `true` when something was fixed.
pub fn repair(items: &mut [Item], groups: &mut Vec<Group>) -> bool {
    let mut seen = HashSet::new();
    let before = groups.len();
    groups.retain(|g| seen.insert(g.id));
    let mut fixed = groups.len() != before;
    let resolved: Vec<Option<u32>> = {
        let t = Tree::new(items, groups);
        groups.iter().map(|g| t.parent(Node::Group(g.id))).collect()
    };
    for (g, p) in groups.iter_mut().zip(resolved) {
        if g.parent != p {
            g.parent = p;
            fixed = true;
        }
    }
    let ids: HashSet<u32> = groups.iter().map(|g| g.id).collect();
    for it in items.iter_mut() {
        if it.parent.is_some_and(|p| !ids.contains(&p)) {
            it.parent = None;
            fixed = true;
        }
    }
    fixed
}

/// An id no group has.
pub fn next_id(groups: &[Group]) -> u32 {
    groups.iter().map(|g| g.id).max().map_or(1, |m| m + 1)
}

/// "Grupo N", with the smallest N no group uses.
pub fn new_group_name(groups: &[Group]) -> String {
    (1..)
        .map(|n| format!("Grupo {n}"))
        .find(|name| !groups.iter().any(|g| g.name == *name))
        .unwrap_or_else(|| "Grupo".to_owned())
}

/// Puts `nodes`, in that order, right inside `parent`.
fn set_order(items: &mut [Item], groups: &mut [Group], parent: Option<u32>, nodes: &[Node]) {
    for (k, n) in nodes.iter().enumerate() {
        match *n {
            Node::Item(i) => {
                if let Some(it) = items.get_mut(i) {
                    it.parent = parent;
                    it.order = Some(k as i32);
                }
            }
            Node::Group(id) => {
                if let Some(g) = groups.iter_mut().find(|g| g.id == id) {
                    g.parent = parent;
                    g.order = k as i32;
                }
            }
        }
    }
}

/// A new empty group inside `parent`, at position `at` among what is there (past the end: last). Returns its id.
pub fn create_group(
    items: &mut [Item],
    groups: &mut Vec<Group>,
    parent: Option<u32>,
    at: usize,
    name: String,
) -> u32 {
    let parent = parent.filter(|p| groups.iter().any(|g| g.id == *p));
    let id = next_id(groups);
    let mut row = Tree::new(items, groups).children(parent).to_vec();
    groups.push(Group {
        id,
        name,
        parent,
        hidden: false,
        order: 0,
    });
    row.insert(at.min(row.len()), Node::Group(id));
    set_order(items, groups, parent, &row);
    id
}

/// Moves `nodes` (what is inside a moved group goes along) inside `parent`, where row `at` of its children was before
/// the move (as the drop line shows it). Refuses to put a group inside itself. Returns `false` when nothing moved.
pub fn move_nodes(
    items: &mut [Item],
    groups: &mut [Group],
    nodes: &[Node],
    parent: Option<u32>,
    at: usize,
) -> bool {
    let (moving, current) = {
        let t = Tree::new(items, groups);
        let moving = t.top_level(nodes);
        if moving.is_empty() {
            return false;
        }
        if let Some(p) = parent {
            if t.group(p).is_none() {
                return false;
            }
            let into_itself = moving
                .iter()
                .any(|n| matches!(*n, Node::Group(g) if g == p || t.is_inside(Node::Group(p), g)));
            if into_itself {
                return false;
            }
        }
        (moving, t.children(parent).to_vec())
    };
    let at = at.min(current.len());
    let before = current[..at].iter().filter(|n| moving.contains(n)).count();
    let mut row: Vec<Node> = current
        .into_iter()
        .filter(|n| !moving.contains(n))
        .collect();
    let at = (at - before).min(row.len());
    row.splice(at..at, moving.iter().copied());
    set_order(items, groups, parent, &row);
    true
}

/// Puts the picked nodes in a new group, made where the first of them was. Returns the group's id.
pub fn group_nodes(
    items: &mut [Item],
    groups: &mut Vec<Group>,
    nodes: &[Node],
    name: String,
) -> Option<u32> {
    let (top, parent, at) = {
        let t = Tree::new(items, groups);
        let top = t.top_level(nodes);
        let first = *top.first()?;
        let parent = t.parent(first);
        let at = t
            .children(parent)
            .iter()
            .position(|n| *n == first)
            .unwrap_or(0);
        (top, parent, at)
    };
    let id = create_group(items, groups, parent, at, name);
    move_nodes(items, groups, &top, Some(id), 0);
    Some(id)
}

/// Undoes a group: what was inside takes its place, in its order, and the group goes. Returns what was inside.
pub fn ungroup(items: &mut [Item], groups: &mut Vec<Group>, group: u32) -> Vec<Node> {
    let (parent, inside, mut row) = {
        let t = Tree::new(items, groups);
        if t.group(group).is_none() {
            return Vec::new();
        }
        let parent = t.parent(Node::Group(group));
        (
            parent,
            t.children(Some(group)).to_vec(),
            t.children(parent).to_vec(),
        )
    };
    let Some(pos) = row.iter().position(|n| *n == Node::Group(group)) else {
        return Vec::new();
    };
    row.splice(pos..=pos, inside.iter().copied());
    set_order(items, groups, parent, &row);
    groups.retain(|g| g.id != group);
    inside
}

/// Deletes the picked items and groups, with everything inside the groups. Returns how many items went.
pub fn delete(items: &mut Vec<Item>, groups: &mut Vec<Group>, nodes: &[Node]) -> usize {
    let (gone_items, gone_groups) = {
        let t = Tree::new(items, groups);
        let mut gi: Vec<usize> = Vec::new();
        let mut gg: HashSet<u32> = HashSet::new();
        for &n in nodes {
            match n {
                Node::Item(i) if i < items.len() => gi.push(i),
                Node::Item(_) => {}
                Node::Group(g) if t.group(g).is_some() => {
                    gg.extend(t.groups_in(g));
                    gi.extend(t.items_in(g));
                }
                Node::Group(_) => {}
            }
        }
        gi.sort_unstable();
        gi.dedup();
        (gi, gg)
    };
    groups.retain(|g| !gone_groups.contains(&g.id));
    for &i in gone_items.iter().rev() {
        items.remove(i);
    }
    gone_items.len()
}

/// A copy of the picked nodes (and of everything inside the picked groups).
pub fn copy(items: &[Item], groups: &[Group], nodes: &[Node]) -> Clip {
    let t = Tree::new(items, groups);
    let mut clip = Clip {
        cena_clipboard: 1,
        items: Vec::new(),
        groups: Vec::new(),
    };
    for (k, n) in t.top_level(nodes).into_iter().enumerate() {
        match n {
            Node::Item(i) => {
                let mut it = items[i].clone();
                it.parent = None;
                it.order = Some(k as i32);
                clip.items.push(it);
            }
            Node::Group(g) => {
                for h in t.groups_in(g) {
                    if let Some(gr) = t.group(h) {
                        let mut gr = gr.clone();
                        if h == g {
                            gr.parent = None;
                            gr.order = k as i32;
                        }
                        clip.groups.push(gr);
                    }
                }
                for i in t.items_in(g) {
                    clip.items.push(items[i].clone());
                }
            }
        }
    }
    clip
}

/// Adds a clip's items and groups to the scene, inside `parent`: at row `at` of its children, or last. Every item
/// moves by `offset` grid steps. The groups get new ids. Returns the clip's top nodes as they are now in the scene.
pub fn paste(
    items: &mut Vec<Item>,
    groups: &mut Vec<Group>,
    clip: &Clip,
    parent: Option<u32>,
    at: Option<usize>,
    offset: [i32; 3],
) -> Vec<Node> {
    let parent = parent.filter(|p| groups.iter().any(|g| g.id == *p));
    let mut ids: HashMap<u32, u32> = HashMap::new();
    let mut next = next_id(groups);
    for g in &clip.groups {
        ids.entry(g.id).or_insert_with(|| {
            next += 1;
            next - 1
        });
    }
    let clip_ids: HashSet<u32> = clip.groups.iter().map(|g| g.id).collect();
    // the clip's roots, in their order
    let mut roots: Vec<(i32, Node)> = Vec::new();
    for g in &clip.groups {
        let inner = g.parent.filter(|p| clip_ids.contains(p) && *p != g.id);
        let id = ids[&g.id];
        groups.push(Group {
            id,
            name: g.name.clone(),
            parent: inner.map(|p| ids[&p]).or(parent),
            hidden: g.hidden,
            order: g.order,
        });
        if inner.is_none() && !roots.iter().any(|(_, n)| *n == Node::Group(id)) {
            roots.push((g.order, Node::Group(id)));
        }
    }
    for it in &clip.items {
        let mut it = it.clone();
        for k in 0..3 {
            it.pos[k] += offset[k];
        }
        let inner = it.parent.filter(|p| clip_ids.contains(p));
        it.parent = inner.map(|p| ids[&p]).or(parent);
        let order = it.order.unwrap_or(i32::MAX);
        items.push(it);
        if inner.is_none() {
            roots.push((order, Node::Item(items.len() - 1)));
        }
    }
    roots.sort_by_key(|(o, n)| (*o, matches!(n, Node::Item(_))));
    let top: Vec<Node> = roots.into_iter().map(|(_, n)| n).collect();
    let mut row: Vec<Node> = Tree::new(items, groups)
        .children(parent)
        .iter()
        .copied()
        .filter(|n| !top.contains(n))
        .collect();
    let at = at.unwrap_or(row.len()).min(row.len());
    row.splice(at..at, top.iter().copied());
    set_order(items, groups, parent, &row);
    repair(items, groups);
    top
}

/// Duplicates the picked nodes: each copy right after its original, moved by `offset`. Returns the copies.
pub fn duplicate(
    items: &mut Vec<Item>,
    groups: &mut Vec<Group>,
    nodes: &[Node],
    offset: [i32; 3],
) -> Vec<Node> {
    let top = Tree::new(items, groups).top_level(nodes);
    let mut out = Vec::new();
    for n in top {
        let (clip, parent, at) = {
            let t = Tree::new(items, groups);
            let parent = t.parent(n);
            let at = t
                .children(parent)
                .iter()
                .position(|m| *m == n)
                .map_or(usize::MAX, |p| p + 1);
            (copy(items, groups, &[n]), parent, at)
        };
        let mut clip = clip;
        if let Some(g) = clip.groups.iter_mut().find(|g| g.parent.is_none()) {
            g.name = format!("{} (cópia)", g.name);
        }
        out.extend(paste(items, groups, &clip, parent, Some(at), offset));
    }
    out
}

/// The rows from `a` to `b`, both included, in the order drawn (Shift+click).
pub fn range(rows: &[Node], a: Node, b: Node) -> Vec<Node> {
    let (Some(i), Some(j)) = (
        rows.iter().position(|n| *n == a),
        rows.iter().position(|n| *n == b),
    ) else {
        return vec![b];
    };
    let (lo, hi) = if i <= j { (i, j) } else { (j, i) };
    let mut v = rows[lo..=hi].to_vec();
    // the clicked row last: it becomes the active one
    if i > j {
        v.reverse();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(n: usize) -> (Vec<Item>, Vec<Group>) {
        let items = (0..n)
            .map(|i| Item::fresh("P", format!("S{i}"), [i as i32, 0, 0]))
            .collect();
        (items, Vec::new())
    }

    fn names(items: &[Item], groups: &[Group]) -> Vec<String> {
        let t = Tree::new(items, groups);
        t.rows(&HashSet::new())
            .into_iter()
            .map(|r| {
                let name = match r.node {
                    Node::Item(i) => items[i].sprite.clone(),
                    Node::Group(g) => format!("[{}]", t.group(g).unwrap().name),
                };
                format!("{}{name}", "  ".repeat(r.depth))
            })
            .collect()
    }

    #[test]
    fn a_scene_without_groups_lists_its_items_in_the_order_they_were_added() {
        let (items, groups) = scene(3);
        assert_eq!(names(&items, &groups), ["S0", "S1", "S2"]);
    }

    #[test]
    fn grouping_and_nesting() {
        let (mut items, mut groups) = scene(5);
        let a = group_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(1), Node::Item(3)],
            "A".into(),
        )
        .unwrap();
        // the group takes the place of the first item; the items keep their relative order
        assert_eq!(
            names(&items, &groups),
            ["S0", "[A]", "  S1", "  S3", "S2", "S4"]
        );
        let b = group_nodes(
            &mut items,
            &mut groups,
            &[Node::Group(a), Node::Item(4)],
            "B".into(),
        )
        .unwrap();
        assert_eq!(
            names(&items, &groups),
            ["S0", "[B]", "  [A]", "    S1", "    S3", "  S4", "S2"]
        );
        let t = Tree::new(&items, &groups);
        assert_eq!(t.items_in(b), [1, 3, 4]);
        assert!(t.is_inside(Node::Item(3), b));
        assert_eq!(t.path_of(Node::Item(3)), [b, a]);
        // the item order in `items` (the composition's) does not change
        assert_eq!(
            items.iter().map(|i| i.pos[0]).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
    }

    #[test]
    fn ungroup_puts_the_contents_where_the_group_was() {
        let (mut items, mut groups) = scene(4);
        let a = group_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(1), Node::Item(2)],
            "A".into(),
        )
        .unwrap();
        let inside = ungroup(&mut items, &mut groups, a);
        assert_eq!(inside, [Node::Item(1), Node::Item(2)]);
        assert!(groups.is_empty());
        assert_eq!(names(&items, &groups), ["S0", "S1", "S2", "S3"]);
    }

    #[test]
    fn moving_in_and_out_and_reordering() {
        let (mut items, mut groups) = scene(4);
        let a = create_group(&mut items, &mut groups, None, 99, "A".into());
        assert_eq!(names(&items, &groups), ["S0", "S1", "S2", "S3", "[A]"]);
        // drop S3 and S0 into A
        assert!(move_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(3), Node::Item(0)],
            Some(a),
            0
        ));
        assert_eq!(names(&items, &groups), ["S1", "S2", "[A]", "  S0", "  S3"]);
        // S3 out again, to the top, before S1 (row 0 of the top)
        assert!(move_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(3)],
            None,
            0
        ));
        assert_eq!(names(&items, &groups), ["S3", "S1", "S2", "[A]", "  S0"]);
        // reorder at the top: S1 after S2 (the drop line under S2 is row 3 before the move)
        assert!(move_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(1)],
            None,
            3
        ));
        assert_eq!(names(&items, &groups), ["S3", "S2", "S1", "[A]", "  S0"]);
        // a group never goes inside itself
        let b = create_group(&mut items, &mut groups, Some(a), 0, "B".into());
        assert!(!move_nodes(
            &mut items,
            &mut groups,
            &[Node::Group(a)],
            Some(a),
            0
        ));
        assert!(!move_nodes(
            &mut items,
            &mut groups,
            &[Node::Group(a)],
            Some(b),
            0
        ));
        assert_eq!(
            names(&items, &groups),
            ["S3", "S2", "S1", "[A]", "  [B]", "  S0"]
        );
    }

    #[test]
    fn hiding_a_group_hides_everything_inside() {
        let (mut items, mut groups) = scene(3);
        let a = group_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(0), Node::Item(1)],
            "A".into(),
        )
        .unwrap();
        let b = group_nodes(&mut items, &mut groups, &[Node::Item(1)], "B".into()).unwrap();
        items[2].hidden = true;
        assert_eq!(
            Tree::new(&items, &groups).hidden_flags(),
            [false, false, true]
        );
        groups.iter_mut().find(|g| g.id == a).unwrap().hidden = true;
        let t = Tree::new(&items, &groups);
        assert_eq!(t.hidden_flags(), [true, true, true]);
        assert!(
            t.group_hidden(b),
            "a group inside a hidden one is hidden too"
        );
        // the items keep their own setting
        assert!(!items[0].hidden && !items[1].hidden);
    }

    #[test]
    fn a_selected_group_stands_for_everything_inside() {
        let (mut items, mut groups) = scene(4);
        let a = group_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(2), Node::Item(3)],
            "A".into(),
        )
        .unwrap();
        let t = Tree::new(&items, &groups);
        assert_eq!(
            t.expand(&[Node::Item(0), Node::Group(a), Node::Item(3)]),
            [0, 2, 3]
        );
        // an item inside a picked group is not picked twice
        assert_eq!(
            t.top_level(&[Node::Item(3), Node::Group(a), Node::Item(0)]),
            [Node::Item(0), Node::Group(a)]
        );
    }

    #[test]
    fn delete_takes_a_group_with_everything_inside() {
        let (mut items, mut groups) = scene(5);
        let a = group_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(1), Node::Item(2)],
            "A".into(),
        )
        .unwrap();
        group_nodes(&mut items, &mut groups, &[Node::Item(2)], "B".into()).unwrap();
        assert_eq!(
            delete(&mut items, &mut groups, &[Node::Group(a), Node::Item(4)]),
            3
        );
        assert!(groups.is_empty());
        assert_eq!(names(&items, &groups), ["S0", "S3"]);
    }

    #[test]
    fn duplicate_lands_next_to_the_original() {
        let (mut items, mut groups) = scene(3);
        let a = group_nodes(&mut items, &mut groups, &[Node::Item(1)], "A".into()).unwrap();
        let copies = duplicate(
            &mut items,
            &mut groups,
            &[Node::Item(0), Node::Group(a)],
            [2, 0, 0],
        );
        assert_eq!(copies.len(), 2);
        assert_eq!(
            names(&items, &groups),
            ["S0", "S0", "[A]", "  S1", "[A (cópia)]", "  S1", "S2"]
        );
        // the copies moved 2 steps; the new group has an id of its own
        assert_eq!(items[3].pos, [2, 0, 0]);
        assert_eq!(items[4].pos, [3, 0, 0]);
        assert_eq!(groups.len(), 2);
        assert_ne!(groups[0].id, groups[1].id);
        assert_eq!(items[4].parent, Some(groups[1].id));
    }

    #[test]
    fn copy_and_paste_through_the_clipboard_text() {
        let (mut items, mut groups) = scene(3);
        let a = group_nodes(
            &mut items,
            &mut groups,
            &[Node::Item(0), Node::Item(1)],
            "A".into(),
        )
        .unwrap();
        let b = group_nodes(&mut items, &mut groups, &[Node::Item(1)], "B".into()).unwrap();
        let clip = copy(&items, &groups, &[Node::Group(a)]);
        let text = clip.to_text();
        let back = Clip::from_text(&text).expect("a Cena clip");
        assert_eq!(back, clip);
        assert!(Clip::from_text("some other text").is_none());
        // into a scene of its own
        let (mut items2, mut groups2) = scene(1);
        let top = paste(&mut items2, &mut groups2, &back, None, None, [0, 0, 0]);
        assert_eq!(top.len(), 1);
        assert_eq!(
            names(&items2, &groups2),
            ["S0", "[A]", "  S0", "  [B]", "    S1"]
        );
        let _ = b;
    }

    #[test]
    fn a_broken_hierarchy_from_a_file_is_repaired() {
        let (mut items, _) = scene(3);
        let mut groups = vec![
            Group {
                id: 1,
                name: "A".into(),
                parent: Some(2),
                hidden: false,
                order: 0,
            },
            Group {
                id: 2,
                name: "B".into(),
                parent: Some(1),
                hidden: false,
                order: 1,
            },
            Group {
                id: 2,
                name: "B twice".into(),
                parent: None,
                hidden: false,
                order: 2,
            },
        ];
        items[0].parent = Some(9);
        items[1].parent = Some(1);
        assert!(repair(&mut items, &mut groups));
        assert_eq!(groups.len(), 2);
        assert_eq!(items[0].parent, None);
        // every node is reachable from the top again
        let t = Tree::new(&items, &groups);
        assert_eq!(t.order().len(), 5);
        assert!(!repair(&mut items, &mut groups), "nothing left to fix");
    }

    #[test]
    fn shift_click_picks_the_rows_between() {
        let rows = [Node::Item(0), Node::Group(1), Node::Item(1), Node::Item(2)];
        assert_eq!(
            range(&rows, Node::Item(0), Node::Item(1)),
            [Node::Item(0), Node::Group(1), Node::Item(1)]
        );
        assert_eq!(
            range(&rows, Node::Item(2), Node::Group(1)),
            [Node::Item(2), Node::Item(1), Node::Group(1)]
        );
    }
}
