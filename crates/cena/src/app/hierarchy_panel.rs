//! The Hierarchy tab, as in Unity's Hierarchy window: the scene on top, then its items and the groups the user makes,
//! in the user's order (nothing is grouped by itself). A click selects, Ctrl+click adds or takes out, Shift+click
//! picks the rows in between; a selected group stands for everything inside it. Double-click frames an item or
//! renames a group (F2 too), the eye hides a row (a group with all it holds), dragging rows moves them into, out of
//! and between groups, and the right-click menu has the rest.

use kit::{TREE_INDENT, TreeRow};

use super::*;
use crate::scene::hierarchy::Row;

/// Where the dragged rows would land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drop {
    /// The group they go into (`None`: the top of the scene).
    pub parent: Option<u32>,
    /// The row of `parent`'s children they go before, counted before the move.
    pub at: usize,
    /// The line drawn between rows (y, from x, to x), or the row drawn as the group they drop into.
    line: Option<(f32, f32, f32)>,
    into: Option<Rect>,
}

/// Width kept on the left of each row for its eye.
const EYE_W: f32 = 24.0;

/// What a row asked for this frame (applied after the rows are drawn).
#[derive(Clone, Copy, Debug)]
enum Act {
    Select(Node),
    Toggle(Node),
    Range(Node),
    Hide(Node),
    Frame(usize),
    Rename(u32),
    Open(u32),
    SelectLight(usize),
    Menu(MenuAct),
    Clear,
}

/// The right-click menu's entries.
#[derive(Clone, Copy, Debug)]
enum MenuAct {
    Copy,
    Paste,
    Rename,
    Duplicate,
    Delete,
    SelectChildren,
    CreateGroup,
    GroupSelection,
    Ungroup,
    Hide,
    Frame,
    ToFloor,
}

