//! The Library tab, as in Unity's Project window: a tree of the packs and their parts (objects and their groups, the
//! floor and wall pieces and theirs), and the sprites of the folder open in it as thumbnails, whose size the slider
//! at the bottom right sets (at its low end they become a list with a small icon and the name). A wide tab shows the
//! tree beside the sprites; a narrow one (docked in a side column) shows it above them, where it folds into a single
//! path line. Which one depends on the tab's own width, not the window's.

use kit::TreeRow;

use super::*;
use crate::pack::Pack;

/// The slider's starting place (thumbnails about as big as before the slider).
pub(super) const DEFAULT_ICON_SIZE: f32 = 0.2;
/// Below this the slider shows a list instead of thumbnails.
const LIST_BELOW: f32 = 0.06;
/// From this width on, the tab shows the tree beside the sprites.
const WIDE_FROM: f32 = 480.0;
const FOOTER_H: f32 = 30.0;
const LIST_ROW_H: f32 = 24.0;

/// Thumbnail side for a slider value.
fn thumb_side(v: f32) -> f32 {
    48.0 + ((v - LIST_BELOW) / (1.0 - LIST_BELOW)).clamp(0.0, 1.0) * 96.0
}

/// A pack's groups of one kind, in the pack's order, with how many sprites each has.
fn groups_of(pk: &Pack, kind: Kind) -> Vec<(String, usize)> {
    pk.groups()
        .into_iter()
        .filter_map(|g| {
            let n = pk
                .sprites
                .iter()
                .filter(|s| s.kind == kind && !s.variant && s.group == g)
                .count();
            (n > 0).then_some((g, n))
        })
        .collect()
}

fn count(pk: &Pack, kind: Option<Kind>) -> usize {
    pk.sprites
        .iter()
        .filter(|s| !s.variant && kind.is_none_or(|k| s.kind == k))
        .count()
}

/// How a pack's part is called in the tree.
fn part_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Object => "Objetos",
        Kind::Backdrop => "Piso e parede",
    }
}

/// The sprites to show: titled runs of (pack, sprite).
type Runs = Vec<(Option<String>, Vec<(usize, usize)>)>;