impl CenaApp {
    pub(super) fn hierarchy(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        let ctx = ui.ctx().clone();
        ui.add_space(8.0);
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui
                .add(Button::icon_only(Icon::FolderPlus).ghost().sm())
                .tooltip("Criar grupo (Ctrl+Shift+N)")
                .clicked()
            {
                acts.push(Act::Menu(MenuAct::CreateGroup));
            }
            ui.add(
                Input::new(&mut self.hierarchy_filter)
                    .sm()
                    .placeholder("Filtrar")
                    .icon(Icon::Search)
                    .width(ui.available_width() - 4.0)
                    .id_salt("cena-hier-filter"),
            );
        });
        ui.add_space(6.0);

        let filter = self.hierarchy_filter.trim().to_lowercase();
        let hidden = self.hidden_flags();
        // a selection made somewhere else (a click on the canvas) opens the groups around it and scrolls to it
        let active = self.sel();
        let reveal = if active != self.hierarchy_scroll {
            active
        } else {
            None
        };
        if let Some(i) = reveal {
            for g in self.tree().path_of(Node::Item(i)) {
                self.collapsed.remove(&g);
            }
        }
        let (rows, tinted, names): (Vec<Row>, HashSet<Node>, HashMap<Node, (String, usize)>) = {
            let tr = self.tree();
            let label = |n: Node| match n {
                Node::Item(i) => short_name(&self.items[i].sprite).to_owned(),
                Node::Group(g) => tr.group(g).map(|x| x.name.clone()).unwrap_or_default(),
            };
            let rows: Vec<Row> = if filter.is_empty() {
                tr.rows(&self.collapsed)
            } else {
                // a filter lists what matches, flat, as Unity's search does
                tr.order()
                    .into_iter()
                    .filter(|n| label(*n).to_lowercase().contains(&filter))
                    .map(|node| Row {
                        node,
                        depth: 0,
                        has_children: false,
                    })
                    .collect()
            };
            let mut tinted = HashSet::new();
            for n in &self.selection {
                if let Node::Group(g) = *n {
                    tinted.extend(tr.groups_in(g).into_iter().skip(1).map(Node::Group));
                    tinted.extend(tr.items_in(g).into_iter().map(Node::Item));
                }
            }
            let names = rows
                .iter()
                .map(|r| {
                    let count = match r.node {
                        Node::Group(g) => tr.items_in(g).len(),
                        Node::Item(_) => 0,
                    };
                    (r.node, (label(r.node), count))
                })
                .collect();
            (rows, tinted, names)
        };
        let group_hidden: HashMap<u32, bool> = {
            let tr = self.tree();
            self.groups
                .iter()
                .map(|g| (g.id, tr.group_hidden(g.id)))
                .collect()
        };
        let mods = ui.input(|i| i.modifiers);
        let dragging = self.hierarchy_drag.is_some();
        let drop = self.hierarchy_drop;
        self.hierarchy_rows.clear();
        let mut drawn: Vec<(Row, Rect)> = Vec::new();
        let mut scene_rect = Rect::NOTHING;
        let mut rest_rect = Rect::NOTHING;
        let mut renamed: Option<(u32, Option<String>)> = None;
        let menu = self.menu_state();

        let mut scroll = ScrollArea::vertical()
            .id_salt("cena-hier")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.hierarchy_to_top) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // the scene, Unity's top row: dropping on it moves rows to the top of the scene
            let title = if self.modified {
                format!("{} •", self.name)
            } else {
                self.name.clone()
            };
            let scene_row = TreeRow::new(title)
                .icon(Icon::Shapes)
                .lead(EYE_W)
                .tinted(drop.is_some_and(|d| d.into.is_some() && d.parent.is_none()))
                .id_salt("cena-hier-scene")
                .show(ui);
            scene_rect = scene_row.rect;
            if scene_row.row.clicked() && !mods.command && !mods.shift {
                acts.push(Act::Clear);
            }
            ContextMenu::new(&scene_row.row).width(240.0).show(|ui| {
                if let Some(a) = scene_menu(ui, &menu) {
                    acts.push(Act::Menu(a));
                }
            });

            for row in &rows {
                let node = row.node;
                let (label, count) = names.get(&node).cloned().unwrap_or_default();
                let (icon, note, muted, open) = match node {
                    Node::Item(i) => {
                        let it = &self.items[i];
                        let sprite = self.lib.sprite(it);
                        let icon = match sprite.map(|s| s.kind) {
                            Some(Kind::Backdrop) => Icon::Square,
                            Some(Kind::Object) => Icon::Box,
                            None => Icon::CircleAlert,
                        };
                        let mut note = Vec::new();
                        if sprite.is_some_and(|s| s.frames.len() > 1) {
                            note.push("anim".to_string());
                        }
                        if let Some((_, g)) = it.sprite.split_once('@') {
                            note.push(format!("{g}°"));
                        }
                        (
                            icon,
                            note.join(" · "),
                            hidden.get(i).copied().unwrap_or(false),
                            None,
                        )
                    }
                    Node::Group(g) => {
                        let open = !self.collapsed.contains(&g);
                        let icon = if open && row.has_children {
                            Icon::FolderOpen
                        } else {
                            Icon::Folder
                        };
                        let open = (row.has_children && filter.is_empty()).then_some(open);
                        (
                            icon,
                            count.to_string(),
                            group_hidden.get(&g).copied().unwrap_or(false),
                            open,
                        )
                    }
                };
                let selected = self.selection.contains(&node);
                let into_here = drop.is_some_and(|d| {
                    d.into.is_some() && matches!(node, Node::Group(g) if d.parent == Some(g))
                });
                let mut tree_row = TreeRow::new(label.clone())
                    .icon(icon)
                    .depth(row.depth + 1)
                    .open(open)
                    .selected(selected)
                    .tinted(tinted.contains(&node) || into_here)
                    .muted(muted)
                    .note(note)
                    .lead(EYE_W)
                    .id_salt(("cena-hier-row", node));
                if filter.is_empty() {
                    tree_row = tree_row.draggable();
                }
                let r = tree_row.show(ui);
                // only rows in sight: a capture script waits for (or skips) a row scrolled away
                if ui.clip_rect().contains(r.rect.center()) {
                    self.hierarchy_rows.push((node, r.rect));
                }
                drawn.push((*row, r.rect));
                if reveal.is_some_and(|i| node == Node::Item(i)) {
                    r.row.scroll_to_me(Some(Align::Center));
                }

                // the eye: its own setting, or a group around it that hides it
                let eye = Rect::from_center_size(
                    pos2(r.rect.left() + 12.0, r.rect.center().y),
                    vec2(18.0, 18.0),
                );
                let eye_resp = ui.interact(eye, r.row.id.with("eye"), Sense::click());
                let own = match node {
                    Node::Item(i) => self.items[i].hidden,
                    Node::Group(g) => self.groups.iter().any(|x| x.id == g && x.hidden),
                };
                let (eye_icon, eye_color) = if own {
                    (Icon::EyeOff, tk.muted_foreground)
                } else if muted {
                    (Icon::EyeOff, tk.muted_foreground.gamma_multiply(0.45))
                } else if eye_resp.hovered() || r.row.hovered() {
                    (Icon::Eye, tk.muted_foreground)
                } else {
                    (Icon::Eye, tk.muted_foreground.gamma_multiply(0.5))
                };
                kit::paint_icon(ui.painter(), eye.center(), eye_icon, 13.0, eye_color);
                let eye_resp = eye_resp.tooltip(if own { "Mostrar (H)" } else { "Esconder (H)" });

                // renaming a group: a field over its name
                if let Node::Group(g) = node
                    && let Some((id, text, focused)) = &mut self.renaming
                    && *id == g
                {
                    let field = Rect::from_min_max(
                        pos2(r.label_rect.left() - 5.0, r.rect.top() + 2.0),
                        pos2(r.rect.right() - 4.0, r.rect.bottom() - 2.0),
                    );
                    let edit_id = Id::unique(("cena-hier-rename", g));
                    // drawn over the row without taking room in the list (the rows below stay put), and as tall
                    // as the row: the theme's minimum height for fields is lowered here
                    let mut over = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(field)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    over.spacing_mut().interact_size.y = field.height();
                    let resp = over.add(
                        egui::TextEdit::singleline(text)
                            .id(edit_id)
                            .font(egui::FontId::proportional(12.5))
                            .text_color(tk.foreground)
                            .frame(
                                Frame::NONE
                                    .fill(tk.background)
                                    .stroke(Stroke::new(1.0, tk.ring))
                                    .corner_radius(4)
                                    .inner_margin(Margin::symmetric(4, 1)),
                            )
                            .desired_width(field.width()),
                    );
                    if !*focused {
                        resp.request_focus();
                        // the whole name selected, ready to be typed over
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), edit_id) {
                            let end = egui::text::CCursor::new(text.chars().count());
                            state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    end,
                                )));
                            state.store(ui.ctx(), edit_id);
                        }
                        *focused = true;
                    } else if resp.lost_focus() {
                        let cancel = ui.input(|i| i.key_pressed(Key::Escape));
                        renamed = Some((g, (!cancel).then(|| text.clone())));
                    }
                }

                if eye_resp.clicked() {
                    acts.push(Act::Hide(node));
                } else if r.chevron.as_ref().is_some_and(|c| c.clicked()) {
                    if let Node::Group(g) = node {
                        acts.push(Act::Open(g));
                    }
                } else if r.row.double_clicked() {
                    acts.push(match node {
                        Node::Item(i) => Act::Frame(i),
                        Node::Group(g) => Act::Rename(g),
                    });
                } else if r.row.clicked() {
                    acts.push(if mods.command {
                        Act::Toggle(node)
                    } else if mods.shift {
                        Act::Range(node)
                    } else {
                        Act::Select(node)
                    });
                }
                if r.row.secondary_clicked() && !selected {
                    // the menu acts on the row under the pointer when it is not part of the selection
                    self.select(Some(node));
                }
                if r.row.drag_started() && filter.is_empty() {
                    if !self.selection.contains(&node) {
                        self.select(Some(node));
                    }
                    self.hierarchy_drag = Some(self.tree().top_level(&self.selection));
                }
                ContextMenu::new(&r.row).width(240.0).show(|ui| {
                    if let Some(a) = row_menu(ui, &menu) {
                        acts.push(Act::Menu(a));
                    }
                });
            }

            // point lights (they are not items: they stay out of the groups)
            if !self.light.lights.is_empty() {
                ui.add_space(8.0);
                kit::sidebar_group_label(
                    ui,
                    &format!("Luzes pontuais · {}", self.light.lights.len()),
                );
                for (l, light) in self.light.lights.iter().enumerate() {
                    let c = light.color.srgb();
                    let r = TreeRow::new(format!("Luz {} · {}", l + 1, light.color.label()))
                        .icon(Icon::Lightbulb)
                        .icon_color(Color32::from_rgb(c[0], c[1], c[2]))
                        .lead(EYE_W)
                        .depth(1)
                        .selected(self.selected_light == Some(l))
                        .id_salt(("cena-hier-light", l))
                        .show(ui);
                    if r.row.clicked() {
                        acts.push(Act::SelectLight(l));
                    }
                }
            }

            // the empty space below: a click selects nothing, a drop goes to the end of the scene, and its menu
            // makes a group or pastes there
            let (rect, rest) = ui.allocate_exact_size(
                vec2(ui.available_width(), ui.available_height().max(40.0)),
                Sense::click(),
            );
            rest_rect = rect;
            if rest.clicked() {
                acts.push(Act::Clear);
            }
            if rest.secondary_clicked() {
                self.select(None);
            }
            ContextMenu::new(&rest).width(240.0).show(|ui| {
                if let Some(a) = scene_menu(ui, &menu) {
                    acts.push(Act::Menu(a));
                }
            });

            // while dragging rows: where they would land, and scrolling near the edges
            if dragging && let Some(p) = ctx.pointer_hover_pos() {
                let clip = ui.clip_rect();
                if p.y < clip.top() + 20.0 && p.y > clip.top() - 40.0 {
                    ui.scroll_with_delta(vec2(0.0, 6.0));
                    ctx.request_repaint();
                } else if p.y > clip.bottom() - 20.0 && p.y < clip.bottom() + 40.0 {
                    ui.scroll_with_delta(vec2(0.0, -6.0));
                    ctx.request_repaint();
                }
            }
        });

        if let Some((g, name)) = renamed {
            self.renaming = None;
            if let Some(name) = name {
                self.rename_group(g, &name);
            }
        }
        self.update_hierarchy_drop(ui, &drawn, scene_rect, rest_rect);
        if let Some(d) = self.hierarchy_drop {
            let painter = ui.painter();
            if let Some((y, x0, x1)) = d.line {
                painter.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(2.0, tk.primary));
                painter.circle_stroke(pos2(x0, y), 3.0, Stroke::new(1.5, tk.primary));
            }
            if let Some(r) = d.into {
                painter.rect_stroke(
                    r.shrink(0.5),
                    tk.radius_sm(),
                    Stroke::new(1.5, tk.primary),
                    egui::StrokeKind::Inside,
                );
            }
        }
        // the dragged rows follow the pointer as a label
        if let (Some(nodes), Some(p)) = (&self.hierarchy_drag, ctx.pointer_hover_pos())
            && ui.input(|i| i.pointer.primary_down())
        {
            let text_drag = match nodes[..] {
                [n] => names.get(&n).map(|(l, _)| l.clone()).unwrap_or_default(),
                _ => format!("{} itens", nodes.len()),
            };
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                Id::unique("cena-hier-drag"),
            ));
            let g = painter.layout_no_wrap(
                text_drag,
                egui::FontId::proportional(12.0),
                tk.popover_foreground,
            );
            let r = Rect::from_min_size(p + vec2(14.0, 6.0), g.size() + vec2(14.0, 8.0));
            painter.rect(
                r,
                tk.radius_sm(),
                tk.popover,
                Stroke::new(1.0, tk.border),
                egui::StrokeKind::Inside,
            );
            painter.galley(r.min + vec2(7.0, 4.0), g, tk.popover_foreground);
        }

        let visible: Vec<Node> = rows.iter().map(|r| r.node).collect();
        for a in acts {
            match a {
                Act::Select(n) => self.select(Some(n)),
                Act::Toggle(n) => self.toggle_pick(n),
                Act::Range(n) => match self.select_anchor {
                    Some(anchor) => {
                        self.selection = hierarchy::range(&visible, anchor, n);
                        self.selected_light = None;
                    }
                    None => self.select(Some(n)),
                },
                Act::Hide(n) => {
                    if self.selection.contains(&n) {
                        self.toggle_hidden_selection();
                    } else {
                        self.toggle_hidden(&[n]);
                    }
                }
                Act::Frame(i) => {
                    self.select(Some(Node::Item(i)));
                    self.focus_item(i);
                }
                Act::Rename(g) => {
                    let name = self
                        .groups
                        .iter()
                        .find(|x| x.id == g)
                        .map(|x| x.name.clone());
                    if let Some(name) = name {
                        self.renaming = Some((g, name, false));
                    }
                }
                Act::Open(g) => {
                    if !self.collapsed.remove(&g) {
                        self.collapsed.insert(g);
                    }
                }
                Act::SelectLight(l) => {
                    self.selection.clear();
                    self.selected_light = Some(l);
                    self.dirty = true;
                    self.focus_tab = Some(Tab::Light);
                }
                Act::Clear => self.select(None),
                Act::Menu(m) => self.menu_act(&ctx, m),
            }
        }
        self.hierarchy_scroll = self.sel();
    }

    /// Finds where the dragged rows would land under the pointer, and drops them when the button is released.
    fn update_hierarchy_drop(&mut self, ui: &Ui, rows: &[(Row, Rect)], scene: Rect, rest: Rect) {
        let Some(nodes) = self.hierarchy_drag.clone() else {
            self.hierarchy_drop = None;
            return;
        };
        let pointer = ui
            .ctx()
            .pointer_hover_pos()
            .or(ui.ctx().pointer_interact_pos());
        let drop = pointer.and_then(|p| {
            let t = self.tree();
            let indent =
                |depth: usize, r: Rect| r.left() + EYE_W + (depth + 1) as f32 * TREE_INDENT + 16.0;
            let at_end = |into: Option<Rect>, y: Option<(f32, f32, f32)>| Drop {
                parent: None,
                at: t.children(None).len(),
                line: y,
                into,
            };
            if scene.contains(p) {
                return Some(at_end(Some(scene), None));
            }
            if rest.contains(p) {
                let y = rows.last().map_or(scene.bottom(), |(_, r)| r.bottom());
                return Some(at_end(
                    None,
                    Some((y, indent(0, scene), scene.right() - 4.0)),
                ));
            }
            let (row, rect) = rows
                .iter()
                .find(|(_, r)| r.y_range().contains(p.y) && r.x_range().contains(p.x))?;
            let f = (p.y - rect.top()) / rect.height().max(1.0);
            let parent = t.parent(row.node);
            let index = t
                .children(parent)
                .iter()
                .position(|n| *n == row.node)
                .unwrap_or(0);
            let before = Drop {
                parent,
                at: index,
                line: Some((rect.top(), indent(row.depth, *rect), rect.right() - 4.0)),
                into: None,
            };
            let after = Drop {
                parent,
                at: index + 1,
                line: Some((rect.bottom(), indent(row.depth, *rect), rect.right() - 4.0)),
                into: None,
            };
            Some(match row.node {
                Node::Group(g) => {
                    let open_with_children = row.has_children && !self.collapsed.contains(&g);
                    if f < 0.25 {
                        before
                    } else if f > 0.75 && !open_with_children {
                        after
                    } else if f > 0.75 {
                        // under an open group: first inside it
                        Drop {
                            parent: Some(g),
                            at: 0,
                            line: Some((
                                rect.bottom(),
                                indent(row.depth + 1, *rect),
                                rect.right() - 4.0,
                            )),
                            into: None,
                        }
                    } else {
                        Drop {
                            parent: Some(g),
                            at: t.children(Some(g)).len(),
                            line: None,
                            into: Some(*rect),
                        }
                    }
                }
                Node::Item(_) => {
                    if f < 0.5 {
                        before
                    } else {
                        after
                    }
                }
            })
        });
        // a group never goes inside itself
        let drop = drop.filter(|d| {
            let t = self.tree();
            d.parent.is_none_or(|p| {
                !nodes.iter().any(
                    |n| matches!(*n, Node::Group(g) if g == p || t.is_inside(Node::Group(p), g)),
                )
            })
        });
        self.hierarchy_drop = drop;
        let (released, down) = ui.input(|i| (i.pointer.any_released(), i.pointer.primary_down()));
        if released || !down {
            self.hierarchy_drag = None;
            self.hierarchy_drop = None;
            if released && let Some(d) = drop {
                let before = self.snapshot();
                if hierarchy::move_nodes(&mut self.items, &mut self.groups, &nodes, d.parent, d.at)
                    && self.snapshot() != before
                {
                    self.push_undo(before);
                    if let Some(g) = d.parent {
                        self.collapsed.remove(&g);
                    }
                }
            }
        }
    }

    /// What the right-click menu needs to know about the selection.
    fn menu_state(&self) -> MenuState {
        let groups = self
            .selection
            .iter()
            .filter(|n| matches!(n, Node::Group(_)))
            .count();
        let all_hidden = !self.selection.is_empty()
            && self.selection.iter().all(|n| match *n {
                Node::Item(i) => self.items.get(i).is_some_and(|it| it.hidden),
                Node::Group(g) => self.groups.iter().any(|x| x.id == g && x.hidden),
            });
        MenuState {
            selected: !self.selection.is_empty(),
            groups,
            one_group: groups == 1 && self.selection.len() == 1,
            paste: self.clipboard.is_some(),
            all_hidden,
            items: !self.selected_items().is_empty(),
        }
    }

    fn menu_act(&mut self, ctx: &egui::Context, m: MenuAct) {
        match m {
            MenuAct::Copy => self.copy_selection(ctx),
            MenuAct::Paste => self.paste(None),
            MenuAct::Rename => {
                if let [Node::Group(g)] = self.selection[..]
                    && let Some(name) = self
                        .groups
                        .iter()
                        .find(|x| x.id == g)
                        .map(|x| x.name.clone())
                {
                    self.renaming = Some((g, name, false));
                }
            }
            MenuAct::Duplicate => self.duplicate_selection(),
            MenuAct::Delete => self.remove_selection(),
            MenuAct::SelectChildren => self.select_children(),
            MenuAct::CreateGroup => self.create_group(),
            MenuAct::GroupSelection => self.group_selection(),
            MenuAct::Ungroup => self.ungroup_selection(),
            MenuAct::Hide => self.toggle_hidden_selection(),
            MenuAct::Frame => {
                if let Some(i) = self.sel() {
                    self.focus_item(i);
                }
            }
            MenuAct::ToFloor => self.drop_selection(),
        }
    }

    /// The card the inspector shows for several selected items, or for a group.
    pub(super) fn multi_card(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        let picked = self.selected_items();
        let n = picked.len();
        let objects = |n: usize| {
            if n == 1 {
                "1 objeto".to_owned()
            } else {
                format!("{n} objetos")
            }
        };
        let (title, sub) = match self.selection[..] {
            [Node::Group(g)] => (
                self.groups
                    .iter()
                    .find(|x| x.id == g)
                    .map(|x| x.name.clone())
                    .unwrap_or_default(),
                format!("Grupo · {}", objects(n)),
            ),
            _ => (
                if n == 1 {
                    "1 objeto selecionado".to_owned()
                } else {
                    format!("{n} objetos selecionados")
                },
                "O que fizer aqui vale para todos".to_owned(),
            ),
        };
        let menu = self.menu_state();
        let mut act: Option<MenuAct> = None;
        let mut moved = [0i32; 3];
        Card::new().show(ui, |ui| {
            kit::card_header(ui, &title, sub);
            // the packs and kinds in the selection
            let mut packs: Vec<&str> = picked
                .iter()
                .map(|&i| self.items[i].pack.as_str())
                .collect();
            packs.sort_unstable();
            packs.dedup();
            ui.horizontal_wrapped(|ui| {
                for p in packs.iter().take(4) {
                    ui.add(Badge::new(*p).outline());
                }
                let hidden = self.hidden_flags();
                let off = picked
                    .iter()
                    .filter(|&&i| hidden.get(i).copied().unwrap_or(false))
                    .count();
                if off > 0 {
                    ui.add(Badge::new(format!("{off} escondidos")).secondary());
                }
            });
            ui.add_space(4.0);
            // x, y and height: the shared value, or "vários"; the buttons move them all
            for (k, name) in ["x", "y", "altura"].iter().enumerate() {
                let mut values: Vec<i32> = picked.iter().map(|&i| self.items[i].pos[k]).collect();
                values.sort_unstable();
                values.dedup();
                let shown = match values[..] {
                    [v] => v.to_string(),
                    [] => "—".to_owned(),
                    _ => "vários".to_owned(),
                };
                ui.horizontal(|ui| {
                    ui.label(text(*name, 13.0, Weight::Medium).color(tk.foreground));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(n > 0, Button::icon_only(Icon::Plus).outline().xs())
                            .clicked()
                        {
                            moved[k] += 1;
                        }
                        ui.label(text(shown, 13.0, Weight::Regular).color(tk.foreground));
                        if ui
                            .add_enabled(n > 0, Button::icon_only(Icon::Minus).outline().xs())
                            .clicked()
                        {
                            moved[k] -= 1;
                        }
                    });
                });
            }
            ui.add_space(4.0);
            ui.columns(2, |c| {
                if c[0]
                    .add_enabled(
                        menu.items,
                        Button::new("No chão")
                            .icon(Icon::ArrowDownToLine)
                            .outline()
                            .sm()
                            .full_width(),
                    )
                    .tooltip("Desce cada item até a base encostar no chão")
                    .clicked()
                {
                    act = Some(MenuAct::ToFloor);
                }
                if c[1]
                    .add(
                        Button::new("Duplicar")
                            .icon(Icon::Copy)
                            .outline()
                            .sm()
                            .full_width(),
                    )
                    .tooltip("Ctrl+D")
                    .clicked()
                {
                    act = Some(MenuAct::Duplicate);
                }
                let (label, icon) = if menu.all_hidden {
                    ("Mostrar", Icon::Eye)
                } else {
                    ("Esconder", Icon::EyeOff)
                };
                if c[0]
                    .add(Button::new(label).icon(icon).outline().sm().full_width())
                    .tooltip("H")
                    .clicked()
                {
                    act = Some(MenuAct::Hide);
                }
                if menu.groups > 0 {
                    if c[1]
                        .add(
                            Button::new("Desagrupar")
                                .icon(Icon::Ungroup)
                                .outline()
                                .sm()
                                .full_width(),
                        )
                        .tooltip("Ctrl+Shift+G")
                        .clicked()
                    {
                        act = Some(MenuAct::Ungroup);
                    }
                } else if c[1]
                    .add(
                        Button::new("Agrupar")
                            .icon(Icon::Group)
                            .outline()
                            .sm()
                            .full_width(),
                    )
                    .tooltip("Ctrl+G")
                    .clicked()
                {
                    act = Some(MenuAct::GroupSelection);
                }
            });
            if menu.one_group
                && ui
                    .add(
                        Button::new("Renomear")
                            .icon(Icon::Pencil)
                            .outline()
                            .sm()
                            .full_width(),
                    )
                    .tooltip("F2 ou clique duplo na hierarquia")
                    .clicked()
            {
                act = Some(MenuAct::Rename);
            }
            if ui
                .add(
                    Button::new("Excluir")
                        .icon(Icon::Trash2)
                        .destructive()
                        .sm()
                        .full_width(),
                )
                .tooltip("Del")
                .clicked()
            {
                act = Some(MenuAct::Delete);
            }
        });
        if moved != [0; 3] {
            self.move_selection(moved);
        }
        if let Some(a) = act {
            let ctx = ui.ctx().clone();
            self.menu_act(&ctx, a);
        }
    }
}