impl CenaApp {
    pub(super) fn library(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        if self.lib.packs.is_empty() {
            Frame::new()
                .inner_margin(Margin::same(12))
                .show(ui, |ui| self.library_empty(ui));
            return;
        }
        self.open_pack = self.open_pack.min(self.lib.packs.len() - 1);
        if self.lib_open.is_empty() {
            let name = self.lib.packs[self.open_pack].name.clone();
            self.lib_open.insert(name);
        }
        let full = ui.available_rect_before_wrap();
        ui.allocate_rect(full, Sense::hover());
        let wide = full.width() >= WIDE_FROM;

        // the bar on top: the library folder, the search, and the open pack's room
        let bar = Rect::from_min_size(full.min, vec2(full.width(), 48.0));
        let mut bar_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(bar.shrink2(vec2(10.0, 8.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        self.library_bar(&mut bar_ui, wide);
        let footer = Rect::from_min_max(pos2(full.left(), full.bottom() - FOOTER_H), full.max);
        let body = Rect::from_min_max(
            pos2(full.left(), bar.bottom()),
            pos2(full.right(), footer.top()),
        );
        ui.painter().hline(
            full.x_range(),
            body.top() + 0.5,
            Stroke::new(1.0, tk.border),
        );

        let runs = self.library_runs();
        let shown: usize = runs.iter().map(|(_, v)| v.len()).sum();
        let clicked: Option<(usize, usize)>;
        if wide {
            // the tree on the left, its divider draggable, the sprites on the right
            let max_w = (body.width() * 0.5).max(150.0);
            let tw = self.lib_tree_width.clamp(150.0, max_w);
            let tree = Rect::from_min_max(
                pos2(body.left(), body.top() + 1.0),
                pos2(body.left() + tw, body.bottom()),
            );
            ui.painter().rect_filled(tree, 0.0, tk.background);
            let mut tree_ui = ui.new_child(UiBuilder::new().max_rect(tree.shrink2(vec2(4.0, 6.0))));
            ScrollArea::vertical()
                .id_salt("cena-lib-tree")
                .auto_shrink([false, false])
                .show(&mut tree_ui, |ui| self.library_tree(ui));
            let split = Rect::from_min_max(
                pos2(tree.right(), body.top()),
                pos2(tree.right() + 1.0, body.bottom()),
            );
            let handle = ui.interact(
                split.expand2(vec2(3.0, 0.0)),
                Id::unique("cena-lib-split"),
                Sense::drag(),
            );
            if handle.dragged() {
                self.lib_tree_width = (tw + handle.drag_delta().x).clamp(150.0, max_w);
            }
            if handle.hovered() || handle.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            let line = if handle.dragged() {
                tk.primary
            } else if handle.hovered() {
                tk.ring
            } else {
                tk.border
            };
            ui.painter().rect_filled(split, 0.0, line);
            let grid = Rect::from_min_max(pos2(split.right(), body.top() + 1.0), body.max);
            let mut grid_ui =
                ui.new_child(UiBuilder::new().max_rect(grid.shrink2(vec2(10.0, 0.0))));
            clicked = self.sprite_area(&mut grid_ui, &runs);
        } else {
            // the path line on top folds the tree away; the tree takes up to 40% of the tab's height
            let head = Rect::from_min_size(
                pos2(body.left(), body.top() + 1.0),
                vec2(body.width(), 30.0),
            );
            let resp = ui.interact(head, Id::unique("cena-lib-fold"), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(head, 0.0, tk.accent);
            }
            let cy = head.center().y;
            kit::paint_icon(
                ui.painter(),
                pos2(head.left() + 16.0, cy),
                if self.lib_tree_shown {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                13.0,
                tk.muted_foreground,
            );
            kit::paint_icon(
                ui.painter(),
                pos2(head.left() + 34.0, cy),
                Icon::FolderTree,
                14.0,
                tk.muted_foreground,
            );
            let g = kit::galley_truncated(
                ui.painter(),
                self.library_path(),
                12.5,
                Weight::Medium,
                Color32::PLACEHOLDER,
                (head.width() - 56.0).max(20.0),
            );
            ui.painter().galley(
                pos2(head.left() + 48.0, cy - g.size().y / 2.0),
                g,
                tk.foreground,
            );
            let resp = resp.tooltip(if self.lib_tree_shown {
                "Esconder as pastas"
            } else {
                "Mostrar as pastas"
            });
            if resp.clicked() {
                self.lib_tree_shown = !self.lib_tree_shown;
            }
            let mut top = head.bottom();
            if self.lib_tree_shown {
                let h = (body.height() * 0.4)
                    .clamp(90.0, 320.0)
                    .min(body.height() - 30.0 - 80.0)
                    .max(60.0);
                let tree = Rect::from_min_size(pos2(body.left(), top), vec2(body.width(), h));
                ui.painter().rect_filled(tree, 0.0, tk.background);
                let mut tree_ui =
                    ui.new_child(UiBuilder::new().max_rect(tree.shrink2(vec2(4.0, 4.0))));
                ScrollArea::vertical()
                    .id_salt("cena-lib-tree")
                    .auto_shrink([false, false])
                    .show(&mut tree_ui, |ui| self.library_tree(ui));
                top = tree.bottom();
            }
            ui.painter()
                .hline(body.x_range(), top + 0.5, Stroke::new(1.0, tk.border));
            let grid = Rect::from_min_max(pos2(body.left(), top + 1.0), body.max);
            let mut grid_ui =
                ui.new_child(UiBuilder::new().max_rect(grid.shrink2(vec2(10.0, 0.0))));
            clicked = self.sprite_area(&mut grid_ui, &runs);
        }

        // the bottom bar: where we are and how many, and the thumbnail size
        ui.painter().rect_filled(footer, 0.0, tk.background);
        ui.painter().hline(
            footer.x_range(),
            footer.top() + 0.5,
            Stroke::new(1.0, tk.border),
        );
        let mut foot = ui.new_child(
            UiBuilder::new()
                .max_rect(footer.shrink2(vec2(12.0, 0.0)))
                .layout(Layout::right_to_left(Align::Center)),
        );
        foot.spacing_mut().item_spacing.x = 8.0;
        foot.add(
            Slider::new(&mut self.lib_icon_size, 0.0..=1.0).width(if wide { 120.0 } else { 88.0 }),
        )
        .tooltip("Tamanho das miniaturas (no mínimo, uma lista)");
        let list = self.lib_icon_size < LIST_BELOW;
        let (mark, _) = foot.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
        kit::paint_icon(
            foot.painter(),
            mark.center(),
            if list { Icon::List } else { Icon::LayoutGrid },
            13.0,
            tk.muted_foreground,
        );
        let word = if shown == 1 { "sprite" } else { "sprites" };
        let left = if wide {
            format!("{} · {shown} {word}", self.library_path())
        } else {
            format!("{shown} {word}")
        };
        let room = foot.available_width();
        let g = kit::galley_truncated(
            foot.painter(),
            left,
            12.0,
            Weight::Regular,
            Color32::PLACEHOLDER,
            room.max(10.0),
        );
        let (r, _) = foot.allocate_exact_size(vec2(room, footer.height()), Sense::hover());
        foot.painter().galley(
            pos2(r.left(), r.center().y - g.size().y / 2.0),
            g,
            tk.muted_foreground,
        );

        if let Some((p, s)) = clicked {
            let c = self.center;
            self.place(p, s, c);
        }
    }

    /// No library yet, or no pack in the folder picked.
    fn library_empty(&mut self, ui: &mut Ui) {
        Alert::new(if self.root.is_some() { "Nenhum pacote nesta pasta" } else { "Escolha a biblioteca" })
            .description("A biblioteca é uma pasta com um pacote por subpasta (pack.json, sprites e shadow_maps).")
            .icon(Icon::PackageOpen)
            .show(ui);
        ui.add_space(8.0);
        if ui
            .add(
                Button::new("Escolher pasta")
                    .icon(Icon::FolderOpen)
                    .full_width(),
            )
            .clicked()
        {
            self.pick_root();
        }
        for e in self.lib.errors.clone() {
            ui.add_space(6.0);
            Alert::new("Pacote com erro")
                .description(e)
                .icon(Icon::CircleAlert)
                .destructive()
                .show(ui);
        }
    }

    /// The top bar: the library folder, the search (in every pack) and "Abrir sala".
    fn library_bar(&mut self, ui: &mut Ui, wide: bool) {
        ui.spacing_mut().item_spacing.x = 6.0;
        let hint = match &self.root {
            Some(r) => format!("Pasta da biblioteca: {}", r.display()),
            None => "Escolher a pasta da biblioteca".into(),
        };
        if ui
            .add(Button::icon_only(Icon::Folder).ghost().sm())
            .tooltip(hint)
            .clicked()
        {
            self.pick_root();
        }
        let p = self.open_pack;
        let pack = self.lib.packs[p].name.clone();
        let room_w = if wide { 112.0 } else { 32.0 };
        ui.add(
            Input::new(&mut self.search)
                .sm()
                .icon(Icon::Search)
                .placeholder("Buscar sprite…")
                .width((ui.available_width() - room_w - 6.0).max(60.0))
                .id_salt("cena-busca"),
        );
        let room = if wide {
            Button::new("Abrir sala").icon(Icon::House).outline().sm()
        } else {
            Button::icon_only(Icon::House).outline().sm()
        };
        if ui
            .add(room)
            .tooltip(format!("Abrir sala: carrega a cena original de {pack}"))
            .clicked()
        {
            self.open_room(p);
        }
    }

    /// Where the library is, as a path ("Banheiro › Objetos › Vaso"), or the search.
    fn library_path(&self) -> String {
        if !self.search.trim().is_empty() {
            return format!("Busca “{}” em todos os pacotes", self.search.trim());
        }
        let pk = &self.lib.packs[self.open_pack];
        let kind_of = |g: &str| pk.sprites.iter().find(|s| s.group == g).map(|s| s.kind);
        match &self.lib_section {
            LibSection::All => pk.name.clone(),
            LibSection::Objects => format!("{} › {}", pk.name, part_label(Kind::Object)),
            LibSection::Backdrop => format!("{} › {}", pk.name, part_label(Kind::Backdrop)),
            LibSection::Group(g) => format!(
                "{} › {} › {}",
                pk.name,
                part_label(kind_of(g).unwrap_or(Kind::Object)),
                short_name(g)
            ),
        }
    }

    /// The tree: each pack, its objects and its floor and wall pieces, and their groups. Clicking opens the folder.
    fn library_tree(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut pick: Option<(usize, LibSection)> = None;
        let mut flip: Option<String> = None;
        let searching = !self.search.trim().is_empty();
        for (p, pk) in self.lib.packs.iter().enumerate() {
            let open = self.lib_open.contains(&pk.name);
            let here =
                |sec: &LibSection| !searching && self.open_pack == p && self.lib_section == *sec;
            let r = TreeRow::new(pk.name.clone())
                .icon(if open {
                    Icon::PackageOpen
                } else {
                    Icon::Package
                })
                .open(Some(open))
                .selected(here(&LibSection::All))
                .note(count(pk, None).to_string())
                .id_salt(("cena-lib-pack", p))
                .show(ui);
            if r.chevron.as_ref().is_some_and(|c| c.clicked()) {
                flip = Some(pk.name.clone());
            } else if r.row.clicked() {
                pick = Some((p, LibSection::All));
                if !open {
                    flip = Some(pk.name.clone());
                }
            }
            if !open {
                continue;
            }
            for (kind, part) in [
                (Kind::Object, LibSection::Objects),
                (Kind::Backdrop, LibSection::Backdrop),
            ] {
                let groups = groups_of(pk, kind);
                if groups.is_empty() {
                    continue;
                }
                let key = format!("{}/{}", pk.name, part_label(kind));
                let part_open = self.lib_open.contains(&key);
                let r = TreeRow::new(part_label(kind))
                    .icon(if part_open {
                        Icon::FolderOpen
                    } else {
                        Icon::Folder
                    })
                    .depth(1)
                    .open(Some(part_open))
                    .selected(here(&part))
                    .note(count(pk, Some(kind)).to_string())
                    .id_salt(("cena-lib-part", p, part_label(kind)))
                    .show(ui);
                if r.chevron.as_ref().is_some_and(|c| c.clicked()) {
                    flip = Some(key.clone());
                } else if r.row.clicked() {
                    pick = Some((p, part.clone()));
                }
                if !part_open {
                    continue;
                }
                for (g, n) in groups {
                    let sec = LibSection::Group(g.clone());
                    let r = TreeRow::new(short_name(&g))
                        .icon(Icon::Folder)
                        .depth(2)
                        .selected(here(&sec))
                        .note(n.to_string())
                        .id_salt(("cena-lib-group", p, g.as_str()))
                        .show(ui);
                    if r.row.clicked() {
                        pick = Some((p, sec));
                    }
                }
            }
        }
        if let Some(key) = flip
            && !self.lib_open.remove(&key)
        {
            self.lib_open.insert(key);
        }
        if let Some((p, sec)) = pick {
            self.open_pack = p;
            self.lib_section = sec;
            // picking a folder ends a search: the folder's sprites show
            self.search.clear();
        }
    }

    /// The sprites to show: the search's (every pack, by pack), or the open folder's (by group).
    fn library_runs(&self) -> Runs {
        let q = self.search.trim().to_lowercase();
        let visible = |s: &crate::pack::Sprite| !s.variant;
        if !q.is_empty() {
            return self
                .lib
                .packs
                .iter()
                .enumerate()
                .filter_map(|(p, pk)| {
                    let hits: Vec<(usize, usize)> = pk
                        .sprites
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| {
                            visible(s)
                                && (s.id.to_lowercase().contains(&q)
                                    || s.group.to_lowercase().contains(&q))
                        })
                        .map(|(s, _)| (p, s))
                        .collect();
                    (!hits.is_empty())
                        .then(|| (Some(format!("{} · {}", pk.name, hits.len())), hits))
                })
                .collect();
        }
        let p = self.open_pack;
        let pk = &self.lib.packs[p];
        let of = |kind: Kind, g: &str| -> Vec<(usize, usize)> {
            pk.sprites
                .iter()
                .enumerate()
                .filter(|(_, s)| visible(s) && s.kind == kind && s.group == g)
                .map(|(s, _)| (p, s))
                .collect()
        };
        let part = |kind: Kind| -> Runs {
            groups_of(pk, kind)
                .into_iter()
                .map(|(g, _)| {
                    (
                        Some(format!("{} · {}", short_name(&g), of(kind, &g).len())),
                        of(kind, &g),
                    )
                })
                .collect()
        };
        match &self.lib_section {
            LibSection::All => {
                let mut runs = part(Kind::Object);
                runs.extend(part(Kind::Backdrop));
                runs
            }
            LibSection::Objects => part(Kind::Object),
            LibSection::Backdrop => part(Kind::Backdrop),
            LibSection::Group(g) => {
                let mut v: Vec<(usize, usize)> = of(Kind::Object, g);
                v.extend(of(Kind::Backdrop, g));
                vec![(None, v)]
            }
        }
    }

    /// The sprites, as thumbnails or a list (the slider's low end). Returns the one clicked (it goes to the middle
    /// of the view); dragging one onto the scene places it there.
    fn sprite_area(&mut self, ui: &mut Ui, runs: &Runs) -> Option<(usize, usize)> {
        let tk = t(ui);
        let ctx = ui.ctx().clone();
        let list = self.lib_icon_size < LIST_BELOW;
        let side = thumb_side(self.lib_icon_size);
        let mut clicked = None;
        ScrollArea::vertical()
            .id_salt("cena-biblioteca")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                for e in self.lib.errors.clone() {
                    Alert::new("Pacote com erro")
                        .description(e)
                        .icon(Icon::CircleAlert)
                        .destructive()
                        .show(ui);
                    ui.add_space(6.0);
                }
                if runs.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        text("Nenhum sprite aqui", 13.0, Weight::Regular)
                            .color(tk.muted_foreground),
                    );
                }
                for (title, ids) in runs {
                    if let Some(title) = title {
                        kit::sidebar_group_label(ui, title);
                    }
                    if list {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for &(p, s) in ids {
                            if let Some(c) = self.sprite_row(ui, &ctx, &tk, p, s) {
                                clicked = Some(c);
                            }
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
                            for &(p, s) in ids {
                                if let Some(c) = self.sprite_tile(ui, &ctx, &tk, p, s, side) {
                                    clicked = Some(c);
                                }
                            }
                        });
                    }
                    ui.add_space(10.0);
                }
            });
        clicked
    }

    /// What every sprite tells on hover.
    fn sprite_tooltip(&self, p: usize, s: usize) -> String {
        let sp = &self.lib.packs[p].sprites[s];
        let where_text = if sp.kind == Kind::Backdrop {
            if sp.module.is_empty() {
                "piso/parede".to_owned()
            } else {
                format!("peça de módulo ({})", sp.module)
            }
        } else {
            format!("junto de {}", short_name(&sp.group))
        };
        format!(
            "{}\n{} × {} px · {where_text}\nArraste para a tela, ou clique para pôr no centro",
            short_name(&sp.id),
            sp.w,
            sp.h
        )
    }

    /// Paints sprite `s` of pack `p`, as big as fits in `area` (whole pixels when it is enlarged).
    fn paint_sprite(&mut self, ui: &Ui, ctx: &egui::Context, p: usize, s: usize, area: Rect) {
        let tex = self.thumb(ctx, p, s);
        let sp = &self.lib.packs[p].sprites[s];
        let fit = (area.width() / sp.w as f32).min(area.height() / sp.h as f32);
        let fit = if fit >= 1.0 { fit.floor() } else { fit };
        let r = Rect::from_center_size(area.center(), vec2(sp.w as f32, sp.h as f32) * fit);
        ui.painter().image(
            tex.id(),
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    fn sprite_tile(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        tk: &kit::tokens::Tokens,
        p: usize,
        s: usize,
        side: f32,
    ) -> Option<(usize, usize)> {
        let (cell, resp) = ui.allocate_exact_size(vec2(side, side + 18.0), Sense::click_and_drag());
        let tile = Rect::from_min_size(cell.min, vec2(side, side));
        let hot = resp.hovered() || self.fresh == Some((p, s));
        ui.painter()
            .rect_filled(tile, tk.radius_md(), if hot { tk.accent } else { tk.muted });
        self.paint_sprite(ui, ctx, p, s, tile.shrink(5.0));
        let name = short_name(&self.lib.packs[p].sprites[s].id).to_owned();
        let g = kit::galley_truncated(
            ui.painter(),
            name,
            11.0,
            Weight::Regular,
            Color32::PLACEHOLDER,
            side,
        );
        ui.painter().galley(
            pos2(tile.center().x - g.size().x / 2.0, tile.bottom() + 3.0),
            g,
            if hot {
                tk.foreground
            } else {
                tk.muted_foreground
            },
        );
        let resp = resp.tooltip(self.sprite_tooltip(p, s));
        if resp.drag_started() {
            self.fresh = Some((p, s));
        }
        resp.clicked().then_some((p, s))
    }

    fn sprite_row(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        tk: &kit::tokens::Tokens,
        p: usize,
        s: usize,
    ) -> Option<(usize, usize)> {
        let (row, resp) = ui.allocate_exact_size(
            vec2(ui.available_width(), LIST_ROW_H),
            Sense::click_and_drag(),
        );
        let hot = resp.hovered() || self.fresh == Some((p, s));
        if hot {
            ui.painter().rect_filled(row, tk.radius_sm(), tk.accent);
        }
        let icon = Rect::from_min_size(pos2(row.left() + 4.0, row.top() + 3.0), vec2(18.0, 18.0));
        ui.painter().rect_filled(icon, 3.0, tk.muted);
        self.paint_sprite(ui, ctx, p, s, icon.shrink(1.0));
        let sp = &self.lib.packs[p].sprites[s];
        let note = format!("{} × {}", sp.w, sp.h);
        let name = short_name(&sp.id).to_owned();
        let ng = ui.painter().layout_no_wrap(
            note,
            egui::FontId::proportional(11.0),
            tk.muted_foreground,
        );
        let room = (row.width() - 30.0 - ng.size().x - 14.0).max(10.0);
        let g = kit::galley_truncated(
            ui.painter(),
            name,
            12.5,
            Weight::Regular,
            Color32::PLACEHOLDER,
            room,
        );
        ui.painter().galley(
            pos2(row.left() + 30.0, row.center().y - g.size().y / 2.0),
            g,
            tk.foreground,
        );
        ui.painter().galley(
            pos2(
                row.right() - 6.0 - ng.size().x,
                row.center().y - ng.size().y / 2.0,
            ),
            ng,
            tk.muted_foreground,
        );
        let resp = resp.tooltip(self.sprite_tooltip(p, s));
        if resp.drag_started() {
            self.fresh = Some((p, s));
        }
        resp.clicked().then_some((p, s))
    }
}