/// The selection, as the menus see it.
#[derive(Clone, Copy)]
struct MenuState {
    selected: bool,
    /// How many groups are selected.
    groups: usize,
    one_group: bool,
    paste: bool,
    all_hidden: bool,
    /// The selection holds at least one item.
    items: bool,
}

/// A menu entry, greyed out when it has nothing to act on.
fn entry(ui: &mut Ui, enabled: bool, item: MenuItem) -> bool {
    ui.add_enabled_ui(enabled, |ui| kit::menu_item(ui, item).clicked())
        .inner
}

/// A row's right-click menu, in Unity's spirit with what Cena can do.
fn row_menu(ui: &mut Ui, m: &MenuState) -> Option<MenuAct> {
    let mut out = None;
    let mut pick = |hit: bool, a: MenuAct| {
        if hit {
            out = Some(a);
        }
    };
    pick(
        entry(
            ui,
            m.selected,
            MenuItem::new("Copiar").icon(Icon::Copy).shortcut("Ctrl+C"),
        ),
        MenuAct::Copy,
    );
    pick(
        entry(
            ui,
            m.paste,
            MenuItem::new("Colar")
                .icon(Icon::ClipboardPaste)
                .shortcut("Ctrl+V"),
        ),
        MenuAct::Paste,
    );
    kit::menu_separator(ui);
    pick(
        entry(
            ui,
            m.one_group,
            MenuItem::new("Renomear").icon(Icon::Pencil).shortcut("F2"),
        ),
        MenuAct::Rename,
    );
    pick(
        entry(
            ui,
            m.selected,
            MenuItem::new("Duplicar")
                .icon(Icon::CopyPlus)
                .shortcut("Ctrl+D"),
        ),
        MenuAct::Duplicate,
    );
    pick(
        entry(
            ui,
            m.selected,
            MenuItem::new("Excluir")
                .icon(Icon::Trash2)
                .shortcut("Del")
                .destructive(),
        ),
        MenuAct::Delete,
    );
    kit::menu_separator(ui);
    pick(
        entry(
            ui,
            m.groups > 0,
            MenuItem::new("Selecionar filhos").icon(Icon::ListTree),
        ),
        MenuAct::SelectChildren,
    );
    kit::menu_separator(ui);
    pick(
        entry(
            ui,
            true,
            MenuItem::new("Criar grupo")
                .icon(Icon::FolderPlus)
                .shortcut("Ctrl+Shift+N"),
        ),
        MenuAct::CreateGroup,
    );
    pick(
        entry(
            ui,
            m.selected,
            MenuItem::new("Agrupar seleção")
                .icon(Icon::Group)
                .shortcut("Ctrl+G"),
        ),
        MenuAct::GroupSelection,
    );
    pick(
        entry(
            ui,
            m.groups > 0,
            MenuItem::new("Desagrupar")
                .icon(Icon::Ungroup)
                .shortcut("Ctrl+Shift+G"),
        ),
        MenuAct::Ungroup,
    );
    kit::menu_separator(ui);
    let (label, icon) = if m.all_hidden {
        ("Mostrar", Icon::Eye)
    } else {
        ("Esconder", Icon::EyeOff)
    };
    pick(
        entry(
            ui,
            m.selected,
            MenuItem::new(label).icon(icon).shortcut("H"),
        ),
        MenuAct::Hide,
    );
    pick(
        entry(ui, m.items, MenuItem::new("Enquadrar").icon(Icon::Scan)),
        MenuAct::Frame,
    );
    pick(
        entry(
            ui,
            m.items,
            MenuItem::new("Pôr no chão").icon(Icon::ArrowDownToLine),
        ),
        MenuAct::ToFloor,
    );
    out
}

/// The menu of the scene row and of the empty space: what can go at the top of the scene.
fn scene_menu(ui: &mut Ui, m: &MenuState) -> Option<MenuAct> {
    let mut out = None;
    if entry(
        ui,
        m.paste,
        MenuItem::new("Colar")
            .icon(Icon::ClipboardPaste)
            .shortcut("Ctrl+V"),
    ) {
        out = Some(MenuAct::Paste);
    }
    if entry(
        ui,
        true,
        MenuItem::new("Criar grupo")
            .icon(Icon::FolderPlus)
            .shortcut("Ctrl+Shift+N"),
    ) {
        out = Some(MenuAct::CreateGroup);
    }
    out
}
