//! App shell: header (which is the title bar), sprite library, composition canvas, inspector,
//! shortcuts and the screen-capture mode.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Align, Color32, ColorImage, Frame, Id, Key, KeyboardShortcut, Layout, Margin, Modifiers,
    PointerButton, Pos2, Rect, RectAlign, ScrollArea, Sense, Shape, Stroke, TextureHandle,
    TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use kit::capture::{Capture, Tick};
use kit::prelude::*;
use kit::{ContextMenu, MenuItem, Popover, ThemeConfig, ThemeMode, ToolButton, Weight, text};
use serde::{Deserialize, Serialize};

use crate::docking::{MAIN_DOCK, Maximized, Tab};
use crate::scene::{self, Library, Item, MapKind};
use crate::gizmo::{self, Handle, Gizmo};
use crate::light::{self, LightColor, Lighting, LitImage, PointLight, Preset};
use crate::composite::{Composite, Options};
use crate::pack::Kind;

const HEADER_H: f32 = 52.0;
const STATUS_H: f32 = 30.0;
const CELL: f32 = 60.0;
const ZOOM_MAX: i32 = 16;
/// Animation frames whose composition and lit image are kept (the candle loops over 12).
const MEMO_FRAMES: usize = 32;
pub const DEFAULT_SIZE: [f32; 2] = [1440.0, 900.0];
pub const MIN_SIZE: [f32; 2] = [1040.0, 640.0];


/// Point light being dragged: starting position and pointer (grid pixels).
struct LightDrag {
    light: usize,
    pos0: [f64; 3],
    pointer0: [f64; 2],
}

/// Item being dragged on the canvas: where it started (grid position and pointer in grid pixels).
struct Drag {
    item: usize,
    pos0: [i32; 3],
    pointer0: [f64; 2],
    before: Vec<Item>,
    /// Gizmo handle being dragged (`None` = the sprite itself: free on the floor; Shift = height).
    handle: Option<Handle>,
}

/// Actions on the selected item (floating bar, right-click menu and inspector).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    RotateRight,
    RotateLeft,
    Duplicate,
    ToFloor,
    Remove,
}

/// Key of the "Reiniciar" action in the update toast.
const UPDATE_ACTION: &str = "cena-update-restart";

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct CenaApp {
    theme: ThemeMode,
    root: Option<PathBuf>,
    file: Option<PathBuf>,
    zoom: i32,
    map: MapKind,
    object_shadows: bool,
    open_pack: usize,
    light: Lighting,
    /// Tab to bring to the front on the next frame (L, place light, screen capture).
    #[serde(skip)]
    focus_tab: Option<Tab>,
    #[serde(skip)]
    hierarchy_filter: String,
    #[serde(skip)]
    lib: Library,
    #[serde(skip)]
    search: String,
    #[serde(skip)]
    name: String,
    #[serde(skip)]
    items: Vec<Item>,
    #[serde(skip)]
    sel: Option<usize>,
    #[serde(skip)]
    undo: Vec<Vec<Item>>,
    #[serde(skip)]
    redo: Vec<Vec<Item>>,
    #[serde(skip)]
    modified: bool,
    #[serde(skip)]
    composite: Composite,
    #[serde(skip)]
    missing_list: Vec<usize>,
    #[serde(skip)]
    dirty: bool,
    #[serde(skip)]
    image_dirty: bool,
    #[serde(skip)]
    tex: Option<TextureHandle>,
    #[serde(skip)]
    thumbs: HashMap<(usize, usize), TextureHandle>,
    #[serde(skip)]
    outline: Vec<(i32, i32, bool)>,
    /// Which selection the cached outline belongs to (`None` = needs recomputing).
    #[serde(skip)]
    outline_of: Option<Option<usize>>,
    #[serde(skip)]
    center: [f64; 2],
    #[serde(skip)]
    fit_view: bool,
    #[serde(skip)]
    drag: Option<Drag>,
    /// Screen capture: keeps the simulated drag going (with no button pressed it would end on the 1st frame).
    #[serde(skip)]
    pinned_drag: bool,
    #[serde(skip)]
    fresh: Option<(usize, usize)>,
    #[serde(skip)]
    pointer: Option<[f64; 2]>,
    #[serde(skip)]
    wheel: f32,
    #[serde(skip)]
    capture: Option<Capture>,
    /// Automatic updates (only in an installed copy).
    #[serde(skip)]
    updater: Option<crate::update::Updater>,
    /// The downloaded version already announced in a toast.
    #[serde(skip)]
    announced_update: Option<String>,
    #[serde(skip)]
    lit_image: Option<LitImage>,
    #[serde(skip)]
    light_cache: light::Cache,
    #[serde(skip)]
    light_dirty: bool,
    /// Identifies the current composition: the edit count plus the frame of each animated item. The light caches are
    /// keyed by it, so an animation that loops finds its earlier frames already computed.
    #[serde(skip)]
    serial: u64,
    /// Counts the edits that change the composition (anything but an animation frame).
    #[serde(skip)]
    layout_version: u64,
    /// Compositions of the frames already seen since the last edit (newest at the end).
    #[serde(skip)]
    composite_memo: Vec<(u64, Composite, Vec<usize>)>,
    /// Lit images already computed: (composition, lighting signature) -> image.
    #[serde(skip)]
    lit_memo: Vec<((u64, u64), LitImage)>,
    /// Clicking on the canvas places a point light.
    #[serde(skip)]
    placing_light: bool,
    #[serde(skip)]
    selected_light: Option<usize>,
    #[serde(skip)]
    light_drag: Option<LightDrag>,
    /// Scrolls the panel to the end on the next frame (screen capture).
    #[serde(skip)]
    scroll_to_end: bool,
    /// Scrolls the inspector to the selected item's "Objeto" card on the next frame (screen capture).
    #[serde(skip)]
    scroll_to_object_card: bool,
    /// An object-settings control is being dragged (a single "undo" per drag).
    #[serde(skip)]
    settings_drag: bool,
    /// The items as currently composed (hidden ones drop out, animated ones become the current frame).
    #[serde(skip)]
    effective_items: Vec<Item>,
    /// Frame of each animated item in the last composition (a change means composing again).
    #[serde(skip)]
    anim_signature: Vec<u16>,
    /// There is an animated item in the scene.
    #[serde(skip)]
    animated: bool,
    /// Plays the animations (candle). When stopped, it stays on frame 0.
    animate: bool,
    /// Moving an item snaps it to the grid (the Scene toolbar's snap): module pieces to their module, the rest to `snap_steps`.
    snap: bool,
    /// Snap of the items without a module, in grid steps (1 = the finest the grid has).
    snap_steps: i32,
    /// Floor grid over the whole room (off: it only shows around an item while it is dragged).
    grid: bool,
    /// How strong the floor grid's lines are (1 = as drawn by default).
    grid_opacity: f32,
    /// The snap and grid settings below their toolbar buttons are showing.
    #[serde(skip)]
    snap_open: bool,
    #[serde(skip)]
    grid_open: bool,
    /// Where each toolbar button was drawn on the last frame (capture scripts click them).
    #[serde(skip)]
    toolbar_rects: Vec<(ToolbarControl, Rect)>,
    /// Animation time (seconds); screen capture pins the frame.
    #[serde(skip)]
    t_anim: Option<f64>,
    /// Dockable tabs (Scene, Library, Hierarchy, Inspector, Light).
    #[serde(default = "crate::docking::default_layout")]
    docked: egui_stack::Docked<crate::docking::Tab>,
    /// Tab filling the main window's whole dock area (double-click on its title, as in Unity); the layout is
    /// untouched and comes back as it was. Not saved: a restart opens the normal layout.
    #[serde(skip)]
    maximized: Option<Maximized>,
    /// Maximize or restore, asked during this frame (tab title double-click, its menu, Shift+Space).
    #[serde(skip)]
    maximize_request: Option<Tab>,
    /// The main window tab under the pointer on the last frame (Shift+Space maximizes it).
    #[serde(skip)]
    hovered_tab: Option<Tab>,
    /// Where each main window tab's title and body were drawn on the last frame (capture scripts click them).
    #[serde(skip)]
    tab_titles: Vec<(Tab, Rect)>,
    #[serde(skip)]
    tab_bodies: Vec<(Tab, Rect)>,
    /// Pointer and key input a capture step plays, one entry per frame (see `raw_input_hook`).
    #[serde(skip)]
    script: std::collections::VecDeque<Scripted>,
    /// Scripted pointer position, and when the current `Scripted::Hold` ends.
    #[serde(skip)]
    script_pointer: Pos2,
    #[serde(skip)]
    script_hold: Option<f64>,
    /// Which composite pixels show the floor (for the floor grid), and the composition they were found in.
    #[serde(skip)]
    floor_mask: Option<((u64, [i32; 4]), Vec<bool>)>,
    /// The last selection the hierarchy has already shown (selecting on the canvas scrolls the hierarchy to the item).
    #[serde(skip)]
    hierarchy_scroll: Option<usize>,
}

impl Default for CenaApp {
    fn default() -> Self {
        Self {
            theme: ThemeMode::default(),
            root: None,
            file: None,
            zoom: 3,
            map: MapKind::Final,
            object_shadows: true,
            open_pack: 0,
            light: Lighting::default(),
            focus_tab: None,
            hierarchy_filter: String::new(),
            lib: Library::default(),
            search: String::new(),
            name: "Cena nova".into(),
            items: Vec::new(),
            sel: None,
            undo: Vec::new(),
            redo: Vec::new(),
            modified: false,
            composite: Composite::empty(),
            missing_list: Vec::new(),
            dirty: true,
            image_dirty: true,
            tex: None,
            thumbs: HashMap::new(),
            outline: Vec::new(),
            outline_of: None,
            center: [0.0, 0.0],
            fit_view: true,
            drag: None,
            pinned_drag: false,
            fresh: None,
            pointer: None,
            wheel: 0.0,
            capture: None,
            updater: None,
            announced_update: None,
            lit_image: None,
            light_cache: light::Cache::default(),
            light_dirty: true,
            serial: 0,
            layout_version: 0,
            composite_memo: Vec::new(),
            lit_memo: Vec::new(),
            placing_light: false,
            selected_light: None,
            light_drag: None,
            scroll_to_end: false,
            scroll_to_object_card: false,
            settings_drag: false,
            effective_items: Vec::new(),
            anim_signature: Vec::new(),
            animated: false,
            animate: true,
            snap: true,
            snap_steps: 1,
            grid: false,
            grid_opacity: 1.0,
            snap_open: false,
            grid_open: false,
            toolbar_rects: Vec::new(),
            t_anim: None,
            docked: crate::docking::default_layout(),
            maximized: None,
            maximize_request: None,
            hovered_tab: None,
            tab_titles: Vec::new(),
            tab_bodies: Vec::new(),
            script: std::collections::VecDeque::new(),
            script_pointer: Pos2::ZERO,
            script_hold: None,
            floor_mask: None,
            hierarchy_scroll: None,
        }
    }
}

/// The buttons of the Scene tab's toolbar (capture scripts click them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarControl {
    Map,
    Snap,
    SnapSettings,
    Grid,
    GridSettings,
    Light,
    ObjectShadows,
    Animation,
}

/// One frame of input played by a capture step (real pointer and key events, so a screen shows what the user's own
/// clicks do).
#[derive(Clone, Copy, Debug)]
enum Scripted {
    /// Moves the pointer to the middle of a main window tab's title (waits until it has been drawn).
    ToTitle(Tab),
    /// Moves the pointer to the middle of a main window tab's body.
    ToBody(Tab),
    /// Moves the pointer to the middle of a button of the Scene tab's toolbar.
    ToControl(ToolbarControl),
    /// Presses and releases the primary button. A hidden window paints about every 0.1 s, so each click takes one
    /// frame: two clicks on consecutive frames make a double-click well inside egui's 0.3 s.
    Click,
    /// Presses and releases the secondary button (opens a context menu).
    RightClick,
    /// Presses or releases the primary button (a drag in between).
    Press,
    Release,
    /// Moves the pointer by this many points.
    MoveBy(egui::Vec2),
    /// Turns the wheel by this many points (negative scrolls down).
    Wheel(f32),
    /// Presses and releases Shift+Space.
    ShiftSpace,
    /// The pointer leaves the window (no hover left on the screenshot).
    Gone,
    /// Waits this many seconds (lets hover fades and repaints settle before the screenshot).
    Hold(f64),
}

impl Scripted {
    fn double_click_title(tab: Tab) -> [Scripted; 4] {
        use Scripted::*;
        [ToTitle(tab), Click, Click, Hold(0.1)]
    }

    /// The pointer leaves and the screen settles: the capture waits for this before its screenshot.
    const SETTLE: [Scripted; 2] = [Scripted::Gone, Scripted::Hold(0.5)];
}

/// Screens walked through with `CENA_CAPTURE=<folder>` (the library comes from `CENA_LIBRARY`).
type CaptureStep = (&'static str, fn(&mut CenaApp, &egui::Context));

/// With `CENA_SHOT_SCENE=<file.cena.json>` the capture is a single screen, `01_scene.bmp`: that scene in the dark
/// theme and the default layout, with the object `CENA_SHOT_SELECT=<sprite>` selected if given.
fn shot_scene_steps() -> Option<Vec<CaptureStep>> {
    fn shot_scene(app: &mut CenaApp, ctx: &egui::Context) {
        app.theme = ThemeMode::Dark;
        ctx.set_theme(ThemeMode::Dark.preference());
        if let Some(path) = std::env::var_os("CENA_SHOT_SCENE")
            && let Ok(file) = scene::open_file(std::path::Path::new(&path))
        {
            app.name = file.name;
            app.items = file.items;
            app.light = file.lighting.unwrap_or_default();
            app.light_dirty = true;
            if let Some(p) = app.items.first().and_then(|i| app.lib.pack(&i.pack)) {
                app.open_pack = p;
            }
        }
        app.sel = std::env::var("CENA_SHOT_SELECT")
            .ok()
            .and_then(|sprite| app.items.iter().position(|i| i.sprite == sprite));
        app.docked = crate::docking::default_layout();
        app.maximized = None;
        app.dirty = true;
        app.fit_view = true;
    }
    std::env::var_os("CENA_SHOT_SCENE").map(|_| vec![("scene", shot_scene as fn(&mut CenaApp, &egui::Context))])
}

fn capture_steps() -> Vec<CaptureStep> {
    fn room(app: &mut CenaApp, ctx: &egui::Context, mode: ThemeMode, pack: &str, map: MapKind) {
        app.theme = mode;
        ctx.set_theme(mode.preference());
        if let Some(p) = app.lib.pack(pack) {
            app.open_room(p);
        }
        app.map = map;
        app.image_dirty = true;
        app.drag = None;
        app.pinned_drag = false;
        app.docked = crate::docking::default_layout();
        app.maximized = None;
        app.snap = true;
        app.snap_steps = 1;
        app.grid = false;
        app.grid_opacity = 1.0;
        app.snap_open = false;
        app.grid_open = false;
        app.object_shadows = true;
        app.animate = true;
        app.toolbar_rects.clear();
        app.tab_titles.clear();
        app.tab_bodies.clear();
        app.t_anim = None;
        app.light = Lighting::default();
        app.light_dirty = true;
        app.selected_light = None;
        app.scroll_to_end = false;
        app.scroll_to_object_card = false;
        app.sel = None;
        egui::Popup::close_all(ctx);
    }
    /// Places the animated candle on the floor, at `pos` (grid steps from the room corner).
    fn add_candle(app: &mut CenaApp, pos: [i32; 3]) {
        app.items.push(Item::fresh("Vela", "R_Vela", pos));
        app.dirty = true;
    }
    /// Simulates the selected item being dragged by `handle`, already moved `d` steps.
    fn pull(app: &mut CenaApp, handle: Handle, d: [i32; 3]) {
        if let Some(s) = app.sel {
            let before = app.items.clone();
            let pos0 = app.items[s].pos;
            for k in 0..3 {
                app.items[s].pos[k] += d[k];
            }
            app.drag = Some(Drag {
                item: s,
                pos0,
                pointer0: [0.0, 0.0],
                before,
                handle: Some(handle),
            });
            app.pinned_drag = true;
            app.dirty = true;
        }
    }
    fn select(app: &mut CenaApp, sprite: &str) {
        // accepts the already rotated object ("R_Board@90")
        app.sel = app.items.iter().position(|i| {
            i.sprite == sprite || i.sprite.split_once('@').is_some_and(|(b, _)| b == sprite)
        });
        app.dirty = true;
    }
    /// Zooms the view in on the selected item.
    fn focus(app: &mut CenaApp, zoom: i32) {
        if let Some(s) = app.sel
            && let Some((p, si)) = app.lib.resolve(&app.items[s])
        {
            let pk = &app.lib.packs[p];
            let sp = &pk.sprites[si];
            let (gx, gy, _, _) = scene::placement(pk, sp, app.items[s].pos);
            app.center = [
                gx as f64 + sp.w as f64 / 2.0,
                gy as f64 + sp.h as f64 / 2.0 + 10.0,
            ];
            app.zoom = zoom;
            app.fit_view = false;
        }
    }
    vec![
        ("light_bathroom", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final)
        }),
        ("light_bathroom_normal", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Normal)
        }),
        ("light_bathroom_parts", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Parts)
        }),
        ("light_selection", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
        }),
        ("light_toilet_moved", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
            if let Some(s) = a.sel {
                a.items[s].pos[1] -= 6;
            }
        }),
        ("light_pivot_towels", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "P_ToalhasDobradas");
            focus(a, 6);
        }),
        ("light_pivot_toilet", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
            focus(a, 5);
        }),
        ("light_toilet_rotated_90", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
            a.rotate_selection(1);
            focus(a, 5);
        }),
        ("light_toilet_rotated_270", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
            a.rotate_selection(-1);
            focus(a, 5);
        }),
        ("light_basket_rotated_and_raised", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Cesto");
            a.rotate_selection(2);
            if let Some(s) = a.sel {
                a.items[s].pos[2] += 12;
            }
            focus(a, 5);
        }),
        ("light_gizmo_dragging_x", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Lixeira");
            pull(a, Handle::Axis(0), [-3, 0, 0]);
            focus(a, 5);
        }),
        ("light_gizmo_dragging_floor", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Banquinho");
            pull(a, Handle::Plane(2), [2, -2, 0]);
            focus(a, 5);
        }),
        ("dark_gizmo_dragging_height", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            select(a, "R_Plant");
            pull(a, Handle::Axis(2), [0, 0, 10]);
            focus(a, 5);
        }),
        ("dark_gizmo_idle", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            select(a, "R_Chair1");
            focus(a, 6);
        }),
        ("dark_cafeteria_rotated", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            for name in ["R_Chair1", "R_Bistro2", "R_Board", "R_Plant"] {
                select(a, name);
                a.rotate_selection(1);
            }
            select(a, "R_Board");
        }),
        ("dark_cafeteria", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final)
        }),
        ("dark_cafeteria_depth", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Depth)
        }),
        ("dark_cafeteria_materials", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Materials)
        }),
        ("light_lighting_standard", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.focus_tab = Some(Tab::Light);
            a.light = Lighting::default();
            a.light_dirty = true;
        }),
        ("light_lighting_late_afternoon", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.focus_tab = Some(Tab::Light);
            a.light = Lighting::default();
            a.light.apply(Preset::LateAfternoon);
            a.light_dirty = true;
        }),
        ("light_lighting_late_afternoon_shadow", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Shadow);
            a.focus_tab = Some(Tab::Light);
            a.light = Lighting::default();
            a.light.apply(Preset::LateAfternoon);
            a.light_dirty = true;
        }),
        ("dark_lighting_night", |a, c| {
            room(a, c, ThemeMode::Dark, "Banheiro", MapKind::Final);
            a.focus_tab = Some(Tab::Light);
            a.light = Lighting::default();
            a.light.apply(Preset::Night);
            a.light_dirty = true;
        }),
        ("dark_lighting_night_cafeteria", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            a.focus_tab = Some(Tab::Light);
            a.light = Lighting::default();
            a.light.apply(Preset::Night);
            a.light_dirty = true;
        }),
        ("dark_point_light", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            a.focus_tab = Some(Tab::Light);
            a.light = Lighting::default();
            a.light.apply(Preset::Night);
            a.light.lights.push(PointLight {
                pos: [0.95, 0.75, 1.05],
                color: LightColor::Pink,
                intensity: 1.2,
                range: 1.6,
            });
            a.selected_light = Some(0);
            a.scroll_to_end = true;
            a.light_dirty = true;
        }),
        ("light_tabs_hierarchy", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
        }),
        ("dark_hierarchy_hidden", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            if let Some(i) = a.items.iter().position(|i| i.sprite == "R_Board") {
                a.items[i].hidden = true;
            }
            select(a, "P_MaquinaEspresso");
            a.checkpoint();
        }),
        ("light_tab_detached", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            let st = a.docked.space.state_mut();
            if let Some(path) = st.find_tab(&Tab::Light) {
                let r = egui::Rect::from_min_size(egui::pos2(700.0, 180.0), egui::vec2(300.0, 420.0));
                #[allow(deprecated)]
                let _ = a
                    .docked
                    .space
                    .float_out(path, r, |t| egui::Id::new(("cena-aba", *t)));
            }
        }),
        ("dark_candle_night_f0", |a, c| {
            room(a, c, ThemeMode::Dark, "Banheiro", MapKind::Final);
            add_candle(a, [32, 31, 0]);
            a.light = Lighting::default();
            a.light.apply(Preset::Night);
            a.light_dirty = true;
            a.t_anim = Some(0.0);
            a.focus_tab = Some(Tab::Light);
        }),
        ("dark_candle_night_f4", |a, c| {
            room(a, c, ThemeMode::Dark, "Banheiro", MapKind::Final);
            add_candle(a, [32, 31, 0]);
            a.light = Lighting::default();
            a.light.apply(Preset::Night);
            a.light_dirty = true;
            a.t_anim = Some(0.4);
            a.focus_tab = Some(Tab::Light);
        }),
        ("dark_candle_night_f8", |a, c| {
            room(a, c, ThemeMode::Dark, "Banheiro", MapKind::Final);
            add_candle(a, [32, 31, 0]);
            a.light = Lighting::default();
            a.light.apply(Preset::Night);
            a.light_dirty = true;
            a.t_anim = Some(0.8);
            a.focus_tab = Some(Tab::Light);
        }),
        // per-object settings in the inspector (the candle with a cool, strong light and a longer range)
        ("dark_object_candle_settings", |a, c| {
            room(a, c, ThemeMode::Dark, "Banheiro", MapKind::Final);
            add_candle(a, [32, 31, 0]);
            let v = a.items.len() - 1;
            a.items[v].settings.light_color = Some(LightColor::Cool);
            a.items[v].settings.light_strength = 2.0;
            a.items[v].settings.light_range = 1.6;
            a.sel = Some(v);
            a.light = Lighting::default();
            a.light.apply(Preset::Night);
            a.light_dirty = true;
            a.t_anim = Some(0.0);
            a.focus_tab = Some(Tab::Inspector);
            a.scroll_to_object_card = true;
        }),
        // the toilet casting no shadow and not receiving the scene light (late afternoon)
        ("light_object_no_shadow", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            if let Some(i) = a.items.iter().position(|i| i.sprite.contains("Vaso")) {
                a.items[i].settings.casts_shadow = false;
                a.items[i].settings.receives_light = false;
                a.sel = Some(i);
            }
            a.light = Lighting::default();
            a.light.apply(Preset::LateAfternoon);
            a.light_dirty = true;
            a.focus_tab = Some(Tab::Inspector);
            a.scroll_to_object_card = true;
        }),
        ("light_module_piece", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            // duplicates a floor tile and moves it 1 module out of the room: it snaps to the module grid by itself
            if let Some(i) = a.items.iter().position(|i| i.sprite.starts_with("piso_FD")) {
                let mut n = a.items[i].clone();
                n.pos[0] += 16;
                a.items.push(n);
                a.sel = Some(a.items.len() - 1);
            }
            a.dirty = true;
        }),
        // Maximizing a tab with a real double-click on its title (input played through `raw_input_hook`), and
        // restoring it: "light_scene_restored" must match "light_layout_normal" pixel for pixel.
        ("light_layout_normal", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
        }),
        ("light_scene_maximized", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Vaso");
            a.play(&Scripted::double_click_title(Tab::Scene));
        }),
        ("light_scene_restored", |a, _| {
            a.play(&Scripted::double_click_title(Tab::Scene));
        }),
        // the maximized canvas still edits: a click in the middle selects what is there, and the restored layout
        // shows that selection in the hierarchy and the inspector
        ("light_scene_maximized_click_selects", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.play(&Scripted::double_click_title(Tab::Scene));
            a.play(&[
                Scripted::ToBody(Tab::Scene),
                Scripted::Click,
                Scripted::Hold(0.1),
            ]);
        }),
        ("light_scene_restored_with_selection", |a, _| {
            a.play(&Scripted::double_click_title(Tab::Scene));
        }),
        // the library maximized: the sprite grid fills the width
        ("dark_library_maximized", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            a.play(&Scripted::double_click_title(Tab::Library));
        }),
        // Shift+Space over a tab maximizes it, as in Unity; the wheel still scrolls it, and the restored tab keeps
        // that scroll (the tab's widgets keep their ids wherever it is drawn)
        ("dark_hierarchy_maximized_shift_space", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            a.play(&[
                Scripted::ToBody(Tab::Hierarchy),
                Scripted::ShiftSpace,
                Scripted::Hold(0.1),
                Scripted::ToBody(Tab::Hierarchy),
                Scripted::Wheel(-300.0),
                Scripted::Hold(0.3),
            ]);
        }),
        ("dark_hierarchy_restored_shift_space", |a, _| {
            a.play(&[Scripted::ToBody(Tab::Hierarchy), Scripted::ShiftSpace, Scripted::Hold(0.1)]);
        }),
        // the tab menu offers the same toggle
        ("light_tab_menu_maximize", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.play(&[Scripted::ToTitle(Tab::Hierarchy), Scripted::RightClick, Scripted::Hold(0.2)]);
        }),
        // the Scene tab's toolbar: the snap settings opened by a real click on their caret, over the floor grid
        ("light_toolbar_snap_settings", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            select(a, "R_Banquinho");
            a.snap_steps = 4;
            a.grid = true;
            a.play(&[Scripted::ToControl(ToolbarControl::SnapSettings), Scripted::Click, Scripted::Hold(0.3)]);
        }),
        ("dark_toolbar_snap_settings", |a, c| {
            room(a, c, ThemeMode::Dark, "Banheiro", MapKind::Final);
            a.snap_steps = 4;
            a.play(&[Scripted::ToControl(ToolbarControl::SnapSettings), Scripted::Click, Scripted::Hold(0.3)]);
        }),
        ("light_toolbar_grid_settings", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.grid = true;
            a.play(&[Scripted::ToControl(ToolbarControl::GridSettings), Scripted::Click, Scripted::Hold(0.3)]);
        }),
        ("dark_toolbar_grid_settings", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            a.grid = true;
            a.grid_opacity = 0.6;
            a.play(&[Scripted::ToControl(ToolbarControl::GridSettings), Scripted::Click, Scripted::Hold(0.3)]);
        }),
        ("light_toolbar_map_menu", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.play(&[Scripted::ToControl(ToolbarControl::Map), Scripted::Click, Scripted::Hold(0.3)]);
        }),
        ("dark_toolbar_map_menu", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Normal);
            a.play(&[Scripted::ToControl(ToolbarControl::Map), Scripted::Click, Scripted::Hold(0.3)]);
        }),
        ("light_toolbar_light_menu", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.play(&[Scripted::ToControl(ToolbarControl::Light), Scripted::Click, Scripted::Hold(0.3)]);
        }),
        // a preset chosen from that menu by real clicks (Noite, its fifth item), then the menu opened again
        ("dark_toolbar_light_menu_night", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            a.play(&[
                Scripted::ToControl(ToolbarControl::Light),
                Scripted::Click,
                Scripted::Hold(0.3),
                // from the button's middle: half the button, the gap and padding, the title and four items, half an item
                Scripted::MoveBy(vec2(0.0, 12.0 + 4.0 + 4.0 + 32.0 + 4.0 * 32.0 + 16.0)),
                Scripted::Click,
                Scripted::Hold(0.3),
                Scripted::ToControl(ToolbarControl::Light),
                Scripted::Click,
                Scripted::Hold(0.3),
            ]);
        }),
        // every toggle flipped by a real click: snap off, grid on, object shadows off, animations stopped
        ("light_toolbar_toggled", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.play(&[
                Scripted::ToControl(ToolbarControl::Snap),
                Scripted::Click,
                Scripted::ToControl(ToolbarControl::Grid),
                Scripted::Click,
                Scripted::ToControl(ToolbarControl::ObjectShadows),
                Scripted::Click,
                Scripted::ToControl(ToolbarControl::Animation),
                Scripted::Click,
                Scripted::Hold(0.3),
            ]);
        }),
        ("dark_toolbar_toggled", |a, c| {
            room(a, c, ThemeMode::Dark, "Banheiro", MapKind::Final);
            a.play(&[
                Scripted::ToControl(ToolbarControl::Snap),
                Scripted::Click,
                Scripted::ToControl(ToolbarControl::Grid),
                Scripted::Click,
                Scripted::Hold(0.3),
            ]);
        }),
        // a real drag on the canvas with snap every 4 steps: the inspector shows x and y on multiples of 4
        ("light_toolbar_drag_snapped", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            a.snap_steps = 4;
            a.grid = true;
            a.play(&[
                Scripted::ToBody(Tab::Scene),
                Scripted::Press,
                Scripted::MoveBy(vec2(8.0, 0.0)),
                Scripted::MoveBy(vec2(30.0, 12.0)),
                Scripted::MoveBy(vec2(30.0, 12.0)),
                Scripted::Hold(0.1),
                Scripted::Release,
                Scripted::Hold(0.1),
                // the inspector at its top, where the item's x and y are
                Scripted::ToBody(Tab::Inspector),
                Scripted::Wheel(2000.0),
                Scripted::Hold(0.3),
            ]);
        }),
        ("dark_grid_cafeteria", |a, c| {
            room(a, c, ThemeMode::Dark, "Cafeteria", MapKind::Final);
            a.grid = true;
        }),
        // a detached window stays over the maximized tab
        ("light_detached_over_maximized_scene", |a, c| {
            room(a, c, ThemeMode::Light, "Banheiro", MapKind::Final);
            let st = a.docked.space.state_mut();
            if let Some(path) = st.find_tab(&Tab::Light) {
                let r = egui::Rect::from_min_size(egui::pos2(700.0, 180.0), egui::vec2(300.0, 420.0));
                #[allow(deprecated)]
                let _ = a
                    .docked
                    .space
                    .float_out(path, r, |t| egui::Id::new(("cena-aba", *t)));
            }
            a.play(&Scripted::double_click_title(Tab::Scene));
        }),
    ]
}

/// Label on the left and value on the right (above a slider).
fn info_row(ui: &mut Ui, tk: &kit::tokens::Tokens, label_text: &str, value_text: &str) {
    ui.horizontal(|ui| {
        ui.label(text(label_text, 13.0, Weight::Medium).color(tk.foreground));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(text(value_text, 12.0, Weight::Regular).color(tk.muted_foreground));
        });
    });
}

/// The toolbar's lighting button shows the preset in use.
fn preset_icon(p: Preset) -> Icon {
    match p {
        Preset::Standard => Icon::Lightbulb,
        Preset::Morning => Icon::Sunrise,
        Preset::Noon => Icon::Sun,
        Preset::LateAfternoon => Icon::Sunset,
        Preset::Night => Icon::Moon,
        Preset::Custom => Icon::SlidersHorizontal,
    }
}

fn temperature(v: f32) -> &'static str {
    match v {
        v if v <= -0.6 => "bem fria",
        v if v <= -0.15 => "fria",
        v if v < 0.15 => "neutra",
        v if v < 0.6 => "quente",
        _ => "bem quente",
    }
}

fn short_name(id: &str) -> &str {
    let id = id.strip_prefix("P_").or_else(|| id.strip_prefix("R_")).unwrap_or(id);
    // "Vaso@90" is the same object rotated: the rotation shows on the card, not in the name
    id.split_once('@').map_or(id, |(base, _)| base)
}

/// `[[u8; 4]]` as RGBA bytes.
fn rgba(px: &[[u8; 4]]) -> &[u8] {
    px.as_flattened()
}

impl CenaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let capture = Capture::from_env("CENA_CAPTURE").map(|c| c.with_size(DEFAULT_SIZE));
        // capture always starts from the default state, never from the user's saved session
        let mut app: Self = if capture.is_some() {
            Self::default()
        } else {
            cc.storage
                .and_then(|storage| eframe::get_value(storage, eframe::APP_KEY))
                .unwrap_or_default()
        };
        app.capture = capture;
        app.updater = Some(if app.capture.is_some() {
            crate::update::Updater::disabled()
        } else {
            crate::update::Updater::start(&cc.egui_ctx)
        });
        // a tab layout from an old version gets the tabs added since; a broken one falls back to the default
        if !crate::docking::complete_layout(&mut app.docked) {
            app.docked = crate::docking::default_layout();
        }
        kit::install(
            &cc.egui_ctx,
            ThemeConfig {
                base: kit::BaseColor::Zinc,
                color: kit::ThemeColor::Violet,
                radius: 8.0,
            },
        );
        cc.egui_ctx.set_theme(app.theme.preference());
        if let Some(r) = std::env::var_os("CENA_LIBRARY") {
            app.root = Some(PathBuf::from(r));
        }
        if let Some(r) = app.root.clone() {
            app.load_library(r);
        }
        // reopens the last saved scene
        if app.capture.is_none()
            && let Some(f) = app.file.clone()
            && let Ok(a) = scene::open_file(&f)
        {
            app.name = a.name;
            app.items = a.items;
            if let Some(il) = a.lighting {
                app.light = il;
            }
        }
        app
    }

    fn load_library(&mut self, picked: PathBuf) {
        let root = crate::pack::resolve_root(&picked);
        self.lib = Library::open_file(&root);
        self.root = Some(root);
        self.thumbs.clear();
        if self.open_pack >= self.lib.packs.len() {
            self.open_pack = 0;
        }
        self.dirty = true;
    }

    /// Queues input for a capture step to play, one entry per frame (see `Scripted`).
    fn play(&mut self, input: &[Scripted]) {
        self.script.extend(input.iter().copied());
    }

    // ------------------------------------------------------------------ editing

    /// Stores the state before a change (for undo).
    fn checkpoint(&mut self) {
        self.undo.push(self.items.clone());
        if self.undo.len() > 300 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.modified = true;
        self.dirty = true;
    }

    fn undo(&mut self) {
        if let Some(v) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.items, v));
            self.sel = self.sel.filter(|&s| s < self.items.len());
            self.modified = true;
            self.dirty = true;
        }
    }

    fn redo(&mut self) {
        if let Some(v) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.items, v));
            self.sel = self.sel.filter(|&s| s < self.items.len());
            self.modified = true;
            self.dirty = true;
        }
    }

    /// Grid steps the item snaps to when moved (the Scene toolbar's snap settings).
    fn snap_of(&self, it: &Item) -> i32 {
        scene::snap_steps(scene::snap_step(&self.lib, it), self.snap, self.snap_steps)
    }

    /// Spacing of the floor grid, in grid steps: the snap value, or 2 steps (8.8 cm) while items snap step by step.
    fn grid_steps(&self) -> i32 {
        if self.snap && self.snap_steps > 1 { self.snap_steps } else { 2 }
    }

    /// The pack whose grid step and module the snap settings and the floor grid use: the open one.
    fn grid_pack(&self) -> Option<&crate::pack::Pack> {
        self.lib.packs.get(self.open_pack).or(self.lib.packs.first())
    }

    /// Keeps the floor pixels of the composition (for the floor grid) in step with it.
    fn update_floor_mask(&mut self) {
        let m = &self.composite;
        let key = (self.layout_version, [m.gx0, m.gy0, m.w as i32, m.h as i32]);
        if self.floor_mask.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        self.floor_mask = self
            .lib
            .camera()
            .map(|cam| (key, crate::grid::floor_mask(&self.lib, &self.effective_items, m, cam)));
    }

    /// The floor grid over the room (the Scene toolbar's grid): a line every `grid_steps()` (thinned out while closer than 6 points
    /// on screen), the module lines stronger, each drawn only over the floor pixels it crosses.
    fn paint_floor_grid(
        &self,
        painter: &egui::Painter,
        tk: &kit::tokens::Tokens,
        screen: &dyn Fn([f64; 2]) -> Pos2,
    ) {
        let (Some(cam), Some(pk), Some((_, mask))) = (self.lib.camera(), self.grid_pack(), &self.floor_mask) else {
            return;
        };
        // the room's footprint: the bases of everything in it
        let mut area: Option<[f64; 4]> = None;
        for it in &self.effective_items {
            if let Some((p, s)) = self.lib.resolve(it) {
                let b = scene::world_bbox(&self.lib.packs[p], &self.lib.packs[p].sprites[s], it.pos);
                area = Some(match area {
                    None => [b[0], b[1], b[3], b[4]],
                    Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[3]), a[3].max(b[4])],
                });
            }
        }
        let Some(area) = area else { return };
        let to_px = |x: f64, y: f64| light::project(cam, [x, y, 0.0]);
        let spacing = |n: i32| (screen(to_px(n as f64 * pk.step.h, 0.0)) - screen(to_px(0.0, 0.0))).length();
        let mut n = self.grid_steps();
        while n < 256 && spacing(n) < 6.0 {
            n *= 2;
        }
        let h = n as f64 * pk.step.h;
        let opacity = self.grid_opacity.clamp(0.1, 1.0);
        let thin = Stroke::new(1.0, tk.primary.gamma_multiply(0.30 * opacity));
        let strong = Stroke::new(1.0, tk.primary.gamma_multiply(0.70 * opacity));
        let first = [(area[0] / h).floor() as i64, (area[1] / h).floor() as i64];
        let last = [(area[2] / h).ceil() as i64, (area[3] / h).ceil() as i64];
        for axis in 0..2 {
            for k in first[axis]..=last[axis] {
                let v = k as f64 * h;
                let (a, b) = if axis == 0 {
                    (to_px(v, area[1]), to_px(v, area[3]))
                } else {
                    (to_px(area[0], v), to_px(area[2], v))
                };
                let module = pk.module_steps > 1 && (k * n as i64) % pk.module_steps as i64 == 0;
                let stroke = if module { strong } else { thin };
                for (s, e) in crate::grid::floor_runs(mask, &self.composite, a, b) {
                    painter.line_segment([screen(s), screen(e)], stroke);
                }
            }
        }
    }

    fn move_selection(&mut self, d: [i32; 3]) {
        if let Some(s) = self.sel.filter(|&s| s < self.items.len()) {
            self.checkpoint();
            // with snap, a key press moves one snap step (a module piece: one module); Shift's 16 steps stay 16
            let n = self.snap_of(&self.items[s]);
            let m = if n > 1 && d[2] == 0 { (n / d[0].abs().max(d[1].abs()).max(1)).max(1) } else { 1 };
            for k in 0..3 {
                self.items[s].pos[k] += d[k] * m;
            }
            self.items[s].pos = scene::snap(self.items[s].pos, n);
        }
    }

    fn remove_selection(&mut self) {
        if let Some(s) = self.sel.take().filter(|&s| s < self.items.len()) {
            self.checkpoint();
            self.items.remove(s);
        }
    }

    fn duplicate_selection(&mut self) {
        if let Some(s) = self.sel.filter(|&s| s < self.items.len()) {
            self.checkpoint();
            let mut it = self.items[s].clone();
            it.pos[0] += 2;
            self.items.push(it);
            self.sel = Some(self.items.len() - 1);
        }
    }

    fn action(&mut self, a: Action) {
        match a {
            // seen from above: right = clockwise (−90°), left = counterclockwise (+90°)
            Action::RotateRight => self.rotate_selection(-1),
            Action::RotateLeft => self.rotate_selection(1),
            Action::Duplicate => self.duplicate_selection(),
            Action::ToFloor => self.drop_selection(),
            Action::Remove => self.remove_selection(),
        }
    }

    /// The selected item has all 4 orientations in the pack.
    fn can_rotate(&self) -> bool {
        self.sel
            .filter(|&s| s < self.items.len())
            .and_then(|s| scene::rotated(&self.lib, &self.items[s], 1))
            .is_some()
    }

    /// Rotates the selected item around its pivot (the grid position does not change).
    fn rotate_selection(&mut self, quarter_turns: i32) {
        if let Some(s) = self.sel.filter(|&s| s < self.items.len())
            && let Some(id) = scene::rotated(&self.lib, &self.items[s], quarter_turns)
        {
            self.checkpoint();
            self.items[s].sprite = id;
        }
    }

    /// Lowers (or raises) the item until its base touches the floor.
    fn drop_selection(&mut self) {
        if let Some(s) = self.sel.filter(|&s| s < self.items.len())
            && let Some((p, si)) = self.lib.resolve(&self.items[s])
        {
            let k = scene::floor_elevation(&self.lib.packs[p], &self.lib.packs[p].sprites[si]);
            if self.items[s].pos[2] != k {
                self.checkpoint();
                self.items[s].pos[2] = k;
            }
        }
    }

    fn remove_light(&mut self) {
        if let Some(l) = self.selected_light.take().filter(|&l| l < self.light.lights.len()) {
            self.light.lights.remove(l);
            self.light_dirty = true;
        }
    }

    /// Position of light `l` on the screen grid (pixels) and its foot on the floor.
    fn light_on_screen(&self, l: &PointLight) -> Option<([f64; 2], [f64; 2])> {
        let cam = self.lib.camera()?;
        Some((
            light::project(cam, l.pos),
            light::project(cam, [l.pos[0], l.pos[1], 0.0]),
        ))
    }

    fn open_room(&mut self, p: usize) {
        if !self.items.is_empty() {
            self.checkpoint();
        }
        self.items = self.lib.original_scene(p);
        self.name = self.lib.packs[p].name.clone();
        self.open_pack = p;
        self.file = None;
        self.sel = None;
        self.modified = false;
        self.dirty = true;
        self.fit_view = true;
    }

    fn new_scene(&mut self) {
        if !self.items.is_empty() {
            self.checkpoint();
        }
        self.items.clear();
        self.name = "Cena nova".into();
        self.file = None;
        self.sel = None;
        self.modified = false;
        self.dirty = true;
    }

    /// New item with the sprite center as close as possible to point `target` (grid pixels).
    fn item_at(&self, p: usize, s: usize, target: [f64; 2]) -> Item {
        let pk = &self.lib.packs[p];
        let sp = &pk.sprites[s];
        let c0 = [
            sp.ox as f64 + sp.w as f64 / 2.0,
            sp.oy as f64 + sp.h as f64 / 2.0,
        ];
        let st = scene::screen_steps(pk);
        let [a, b] = scene::floor_steps(&st, target[0] - c0[0], target[1] - c0[1]);
        let module = if sp.module.is_empty() { 1 } else { pk.module_steps.max(1) };
        let n = scene::snap_steps(module, self.snap, self.snap_steps);
        Item::fresh(pk.name.clone(), sp.id.clone(), scene::snap([a, b, 0], n))
    }

    fn place(&mut self, p: usize, s: usize, target: [f64; 2]) {
        let it = self.item_at(p, s, target);
        self.checkpoint();
        self.items.push(it);
        self.sel = Some(self.items.len() - 1);
    }

    // ------------------------------------------------------------------ files

    fn save_scene(&mut self, ctx: &egui::Context, save_as: bool) {
        let path = match (&self.file, save_as) {
            (Some(p), false) => p.clone(),
            _ => {
                let Some(p) = rfd::FileDialog::new()
                    .set_title("Salvar cena")
                    .add_filter("Cena", &["json"])
                    .set_file_name(format!("{}.cena.json", self.name))
                    .save_file()
                else {
                    return;
                };
                p
            }
        };
        if let Some(n) = path.file_name().and_then(|n| n.to_str()) {
            self.name = n
                .trim_end_matches(".json")
                .trim_end_matches(".cena")
                .to_owned();
        }
        match scene::save_scene(&path, &self.name, &self.items, &self.light) {
            Ok(()) => {
                self.file = Some(path);
                self.modified = false;
                kit::toast(ctx, Toast::success("Cena salva"));
            }
            Err(e) => kit::toast(ctx, Toast::error("Não foi possível salvar").description(e)),
        }
    }

    fn open_file(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Abrir cena")
            .add_filter("Cena", &["json"])
            .pick_file()
        else {
            return;
        };
        match scene::open_file(&path) {
            Ok(a) => {
                if !self.items.is_empty() {
                    self.checkpoint();
                }
                self.name = a.name;
                self.items = a.items;
                self.light = a.lighting.unwrap_or_default();
                self.selected_light = None;
                self.light_dirty = true;
                self.file = Some(path);
                self.sel = None;
                self.modified = false;
                self.dirty = true;
                self.fit_view = true;
                let missing = self
                    .items
                    .iter()
                    .filter(|i| self.lib.resolve(i).is_none())
                    .count();
                if missing > 0 {
                    kit::toast(
                        ctx,
                        Toast::warning(format!("{missing} itens sem sprite"))
                            .description("O pacote ou o sprite não está na biblioteca."),
                    );
                }
            }
            Err(e) => kit::toast(ctx, Toast::error("Não foi possível abrir").description(e)),
        }
    }

    fn export(&mut self, ctx: &egui::Context, scale_factor: usize) {
        if self.composite.w == 0 {
            return;
        }
        let suffix = if self.map == MapKind::Final {
            String::new()
        } else {
            format!("_{}", self.map.label().to_lowercase().replace(' ', "_"))
        };
        let fit_scale = if scale_factor > 1 {
            format!("_{scale_factor}x")
        } else {
            String::new()
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title("Exportar PNG")
            .add_filter("PNG", &["png"])
            .set_file_name(format!("{}{suffix}{fit_scale}.png", self.name))
            .save_file()
        else {
            return;
        };
        let m = &self.composite;
        let px = match &self.lit_image {
            Some(il) => scene::paint(&self.lib, &self.effective_items, m, self.map, &il.color, &il.shadow),
            None => scene::paint(&self.lib, &self.effective_items, m, self.map, &m.color, &m.in_shadow),
        };
        match scene::save_png(&path, m.w, m.h, &px, scale_factor) {
            Ok(()) => kit::toast(
                ctx,
                Toast::success("PNG exportado").description(path.display().to_string()),
            ),
            Err(e) => kit::toast(
                ctx,
                Toast::error("Não foi possível exportar").description(e),
            ),
        }
    }

    fn pick_root(&mut self) {
        if let Some(d) = rfd::FileDialog::new()
            .set_title("Pasta da biblioteca")
            .pick_folder()
        {
            self.load_library(d);
        }
    }

    // ------------------------------------------------------------------ composition

    fn refresh(&mut self, ctx: &egui::Context) {
        // hidden items drop out and animated ones become the current frame
        let t = if self.animate {
            self.t_anim.unwrap_or_else(|| ctx.input(|i| i.time))
        } else {
            0.0
        };
        let (eff, signature, animated) = scene::effective_items(&self.lib, &self.items, t);
        // an edit (not just the next animation frame) invalidates every frame computed so far
        if self.dirty || eff.len() != self.effective_items.len() {
            self.layout_version += 1;
            self.composite_memo.clear();
            self.lit_memo.clear();
        }
        if self.dirty || signature != self.anim_signature || eff.len() != self.effective_items.len() {
            self.dirty = true;
            self.effective_items = eff;
            self.anim_signature = signature;
        }
        self.animated = animated;
        if self.dirty {
            let key = {
                use std::hash::{Hash, Hasher};
                let mut hs = std::collections::hash_map::DefaultHasher::new();
                self.layout_version.hash(&mut hs);
                self.anim_signature.hash(&mut hs);
                hs.finish()
            };
            let hit = self.composite_memo.iter().position(|e| e.0 == key);
            let (m, f) = match hit {
                Some(i) => {
                    let e = self.composite_memo.remove(i);
                    let r = (e.1.clone(), e.2.clone());
                    self.composite_memo.push(e);
                    r
                }
                None => {
                    let (m, f) = scene::compose(
                        &self.lib,
                        &self.effective_items,
                        Options {
                            object_shadows: self.object_shadows,
                        },
                    );
                    if self.composite_memo.len() >= MEMO_FRAMES {
                        self.composite_memo.remove(0);
                    }
                    self.composite_memo.push((key, m.clone(), f.clone()));
                    (m, f)
                }
            };
            self.composite = m;
            self.missing_list = f
                .into_iter()
                .filter(|&i| !self.items.get(i).is_some_and(|it| it.hidden))
                .collect();
            self.dirty = false;
            self.serial = key;
            self.light_dirty = true;
            self.outline_of = None;
        }
        if self.light_dirty {
            // the lighting and every object's own light settings (the inspector) decide the lit image
            let light_key = {
                use std::hash::{Hash, Hasher};
                let mut hs = std::collections::hash_map::DefaultHasher::new();
                serde_json::to_string(&self.light).unwrap_or_default().hash(&mut hs);
                for it in &self.effective_items {
                    serde_json::to_string(&it.settings).unwrap_or_default().hash(&mut hs);
                }
                hs.finish()
            };
            let key = (self.serial, light_key);
            let image = match self.lit_memo.iter().position(|e| e.0 == key) {
                Some(i) => {
                    let e = self.lit_memo.remove(i);
                    let img = e.1.clone();
                    self.lit_memo.push(e);
                    img
                }
                None => {
                    let img = light::illuminate(
                        &self.lib,
                        &self.effective_items,
                        &self.composite,
                        &self.light,
                        self.serial,
                        &mut self.light_cache,
                    );
                    if self.lit_memo.len() >= MEMO_FRAMES {
                        self.lit_memo.remove(0);
                    }
                    self.lit_memo.push((key, img.clone()));
                    img
                }
            };
            self.lit_image = Some(image);
            self.light_dirty = false;
            self.image_dirty = true;
        }
        let sel = self.sel.filter(|&s| s < self.items.len());
        if self.outline_of != Some(sel) {
            self.outline = sel
                .map(|s| scene::outline(&self.composite, s))
                .unwrap_or_default();
            self.outline_of = Some(sel);
        }
        if self.image_dirty {
            let m = &self.composite;
            if m.w > 0 {
                let px = match &self.lit_image {
                    Some(il) => {
                        scene::paint(&self.lib, &self.effective_items, m, self.map, &il.color, &il.shadow)
                    }
                    None => {
                        scene::paint(&self.lib, &self.effective_items, m, self.map, &m.color, &m.in_shadow)
                    }
                };
                let img = ColorImage::from_rgba_unmultiplied([m.w, m.h], rgba(&px));
                match &mut self.tex {
                    Some(t) => t.set(img, TextureOptions::NEAREST),
                    None => {
                        self.tex =
                            Some(ctx.load_texture("cena-composite", img, TextureOptions::NEAREST))
                    }
                }
            }
            self.image_dirty = false;
        }
    }

    fn thumb(&mut self, ctx: &egui::Context, p: usize, s: usize) -> TextureHandle {
        self.thumbs
            .entry((p, s))
            .or_insert_with(|| {
                let sp = &self.lib.packs[p].sprites[s];
                let img = ColorImage::from_rgba_unmultiplied([sp.w, sp.h], rgba(&sp.color));
                ctx.load_texture(
                    format!("thumb-{p}-{s}"),
                    img,
                    TextureOptions {
                        magnification: egui::TextureFilter::Nearest,
                        minification: egui::TextureFilter::Linear,
                        ..Default::default()
                    },
                )
            })
            .clone()
    }

    // ------------------------------------------------------------------ shortcuts

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let sc = |m: Modifiers, k: Key| KeyboardShortcut::new(m, k);
        let cmd = Modifiers::COMMAND;
        let shift = Modifiers::SHIFT;
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd | shift, Key::L))) {
            self.theme = self.theme.next();
            ctx.set_theme(self.theme.preference());
        }
        if ctx.input_mut(|i| {
            i.consume_shortcut(&sc(cmd | shift, Key::Z)) || i.consume_shortcut(&sc(cmd, Key::Y))
        }) {
            self.redo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd, Key::Z))) {
            self.undo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd | shift, Key::S))) {
            self.save_scene(ctx, true);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd, Key::S))) {
            self.save_scene(ctx, false);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd, Key::O))) {
            self.open_file(ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd, Key::N))) {
            self.new_scene();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd, Key::E))) {
            self.export(ctx, 1);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc(cmd, Key::D))) {
            self.duplicate_selection();
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        // Shift+Space: maximizes the tab under the pointer, or restores the layout (as in Unity)
        if ctx.input_mut(|i| i.consume_shortcut(&sc(shift, Key::Space))) {
            self.maximize_request = match &self.maximized {
                Some(m) => Some(m.tab),
                None => self.hovered_tab,
            };
        }
        let (shift_on, cmd_on, keys) = ctx.input(|i| {
            (
                i.modifiers.shift,
                i.modifiers.command,
                [
                    Key::ArrowRight,
                    Key::ArrowLeft,
                    Key::ArrowUp,
                    Key::ArrowDown,
                    Key::PageUp,
                    Key::PageDown,
                    Key::Delete,
                    Key::Backspace,
                    Key::Escape,
                    Key::F,
                    Key::Num1,
                    Key::Num2,
                    Key::Num3,
                    Key::Num4,
                    Key::Num5,
                    Key::Num6,
                    Key::Num7,
                    Key::L,
                    Key::R,
                ]
                .map(|k| i.key_pressed(k)),
            )
        });
        let n = if shift_on { 16 } else { 1 };
        let moves = [
            [n, 0, 0],
            [-n, 0, 0],
            [0, n, 0],
            [0, -n, 0],
            [0, 0, n],
            [0, 0, -n],
        ];
        for (k, d) in moves.iter().enumerate() {
            if keys[k] {
                self.move_selection(*d);
            }
        }
        if keys[6] || keys[7] {
            if self.sel.is_none() && self.selected_light.is_some() {
                self.remove_light();
            } else {
                self.remove_selection();
            }
        }
        if keys[8] {
            if self.fresh.is_some() {
                self.fresh = None;
            } else if self.placing_light {
                self.placing_light = false;
            } else {
                self.sel = None;
                self.selected_light = None;
            }
        }
        if keys[17] && !cmd_on {
            self.placing_light = !self.placing_light;
            self.focus_tab = Some(Tab::Light);
        }
        if keys[18] && !cmd_on {
            self.action(if shift_on {
                Action::RotateLeft
            } else {
                Action::RotateRight
            });
        }
        if keys[9] {
            self.fit_view = true;
        }
        if !cmd_on {
            for k in 0..7 {
                if keys[10 + k] {
                    self.map = MapKind::ALL[k];
                    self.image_dirty = true;
                }
            }
        }
    }

    // ------------------------------------------------------------------ updates

    /// Announces a downloaded version once, and handles the toast's "Reiniciar".
    fn sync_update(&mut self, ctx: &egui::Context) {
        let Some(updater) = &self.updater else { return };
        if let crate::update::Status::Ready { version } = updater.status()
            && self.announced_update.as_ref() != Some(&version)
        {
            kit::toast(
                ctx,
                Toast::success("Atualização pronta")
                    .icon(Icon::Download)
                    .description(format!("O Cena {version} instala quando o app reiniciar."))
                    .action("Reiniciar", UPDATE_ACTION)
                    .duration(12.0),
            );
            self.announced_update = Some(version);
        }
        if kit::toast_action(ctx, UPDATE_ACTION) {
            self.restart_to_update(ctx);
        }
    }

    /// Closes the app to install the downloaded version, which then starts.
    fn restart_to_update(&mut self, ctx: &egui::Context) {
        if self.updater.as_ref().is_some_and(|u| u.install_on_exit()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The version button in the title bar: current version, update state, check and restart.
    fn update_menu(&mut self, ui: &mut Ui) {
        use crate::update::Status;
        let ctx = ui.ctx().clone();
        let status = self
            .updater
            .as_ref()
            .map_or(Status::Unavailable, |u| u.status());
        let ready = matches!(status, Status::Ready { .. });
        let mut button = Button::icon_only(if ready { Icon::CircleArrowUp } else { Icon::Info })
            .ghost()
            .sm();
        if ready {
            button = button.outline();
        }
        let r = ui.add(button).tooltip("Versão e atualizações");
        let mut check = false;
        let mut restart = false;
        DropdownMenu::new(&r).align_end().width(250.0).show(|ui| {
            kit::menu_label(ui, &format!("Cena {}", crate::update::current_version()));
            let line = match &status {
                Status::Unavailable => "Atualização automática só na cópia instalada".to_owned(),
                Status::Idle => "Atualização automática ligada".to_owned(),
                Status::Checking => "Procurando atualizações…".to_owned(),
                Status::UpToDate => "Você está na versão mais recente".to_owned(),
                Status::Downloading { version, percent } => format!("Baixando a {version}: {percent}%"),
                Status::Ready { version } => format!("A {version} está pronta"),
                Status::Failed => "Não foi possível procurar agora".to_owned(),
            };
            kit::menu_label(ui, &line);
            kit::menu_separator(ui);
            if ready {
                restart = kit::menu_item(ui, MenuItem::new("Reiniciar e atualizar").icon(Icon::Download))
                    .clicked();
            } else if status != Status::Unavailable
                && kit::menu_item(ui, MenuItem::new("Procurar atualizações").icon(Icon::RefreshCw)).clicked()
            {
                check = true;
            }
            if kit::menu_item(ui, MenuItem::new("Página do projeto").icon(Icon::ExternalLink)).clicked() {
                ctx.open_url(egui::OpenUrl::new_tab(crate::update::RELEASES_REPO));
            }
        });
        if check && let Some(u) = &self.updater {
            u.check_now();
        }
        if restart {
            self.restart_to_update(&ctx);
        }
    }

    // ------------------------------------------------------------------ header

    fn header(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        let ctx = ui.ctx().clone();
        let bar = ui.interact(
            ui.max_rect(),
            Id::unique("cena::titlebar"),
            Sense::click_and_drag(),
        );
        kit::window_drag_area(ui, &bar);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add(IconTile::new(Icon::Shapes).size(28.0));
            ui.label(text("Cena", 15.0, Weight::Semibold).color(tk.foreground));
            kit::separator_vertical(ui, 18.0);
            let title_text = if self.modified {
                format!("{} •", self.name)
            } else {
                self.name.clone()
            };
            ui.label(text(title_text, 13.0, Weight::Regular).color(tk.muted_foreground));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                kit::window_controls(ui);
                kit::separator_vertical(ui, 20.0);
                ui.add_space(2.0);
                self.update_menu(ui);
                if ui
                    .add(Button::icon_only(self.theme.icon()).ghost().sm())
                    .tooltip("Tema (Ctrl+Shift+L)")
                    .clicked()
                {
                    self.theme = self.theme.next();
                    ctx.set_theme(self.theme.preference());
                }
                let exp = ui.add(Button::new("Exportar").icon(Icon::ImageDown).sm());
                DropdownMenu::new(&exp).align_end().width(230.0).show(|ui| {
                    kit::menu_label(ui, &format!("Mapa: {}", self.map.label()));
                    kit::menu_separator(ui);
                    if kit::menu_item(ui, MenuItem::new("PNG em tamanho real").shortcut("Ctrl+E"))
                        .clicked()
                    {
                        self.export(&ctx, 1);
                    }
                    if kit::menu_item(ui, MenuItem::new("PNG ampliado 4×")).clicked() {
                        self.export(&ctx, 4);
                    }
                });
                if ui
                    .add(Button::new("Salvar").icon(Icon::Save).outline().sm())
                    .tooltip("Ctrl+S")
                    .clicked()
                {
                    self.save_scene(&ctx, false);
                }
                if ui
                    .add(Button::new("Abrir").icon(Icon::FolderOpen).outline().sm())
                    .tooltip("Ctrl+O")
                    .clicked()
                {
                    self.open_file(&ctx);
                }
                if ui
                    .add(Button::new("Nova").icon(Icon::FilePlus).ghost().sm())
                    .tooltip("Ctrl+N")
                    .clicked()
                {
                    self.new_scene();
                }
                kit::separator_vertical(ui, 20.0);
                let r = ui.add_enabled(
                    !self.redo.is_empty(),
                    Button::icon_only(Icon::Redo2).ghost().sm(),
                );
                if r.tooltip("Refazer (Ctrl+Shift+Z)").clicked() {
                    self.redo();
                }
                let d = ui.add_enabled(
                    !self.undo.is_empty(),
                    Button::icon_only(Icon::Undo2).ghost().sm(),
                );
                if d.tooltip("Desfazer (Ctrl+Z)").clicked() {
                    self.undo();
                }
            });
        });
    }

    // ------------------------------------------------------------------ library

    fn library(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        let ctx = ui.ctx().clone();
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(text("Pacotes de sprites", 12.0, Weight::Medium).color(tk.muted_foreground));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = match &self.root {
                    Some(r) => format!("Pasta da biblioteca: {}", r.display()),
                    None => "Escolher a pasta da biblioteca".into(),
                };
                if ui
                    .add(Button::icon_only(Icon::Folder).ghost().xs())
                    .tooltip(hint)
                    .clicked()
                {
                    self.pick_root();
                }
            });
        });
        ui.add_space(8.0);
        if self.lib.packs.is_empty() {
            Alert::new(if self.root.is_some() {
                "Nenhum pacote nesta pasta"
            } else {
                "Escolha a biblioteca"
            })
            .description(
                "A biblioteca é uma pasta com um pacote por subpasta (pack.json, sprites e shadow_maps).",
            )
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
            return;
        }
        let mut p = self.open_pack.min(self.lib.packs.len() - 1);
        let opts: Vec<(usize, String)> = self
            .lib
            .packs
            .iter()
            .enumerate()
            .map(|(i, pc)| {
                let n = pc.sprites.iter().filter(|s| !s.variant).count();
                (i, format!("{} · {n} sprites", pc.name))
            })
            .collect();
        ui.add(
            Select::new("cena-pacote", &mut p)
                .options(opts)
                .icon(Icon::Package)
                .width(ui.available_width()),
        );
        self.open_pack = p;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                Input::new(&mut self.search)
                    .sm()
                    .icon(Icon::Search)
                    .placeholder("Buscar sprite…")
                    .width(ui.available_width() - 112.0)
                    .id_salt("cena-busca"),
            );
            if ui
                .add(Button::new("Abrir sala").icon(Icon::House).outline().sm())
                .tooltip("Carrega a cena original deste pacote")
                .clicked()
            {
                self.open_room(p);
            }
        });
        for e in self.lib.errors.clone() {
            ui.add_space(6.0);
            Alert::new("Pacote com erro")
                .description(e)
                .icon(Icon::CircleAlert)
                .destructive()
                .show(ui);
        }
        ui.add_space(8.0);
        kit::separator(ui);

        let search = self.search.to_lowercase();
        let pk = &self.lib.packs[p];
        let groups = pk.groups();
        let filtered = |kind: Kind, g: Option<&str>| -> Vec<usize> {
            let mut ids: Vec<usize> = pk
                .sprites
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    s.kind == kind
                        && !s.variant
                        && g.is_none_or(|g| s.group == g)
                        && (search.is_empty() || s.id.to_lowercase().contains(&search))
                })
                .map(|(i, _)| i)
                .collect();
            // objects stay next to the piece they rest on
            ids.sort_by_key(|&i| groups.iter().position(|g| *g == pk.sprites[i].group));
            ids
        };
        let mut list: Vec<(String, Vec<usize>)> =
            vec![("Objetos".to_owned(), filtered(Kind::Object, None))];
        for g in &groups {
            if pk
                .sprites
                .iter()
                .any(|s| s.group == *g && s.kind == Kind::Backdrop)
            {
                list.push((g.clone(), filtered(Kind::Backdrop, Some(g))));
            }
        }
        list.retain(|(_, v)| !v.is_empty());
        let mut clicked_item = None;
        ScrollArea::vertical()
            .id_salt("cena-biblioteca")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(6.0);
                for (g, ids) in &list {
                    kit::sidebar_group_label(ui, &format!("{} · {}", short_name(g), ids.len()));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for &s in ids {
                            let tex = self.thumb(&ctx, p, s);
                            let sp = &self.lib.packs[p].sprites[s];
                            let (rect, resp) = ui
                                .allocate_exact_size(vec2(CELL, CELL), Sense::click_and_drag());
                            let backdrop = if resp.hovered() || self.fresh == Some((p, s)) {
                                tk.accent
                            } else {
                                tk.muted
                            };
                            ui.painter().rect_filled(rect, tk.radius_md(), backdrop);
                            let area = rect.shrink(5.0);
                            let fit_scale = (area.width() / sp.w as f32).min(area.height() / sp.h as f32);
                            let fit_scale = if fit_scale >= 1.0 { fit_scale.floor() } else { fit_scale };
                            let r = Rect::from_center_size(
                                area.center(),
                                vec2(sp.w as f32, sp.h as f32) * fit_scale,
                            );
                            ui.painter().image(
                                tex.id(),
                                r,
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            let where_text = if sp.kind == Kind::Backdrop {
                                "piso/parede".to_owned()
                            } else {
                                format!("junto de {}", short_name(&sp.group))
                            };
                            let resp = resp.tooltip(format!(
                                "{}
{} × {} px · {where_text}
Arraste para a tela, ou clique para pôr no centro",
                                short_name(&sp.id),
                                sp.w,
                                sp.h,
                            ));
                            if resp.drag_started() {
                                self.fresh = Some((p, s));
                            }
                            if resp.clicked() {
                                clicked_item = Some(s);
                            }
                        }
                    });
                    ui.add_space(10.0);
                }
            });
        if let Some(s) = clicked_item {
            let c = self.center;
            self.place(p, s, c);
        }
    }

    // ------------------------------------------------------------------ canvas

    fn screen(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.y = 0.0;
        self.scene_toolbar(ui);
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, tk.muted);
        let ppp = ctx.pixels_per_point() as f64;

        if self.fit_view && self.composite.w > 0 && rect.width() > 10.0 {
            let m = &self.composite;
            let zx = rect.width() as f64 * ppp * 0.9 / m.w as f64;
            let zy = rect.height() as f64 * ppp * 0.9 / m.h as f64;
            self.zoom = (zx.min(zy).floor() as i32).clamp(1, ZOOM_MAX);
            self.center = [
                (m.gx0 as f64 + m.w as f64 / 2.0).round(),
                (m.gy0 as f64 + m.h as f64 / 2.0).round(),
            ];
            self.fit_view = false;
        }

        if self.grid {
            self.update_floor_mask();
        }

        // zoom with the wheel, around the pointer
        if resp.hovered() {
            // the wheel arrives in smooth steps: accumulate until a whole zoom step
            self.wheel += ui.input(|i| i.smooth_scroll_delta.y);
            let scroll = if self.wheel.abs() >= 24.0 {
                let s = self.wheel.signum();
                self.wheel = 0.0;
                s
            } else {
                0.0
            };
            if scroll != 0.0
                && let Some(hp) = resp.hover_pos()
            {
                let c_phys = [rect.center().x as f64 * ppp, rect.center().y as f64 * ppp];
                let z = self.zoom as f64;
                let g = [
                    self.center[0] + (hp.x as f64 * ppp - c_phys[0]) / z,
                    self.center[1] + (hp.y as f64 * ppp - c_phys[1]) / z,
                ];
                let nz = (self.zoom + if scroll > 0.0 { 1 } else { -1 }).clamp(1, ZOOM_MAX);
                if nz != self.zoom {
                    self.zoom = nz;
                    self.center = [
                        g[0] - (hp.x as f64 * ppp - c_phys[0]) / nz as f64,
                        g[1] - (hp.y as f64 * ppp - c_phys[1]) / nz as f64,
                    ];
                }
            }
        }
        // pan the view (empty area with the left button, or the middle / right button)
        if self.drag.is_none()
            && self.light_drag.is_none()
            && (resp.dragged_by(PointerButton::Middle)
                || resp.dragged_by(PointerButton::Secondary)
                || (resp.dragged_by(PointerButton::Primary) && !resp.drag_started()))
        {
            let d = resp.drag_delta();
            let z = self.zoom as f64;
            self.center[0] -= d.x as f64 * ppp / z;
            self.center[1] -= d.y as f64 * ppp / z;
        }

        let z = self.zoom as f64;
        let c_phys = [
            (rect.center().x as f64 * ppp).round(),
            (rect.center().y as f64 * ppp).round(),
        ];
        let center = self.center;
        // global grid -> screen (points), locked to the physical pixel
        let screen = |g: [f64; 2]| -> Pos2 {
            pos2(
                (((g[0] - center[0]) * z + c_phys[0]).round() / ppp) as f32,
                (((g[1] - center[1]) * z + c_phys[1]).round() / ppp) as f32,
            )
        };
        let to_grid = |p: Pos2| -> [f64; 2] {
            [
                center[0] + (p.x as f64 * ppp - c_phys[0]) / z,
                center[1] + (p.y as f64 * ppp - c_phys[1]) / z,
            ]
        };
        self.pointer = resp.hover_pos().map(to_grid);
        let item_at = |m: &Composite, g: [f64; 2]| -> Option<usize> {
            let q = m.idx(g[0].floor() as i32, g[1].floor() as i32)?;
            (m.item[q] >= 0).then(|| m.item[q] as usize)
        };
        // move gizmo at the selected item's pivot (while dragging it stays at the starting pivot)
        let sel_ok = self.sel.filter(|&s| s < self.items.len());
        let gz: Option<Gizmo> = sel_ok.and_then(|s| {
            let it = &self.items[s];
            let (p, si) = self.lib.resolve(it)?;
            let pk = &self.lib.packs[p];
            let o = screen(light::project(
                &pk.camera,
                scene::world_pivot(pk, &pk.sprites[si], it.pos),
            ));
            Some(Gizmo::new(o, &pk.camera))
        });
        let handle_at = |p: Pos2| -> Option<Handle> { gz.as_ref()?.handle_at(p) };
        let hovered_handle = if self.drag.is_none() && self.fresh.is_none() && !self.placing_light {
            resp.hover_pos().and_then(handle_at)
        } else {
            None
        };
        // cursor: the arrow for the direction the handle moves
        let cursor_for = |a: Handle| match a {
            Handle::Axis(2) => egui::CursorIcon::ResizeVertical,
            Handle::Axis(_) | Handle::Plane(_) | Handle::Center => egui::CursorIcon::Move,
        };
        if let Some(a) = hovered_handle {
            ctx.set_cursor_icon(cursor_for(a));
        }
        if let Some(a) = self.drag.as_ref().and_then(|a| a.handle) {
            ctx.set_cursor_icon(cursor_for(a));
        }

        // point lights: marker nearest to the pointer (within 10 points)
        let markers: Vec<Pos2> = self
            .light
            .lights
            .iter()
            .filter_map(|l| self.light_on_screen(l).map(|(g, _)| screen(g)))
            .collect();
        let light_at = |p: Pos2| -> Option<usize> {
            markers
                .iter()
                .enumerate()
                .map(|(i, m)| (i, m.distance(p)))
                .filter(|(_, d)| *d <= 10.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        if self.placing_light && resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(pp) = resp.interact_pointer_pos()
            && let Some(l) = light_at(pp)
        {
            self.selected_light = Some(l);
            self.sel = None;
            self.focus_tab = Some(Tab::Light);
            self.light_drag = Some(LightDrag {
                light: l,
                pos0: self.light.lights[l].pos,
                pointer0: to_grid(pp),
            });
        }
        if let Some(a) = &self.light_drag {
            if resp.dragged_by(PointerButton::Primary)
                && let Some(pp) = resp.interact_pointer_pos()
                && let Some(cam) = self.lib.camera()
                && a.light < self.light.lights.len()
            {
                let g = to_grid(pp);
                let (dx, dy) = (g[0] - a.pointer0[0], g[1] - a.pointer0[1]);
                let mut pos = a.pos0;
                if ui.input(|i| i.modifiers.shift) {
                    // Shift: up and down (1 px on screen = 1 / (ppm · cos 30°) m)
                    pos[2] = (a.pos0[2] - dy / (cam.ppm * cam.ya[2])).clamp(0.0, 3.5);
                } else {
                    // in the horizontal plane at its height
                    let (a0, a1, b0, b1) = (cam.xa[0], cam.xa[1], -cam.ya[0], -cam.ya[1]);
                    let det = a0 * b1 - a1 * b0;
                    if det.abs() > 1e-9 {
                        let (u, v) = (dx / cam.ppm, dy / cam.ppm);
                        pos[0] += (u * b1 - v * a1) / det;
                        pos[1] += (a0 * v - b0 * u) / det;
                    }
                }
                if pos != self.light.lights[a.light].pos {
                    self.light.lights[a.light].pos = pos;
                    self.light_dirty = true;
                }
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                self.light_drag = None;
            }
        }

        // drag an item with the left button
        if self.light_drag.is_none()
            && !self.placing_light
            && resp.drag_started_by(PointerButton::Primary)
            && let Some(pp) = resp.interact_pointer_pos()
        {
            let g = to_grid(pp);
            if let Some(handle) = handle_at(pp)
                && let Some(it) = sel_ok
            {
                // dragging a gizmo handle
                self.drag = Some(Drag {
                    item: it,
                    pos0: self.items[it].pos,
                    pointer0: g,
                    before: self.items.clone(),
                    handle: Some(handle),
                });
            } else if let Some(it) = item_at(&self.composite, g) {
                self.sel = Some(it);
                self.drag = Some(Drag {
                    item: it,
                    pos0: self.items[it].pos,
                    pointer0: g,
                    before: self.items.clone(),
                    handle: None,
                });
            }
        }
        if let Some(a) = &self.drag {
            if resp.dragged_by(PointerButton::Primary)
                && let Some(pp) = resp.interact_pointer_pos()
            {
                let g = to_grid(pp);
                let (dx, dy) = (g[0] - a.pointer0[0], g[1] - a.pointer0[1]);
                if let Some((p, _)) = self.lib.resolve(&self.items[a.item]) {
                    let st = scene::screen_steps(&self.lib.packs[p]);
                    let mut pos = a.pos0;
                    if let Some(Handle::Axis(k)) = a.handle {
                        // only along the arrow: projects the drag onto the direction of one step
                        let v = st[k];
                        let n = (dx * v[0] + dy * v[1]) / (v[0] * v[0] + v[1] * v[1]).max(1e-9);
                        pos[k] += n.round() as i32;
                    } else if let Some(Handle::Plane(n)) = a.handle {
                        // in the square's plane: its two axes
                        let [i, j] = gizmo::others(n);
                        let [di, dj] = scene::plane_steps(&st, i, j, dx, dy);
                        pos[i] += di;
                        pos[j] += dj;
                    } else if a.handle.is_none() && ui.input(|i| i.modifiers.shift) {
                        pos[2] += (dy / st[2][1]).round() as i32;
                    } else {
                        let [d_a, db] = scene::floor_steps(&st, dx, dy);
                        pos[0] += d_a;
                        pos[1] += db;
                    }
                    let pos = scene::snap(pos, self.snap_of(&self.items[a.item]));
                    if pos != self.items[a.item].pos {
                        self.items[a.item].pos = pos;
                        self.dirty = true;
                    }
                }
            }
            if !self.pinned_drag
                && (resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()))
            {
                let a = self.drag.take().unwrap();
                if self.items != a.before {
                    self.undo.push(a.before);
                    self.redo.clear();
                    self.modified = true;
                }
            }
        }
        if resp.clicked()
            && let Some(pp) = resp.interact_pointer_pos()
        {
            if self.placing_light {
                // places the light a hand's width in front of the clicked surface
                let g = to_grid(pp);
                let m = &self.composite;
                let pos = m
                    .idx(g[0].floor() as i32, g[1].floor() as i32)
                    .and_then(|q| {
                        let cam = self.lib.camera()?;
                        light::point_to_light(&self.lib, &self.effective_items, m, cam, q)
                    });
                if let Some(pos) = pos {
                    self.light.lights.push(PointLight {
                        pos: [pos[0], pos[1], pos[2].max(0.05)],
                        ..Default::default()
                    });
                    self.selected_light = Some(self.light.lights.len() - 1);
                    self.sel = None;
                    self.placing_light = false;
                    self.focus_tab = Some(Tab::Light);
                    self.light_dirty = true;
                }
            } else if let Some(l) = light_at(pp) {
                self.selected_light = Some(l);
                self.sel = None;
                self.focus_tab = Some(Tab::Light);
            } else if handle_at(pp).is_some() {
                // click on the pivot: the selection stays
            } else {
                self.sel = item_at(&self.composite, to_grid(pp));
                if self.sel.is_some() {
                    self.selected_light = None;
                }
            }
        }

        // the scene
        let m = &self.composite;
        if m.w > 0
            && let Some(tex) = &self.tex
        {
            let r = Rect::from_min_max(
                screen([m.gx0 as f64, m.gy0 as f64]),
                screen([(m.gx0 + m.w as i32) as f64, (m.gy0 + m.h as i32) as f64]),
            );
            painter.image(
                tex.id(),
                r,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        // the floor grid (Scene toolbar), under the selection and the gizmo
        if self.grid {
            self.paint_floor_grid(&painter, &tk, &screen);
        }
        // selection outline
        let dash = Stroke::new(2.0, tk.primary);
        for &(x, y, horizontal) in &self.outline {
            let a = screen([x as f64, y as f64]);
            let b = if horizontal {
                screen([x as f64 + 1.0, y as f64])
            } else {
                screen([x as f64, y as f64 + 1.0])
            };
            painter.line_segment([a, b], dash);
        }
        // transparent plane on the floor under the selected item, with the grid and the base height
        if let Some(s) = sel_ok
            && self.fresh.is_none()
            && let Some((p, si)) = self.lib.resolve(&self.items[s])
        {
            let pk = &self.lib.packs[p];
            let cx = scene::world_bbox(pk, &pk.sprites[si], self.items[s].pos);
            let cam = &pk.camera;
            let pt = |x: f64, y: f64, zz: f64| screen(light::project(cam, [x, y, zz]));
            // the floor grid only shows while dragging (when idle, the gizmo stays clean)
            let dragging = self.drag.as_ref().is_some_and(|a| a.item == s);
            if dragging {
                let h2 = self.grid_steps() as f64 * pk.step.h;
                let (x0, y0, x1, y1) = (cx[0] - 2.0 * h2, cx[1] - 2.0 * h2, cx[3] + 2.0 * h2, cx[4] + 2.0 * h2);
                painter.add(Shape::convex_polygon(
                    vec![pt(x0, y0, 0.0), pt(x1, y0, 0.0), pt(x1, y1, 0.0), pt(x0, y1, 0.0)],
                    tk.primary.gamma_multiply(0.10),
                    Stroke::new(1.0, tk.primary.gamma_multiply(0.35)),
                ));
                // grid at the snap spacing (2 steps, 8.8 cm, while items snap step by step); with the floor grid on,
                // that one already shows
                if !self.grid {
                    let thin = Stroke::new(1.0, tk.primary.gamma_multiply(0.20));
                    let mut x = (x0 / h2).ceil() * h2;
                    while x < x1 - 1e-6 {
                        painter.line_segment([pt(x, y0, 0.0), pt(x, y1, 0.0)], thin);
                        x += h2;
                    }
                    let mut y = (y0 / h2).ceil() * h2;
                    while y < y1 - 1e-6 {
                        painter.line_segment([pt(x0, y, 0.0), pt(x1, y, 0.0)], thin);
                        y += h2;
                    }
                }
            }
            // the item's base on the floor and, if it is up high, the base at its height connected to the floor
            let corners = [(cx[0], cx[1]), (cx[3], cx[1]), (cx[3], cx[4]), (cx[0], cx[4])];
            let strong = if dragging {
                Stroke::new(1.5, tk.primary)
            } else {
                Stroke::new(1.0, tk.primary.gamma_multiply(0.6))
            };
            let floor: Vec<Pos2> = corners.iter().map(|&(a, b)| pt(a, b, 0.0)).collect();
            painter.add(Shape::closed_line(floor.clone(), strong));
            let zb = cx[2];
            if zb > 0.02 {
                let high: Vec<Pos2> = corners.iter().map(|&(a, b)| pt(a, b, zb)).collect();
                let tr = Stroke::new(1.0, tk.primary.gamma_multiply(0.8));
                for k in 0..4 {
                    painter.extend(Shape::dashed_line(&[high[k], high[(k + 1) % 4]], tr, 4.0, 3.0));
                    painter.extend(Shape::dashed_line(&[high[k], floor[k]], tr, 4.0, 3.0));
                }
                // height written next to the rightmost post
                let k = (0..4).max_by(|&a, &b| floor[a].x.total_cmp(&floor[b].x)).unwrap_or(0);
                let mid = pos2(high[k].x, (high[k].y + floor[k].y) / 2.0);
                let g = painter.layout_no_wrap(
                    format!("{:.0} cm", zb * 100.0),
                    egui::FontId::proportional(11.0),
                    tk.popover_foreground,
                );
                let r = Rect::from_min_size(mid + vec2(6.0, -g.size().y / 2.0 - 2.0), g.size() + vec2(10.0, 4.0));
                painter.rect(
                    r,
                    tk.radius_sm(),
                    tk.popover,
                    Stroke::new(1.0, tk.border),
                    egui::StrokeKind::Inside,
                );
                painter.galley(r.min + vec2(5.0, 2.0), g, tk.popover_foreground);
            }
        }
        // move gizmo: arrows with cones, plane squares and the center
        if let Some(g) = &gz
            && self.fresh.is_none()
        {
            let active = self.drag.as_ref().and_then(|a| a.handle);
            g.draw(&painter, &tk, hovered_handle, active);
            // while dragging: how far the item moved, in centimeters, next to the pivot
            if let Some(a) = &self.drag
                && a.item < self.items.len()
                && let Some((p, _)) = self.lib.resolve(&self.items[a.item])
            {
                let ps = self.lib.packs[p].step;
                let d = [0, 1, 2].map(|k| self.items[a.item].pos[k] - a.pos0[k]);
                if let Some(txt) = gizmo::displacement(d, ps.h, ps.v) {
                    let gl = painter.layout_no_wrap(
                        txt,
                        egui::FontId::proportional(11.0),
                        tk.popover_foreground,
                    );
                    // below and to the left of the pivot, where no arrow passes
                    let tag_size = gl.size() + vec2(12.0, 6.0);
                    let r = Rect::from_min_size(g.o + vec2(-tag_size.x - 12.0, 12.0), tag_size);
                    painter.rect(
                        r,
                        tk.radius_sm(),
                        tk.popover,
                        Stroke::new(1.0, tk.border),
                        egui::StrokeKind::Inside,
                    );
                    painter.galley(r.min + vec2(6.0, 3.0), gl, tk.popover_foreground);
                }
            }
        }
        // point lights: post down to the floor and the marker in the light's color
        for (i, l) in self.light.lights.iter().enumerate() {
            let Some((g, foot)) = self.light_on_screen(l) else {
                continue;
            };
            let (c, p) = (screen(g), screen(foot));
            let active = self.selected_light == Some(i);
            let [r, gr, b] = l.color.srgb();
            let color = Color32::from_rgb(r, gr, b);
            painter.line_segment([c, p], Stroke::new(1.0, Color32::from_black_alpha(140)));
            painter.circle_filled(p, 2.5, Color32::from_black_alpha(160));
            painter.circle_filled(
                c,
                if active { 8.0 } else { 6.5 },
                Color32::from_black_alpha(90),
            );
            painter.circle_filled(c, if active { 6.5 } else { 5.0 }, color);
            painter.circle_stroke(
                c,
                if active { 6.5 } else { 5.0 },
                Stroke::new(
                    if active { 2.0 } else { 1.5 },
                    if active { tk.primary } else { Color32::WHITE },
                ),
            );
        }
        // floating bar under the selected item (and the gizmo), with a margin, and the right-click menu
        let mut action: Option<Action> = None;
        let rotates = self.can_rotate();
        if let Some(s) = sel_ok
            && self.drag.is_none()
            && self.fresh.is_none()
            && !self.placing_light
            && let Some((p, si)) = self.lib.resolve(&self.items[s])
        {
            let pk = &self.lib.packs[p];
            let sp = &pk.sprites[si];
            let (gx, gy, _, _) = scene::placement(pk, sp, self.items[s].pos);
            let mut target = Rect::from_min_max(
                screen([gx as f64, gy as f64]),
                screen([(gx + sp.w as i32) as f64, (gy + sp.h as i32) as f64]),
            );
            if let Some(g) = &gz {
                target = target.union(g.bounds());
            }
            // and the base on the floor (with the item up high, the posts and the height stay above the bar)
            let cx = scene::world_bbox(pk, sp, self.items[s].pos);
            for (a, b) in [(cx[0], cx[1]), (cx[3], cx[1]), (cx[3], cx[4]), (cx[0], cx[4])] {
                target.extend_with(screen(light::project(&pk.camera, [a, b, 0.0])));
            }
            let target = target.intersect(rect);
            if target.is_positive() {
                let mut open = true;
                Popover::new("cena-ferramentas", target)
                    .align(RectAlign::BOTTOM)
                    .gap(14.0)
                    .keep_on_click_outside()
                    .show(&ctx, &mut open, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let rotation_hint = |d: &str| {
                                if rotates {
                                    d.to_owned()
                                } else {
                                    "Este sprite não tem as outras orientações no pacote".to_owned()
                                }
                            };
                            if ui
                                .add_enabled(rotates, Button::icon_only(Icon::RotateCcw).ghost().sm())
                                .tooltip(rotation_hint("Girar à esquerda (Shift+R)"))
                                .clicked()
                            {
                                action = Some(Action::RotateLeft);
                            }
                            if ui
                                .add_enabled(rotates, Button::icon_only(Icon::RotateCw).ghost().sm())
                                .tooltip(rotation_hint("Girar à direita (R)"))
                                .clicked()
                            {
                                action = Some(Action::RotateRight);
                            }
                            kit::separator_vertical(ui, 18.0);
                            if ui
                                .add(Button::icon_only(Icon::ArrowDownToLine).ghost().sm())
                                .tooltip("Pôr no chão")
                                .clicked()
                            {
                                action = Some(Action::ToFloor);
                            }
                            if ui
                                .add(Button::icon_only(Icon::Copy).ghost().sm())
                                .tooltip("Duplicar (Ctrl+D)")
                                .clicked()
                            {
                                action = Some(Action::Duplicate);
                            }
                            if ui
                                .add(Button::icon_only(Icon::Trash2).ghost().sm())
                                .tooltip("Remover (Del)")
                                .clicked()
                            {
                                action = Some(Action::Remove);
                            }
                        });
                    });
            }
        }
        if resp.secondary_clicked()
            && let Some(pp) = resp.interact_pointer_pos()
            && handle_at(pp).is_none()
        {
            self.sel = item_at(&self.composite, to_grid(pp));
            if self.sel.is_some() {
                self.selected_light = None;
            }
        }
        let has_selection = self.sel.is_some_and(|s| s < self.items.len());
        let rotates = self.can_rotate();
        let mut fit_view = false;
        let mut place_light = false;
        ContextMenu::new(&resp).width(230.0).show(|ui| {
            if has_selection {
                let r = ui.add_enabled_ui(rotates, |ui| {
                    let a = kit::menu_item(ui, MenuItem::new("Girar à direita").icon(Icon::RotateCw).shortcut("R"));
                    let b = kit::menu_item(
                        ui,
                        MenuItem::new("Girar à esquerda").icon(Icon::RotateCcw).shortcut("Shift+R"),
                    );
                    (a.clicked(), b.clicked())
                });
                if r.inner.0 {
                    action = Some(Action::RotateRight);
                }
                if r.inner.1 {
                    action = Some(Action::RotateLeft);
                }
                if kit::menu_item(ui, MenuItem::new("Pôr no chão").icon(Icon::ArrowDownToLine)).clicked() {
                    action = Some(Action::ToFloor);
                }
                if kit::menu_item(ui, MenuItem::new("Duplicar").icon(Icon::Copy).shortcut("Ctrl+D")).clicked() {
                    action = Some(Action::Duplicate);
                }
                kit::menu_separator(ui);
                if kit::menu_item(
                    ui,
                    MenuItem::new("Remover").icon(Icon::Trash2).shortcut("Del").destructive(),
                )
                .clicked()
                {
                    action = Some(Action::Remove);
                }
            } else {
                if kit::menu_item(ui, MenuItem::new("Enquadrar a cena").icon(Icon::Maximize).shortcut("F")).clicked() {
                    fit_view = true;
                }
                if kit::menu_item(ui, MenuItem::new("Pôr luz").icon(Icon::Lightbulb).shortcut("L")).clicked() {
                    place_light = true;
                }
            }
        });
        if let Some(a) = action {
            self.action(a);
        }
        if fit_view {
            self.fit_view = true;
        }
        if place_light {
            self.placing_light = true;
            self.focus_tab = Some(Tab::Light);
        }
        if self.placing_light {
            let r = Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(360.0, 64.0));
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                Alert::new("Clique onde a luz deve ficar")
                    .description("Ela fica um palmo na frente da superfície. Esc cancela.")
                    .icon(Icon::Lightbulb)
                    .show(ui);
            });
        }
        // new sprite coming from the library: ghost snapped to the grid
        if let Some((p, s)) = self.fresh {
            let released = ui.input(|i| i.pointer.any_released());
            let hp = ctx.pointer_hover_pos().filter(|h| rect.contains(*h));
            if let Some(hp) = hp {
                let it = self.item_at(p, s, to_grid(hp));
                let pk = &self.lib.packs[p];
                let sp = &pk.sprites[s];
                let (gx, gy, _, _) = scene::placement(pk, sp, it.pos);
                let (sw, sh) = (sp.w as i32, sp.h as i32);
                let tex = self.thumb(&ctx, p, s);
                let r = Rect::from_min_max(
                    screen([gx as f64, gy as f64]),
                    screen([(gx + sw) as f64, (gy + sh) as f64]),
                );
                painter.image(
                    tex.id(),
                    r,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::from_white_alpha(170),
                );
                if released {
                    self.checkpoint();
                    self.items.push(it);
                    self.sel = Some(self.items.len() - 1);
                    self.fresh = None;
                }
            } else if released {
                self.fresh = None;
            }
        }
        // empty
        if self.items.is_empty() && !self.lib.packs.is_empty() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Arraste sprites da biblioteca para cá, ou use “Abrir sala”",
                egui::FontId::proportional(14.0),
                tk.muted_foreground,
            );
        }
        if !self.missing_list.is_empty() {
            let r = Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(340.0, 64.0));
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                Alert::new(format!("{} itens sem sprite", self.missing_list.len()))
                    .description("Pacote ou sprite fora da biblioteca: ficam de fora da montagem.")
                    .icon(Icon::CircleAlert)
                    .warning()
                    .show(ui);
            });
        }
    }

    // ------------------------------------------------------------------ inspector

    fn inspector(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        let mut sa = ScrollArea::vertical()
            .id_salt("cena-inspetor")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll_to_end) {
            sa = sa.vertical_scroll_offset(100_000.0);
        }
        sa.show(ui, |ui| {
            ui.add_space(12.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            match self.sel.filter(|&s| s < self.items.len()) {
                Some(s) => {
                    self.selection_card(ui, s);
                    self.settings_card(ui, s);
                }
                None => {
                    Card::new().show(ui, |ui| {
                        kit::card_header(
                            ui,
                            "Seleção",
                            "Clique num sprite da tela para selecionar.",
                        );
                    });
                }
            }

            Card::new().show(ui, |ui| {
                let m = &self.composite;
                kit::card_header(
                    ui,
                    "Cena",
                    format!(
                        "{} itens · {} × {} px · montagem em {:.0} ms",
                        self.items.len(),
                        m.w,
                        m.h,
                        m.ms
                    ),
                );
                if ui
                    .add(
                        Button::new("Enquadrar")
                            .icon(Icon::Scan)
                            .outline()
                            .sm()
                            .full_width(),
                    )
                    .tooltip("F")
                    .clicked()
                {
                    self.fit_view = true;
                }
            });

            Card::new().show(ui, |ui| {
                kit::card_header(ui, "Atalhos", "");
                ui.spacing_mut().item_spacing.y = 4.0;
                for (k, d) in [
                    ("← → ↑ ↓", "anda 1 passo no piso"),
                    ("PgUp PgDn", "sobe ou desce 1 px"),
                    ("Shift", "16 passos (1 módulo)"),
                    ("Shift + arrastar", "muda a altura"),
                    ("Del", "remove"),
                    ("Ctrl+D", "duplica"),
                    ("1 – 7", "troca o mapa"),
                    ("L", "põe uma luz pontual"),
                    ("F", "enquadra a cena"),
                    ("Roda", "zoom"),
                    ("Meio / direito", "move a vista"),
                ] {
                    ui.horizontal(|ui| {
                        kit::kbd(ui, k);
                        ui.label(text(d, 12.0, Weight::Regular).color(tk.muted_foreground));
                    });
                }
            });
        });
    }

    // ------------------------------------------------------------------ toolbar

    /// Grid steps as text, with their length in the open pack: "4 passos · 17,7 cm".
    fn steps_text(&self, n: i32) -> String {
        let word = if n == 1 { "passo" } else { "passos" };
        match self.grid_pack() {
            Some(pk) => {
                let cm = format!("{:.1}", pk.step.h * 100.0 * n as f64).replace('.', ",");
                format!("{n} {word} · {cm} cm")
            }
            None => format!("{n} {word}"),
        }
    }

    /// The bar at the top of the Scene tab, as in Unity's Scene view. On the left, the map on screen (Unity's draw
    /// mode), snap and the floor grid, whose carets open their settings; on the right, the view's lighting preset,
    /// object-on-object shadows and the animations.
    fn scene_toolbar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.toolbar_rects.clear();
        kit::toolbar(ui, |ui| {
            // the map on screen
            let map = ToolButton::new(Icon::Layers).label(self.map.label()).menu().show(ui);
            self.toolbar_rects.push((ToolbarControl::Map, map.rect));
            let r = map.button.tooltip("Mapa na tela (teclas 1 a 7)");
            DropdownMenu::new(&r).width(270.0).show(|ui| {
                kit::menu_label(ui, "Mapa");
                kit::menu_description(ui, self.map.description());
                kit::menu_separator(ui);
                for (i, m) in MapKind::ALL.into_iter().enumerate() {
                    let item = MenuItem::new(m.label()).shortcut((i + 1).to_string()).checked(m == self.map);
                    if kit::menu_item(ui, item).clicked() {
                        self.map = m;
                        self.image_dirty = true;
                    }
                }
            });
            kit::toolbar_separator(ui);

            // snap: the button turns it on and off, the caret sets the step
            let snap = ToolButton::new(Icon::Magnet).on(self.snap).split().open(self.snap_open).show(ui);
            self.toolbar_rects.push((ToolbarControl::Snap, snap.button.rect));
            let tip = if self.snap {
                "Snap ligado: arrastar e as setas encaixam na grade"
            } else {
                "Snap desligado: tudo anda de passo em passo"
            };
            if snap.button.tooltip(tip).clicked() {
                self.snap = !self.snap;
            }
            if let Some(c) = snap.caret {
                self.toolbar_rects.push((ToolbarControl::SnapSettings, c.rect));
                if c.tooltip("Ajustes do snap").clicked() {
                    self.snap_open = !self.snap_open;
                }
            }
            let mut open = self.snap_open;
            Popover::new("cena-snap", snap.rect)
                .width(280.0)
                .padding(12)
                .show(&ctx, &mut open, |ui| self.snap_settings(ui));
            self.snap_open = open;

            // the floor grid
            let grid = ToolButton::new(Icon::Grid3x3).on(self.grid).split().open(self.grid_open).show(ui);
            self.toolbar_rects.push((ToolbarControl::Grid, grid.button.rect));
            let tip = if self.grid { "Esconder a grade do chão" } else { "Mostrar a grade no chão" };
            if grid.button.tooltip(tip).clicked() {
                self.grid = !self.grid;
            }
            if let Some(c) = grid.caret {
                self.toolbar_rects.push((ToolbarControl::GridSettings, c.rect));
                if c.tooltip("Ajustes da grade").clicked() {
                    self.grid_open = !self.grid_open;
                }
            }
            let mut open = self.grid_open;
            Popover::new("cena-grid", grid.rect)
                .width(280.0)
                .padding(12)
                .show(&ctx, &mut open, |ui| self.grid_settings(ui));
            self.grid_open = open;

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // right to left: the animations at the end, after the lighting group
                let anim = ToolButton::new(Icon::Play).on(self.animate).show(ui);
                self.toolbar_rects.push((ToolbarControl::Animation, anim.rect));
                let tip = match (self.animated, self.animate) {
                    (false, _) => "Animações: nenhum objeto animado nesta cena",
                    (true, true) => "Animações tocando. Clique para parar",
                    (true, false) => "Animações paradas no primeiro quadro. Clique para tocar",
                };
                if anim.button.tooltip(tip).clicked() {
                    self.animate = !self.animate;
                }
                kit::toolbar_separator(ui);

                let shadows = ToolButton::new(Icon::Blend).on(self.object_shadows).show(ui);
                self.toolbar_rects.push((ToolbarControl::ObjectShadows, shadows.rect));
                if shadows
                    .button
                    .tooltip("Sombra de objeto sobre objeto (o mapa de sombra de cada objeto)")
                    .clicked()
                {
                    self.object_shadows = !self.object_shadows;
                    self.dirty = true;
                }

                let light = ToolButton::new(preset_icon(self.light.preset)).menu().show(ui);
                self.toolbar_rects.push((ToolbarControl::Light, light.rect));
                let r = light.button.tooltip(format!("Iluminação: {}", self.light.preset.label()));
                DropdownMenu::new(&r).align_end().width(240.0).show(|ui| {
                    kit::menu_label(ui, "Iluminação");
                    let current = self.light.preset;
                    // "Personalizada" only shows while it is the one in use (touching a setting of the Light tab)
                    for p in Preset::ALL.into_iter().filter(|p| *p != Preset::Custom || current == Preset::Custom) {
                        let item = MenuItem::new(p.label()).icon(preset_icon(p)).checked(p == current);
                        if kit::menu_item(ui, item).clicked() && p != Preset::Custom && p != current {
                            self.light.apply(p);
                            self.light_dirty = true;
                        }
                    }
                    kit::menu_separator(ui);
                    kit::menu_description(ui, "Direção, intensidade e luzes pontuais na aba Luz.");
                });
            });
        });
    }

    /// The settings under the snap button's caret.
    fn snap_settings(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(text("Snap", 14.0, Weight::Semibold).color(tk.foreground));
        ui.label(
            text("Ao arrastar ou mover com as setas, a posição encaixa na grade.", 12.0, Weight::Regular)
                .color(tk.muted_foreground),
        );
        ui.add_space(4.0);
        info_row(ui, &tk, "Passo dos objetos", &self.steps_text(self.snap_steps));
        let mut v = self.snap_steps as f32;
        ui.add(Slider::new(&mut v, 1.0..=16.0).step(1.0).width(ui.available_width()));
        self.snap_steps = (v.round() as i32).clamp(1, 16);
        let module = self.grid_pack().filter(|pk| pk.module_steps > 1).map(|pk| pk.module_steps);
        let note = match (self.snap, module) {
            (false, _) => "Desligado: tudo anda de passo em passo, até as peças de módulo.".to_owned(),
            (true, Some(n)) => {
                format!("Peças de módulo (piso, parede, porta) encaixam no módulo: {}.", self.steps_text(n))
            }
            (true, None) => "Esta biblioteca não tem peças de módulo.".to_owned(),
        };
        ui.add_space(2.0);
        ui.label(text(note, 12.0, Weight::Regular).color(tk.muted_foreground));
    }

    /// The settings under the grid button's caret.
    fn grid_settings(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(text("Grade", 14.0, Weight::Semibold).color(tk.foreground));
        let mut about = format!("Linhas no chão a cada {}", self.steps_text(self.grid_steps()));
        if self.snap && self.snap_steps > 1 {
            about.push_str(", o passo do snap");
        }
        about.push('.');
        if self.grid_pack().is_some_and(|pk| pk.module_steps > 1) {
            about.push_str(" As do módulo, mais fortes.");
        }
        ui.label(text(about, 12.0, Weight::Regular).color(tk.muted_foreground));
        ui.add_space(4.0);
        info_row(ui, &tk, "Opacidade", &format!("{:.0}%", self.grid_opacity * 100.0));
        ui.add(
            Slider::new(&mut self.grid_opacity, 0.2..=1.0)
                .step(0.05)
                .width(ui.available_width()),
        );
        if !self.grid {
            ui.add_space(2.0);
            ui.label(
                text("Desligada, ela só aparece em volta do objeto arrastado.", 12.0, Weight::Regular)
                    .color(tk.muted_foreground),
            );
        }
    }

    // ------------------------------------------------------------------ lighting

    fn light_panel(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        let Some(cam) = self.lib.camera().cloned() else {
            Card::new().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                kit::card_header(ui, "Iluminação", "Abra uma biblioteca de sprites primeiro.");
            });
            return;
        };
        let before = self.light.clone();
        let mut il = self.light.clone();
        let default_dir = light::default_direction(&cam, self.lib.packs[0].light);

        Card::new().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::card_header(
                ui,
                "Iluminação",
                "Recalculada pelas normais de cada sprite. Os tons continuam os da paleta do acabamento.",
            );
            let mut p = il.preset;
            ui.add(
                Select::new("cena-luz-preset", &mut p)
                    .options(Preset::ALL.iter().map(|p| (*p, p.label().to_owned())))
                    .icon(Icon::Sunset)
                    .width(ui.available_width()),
            );
            if p != il.preset && p != Preset::Custom {
                il.apply(p);
            }
            if ui
                .add_enabled(!il.neutral(), Button::new("Voltar ao padrão").icon(Icon::RotateCcw).outline().sm().full_width())
                .clicked()
            {
                il.apply(Preset::Standard);
            }
        });

        Card::new().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::card_header(ui, "Luz principal", "O sol ou a luz geral da sala.");
            let mut own_flag = il.direction.is_none();
            if ui
                .add(Switch::new(&mut own_flag).label("Direção do acabamento").description("A mesma luz do render dos sprites"))
                .changed()
            {
                il.direction = if own_flag { None } else { Some(default_dir) };
            }
            let [mut rotation, mut alt] = il.direction.unwrap_or(default_dir);
            let where_text = light::describe(&cam, rotation);
            ui.add_enabled_ui(il.direction.is_some(), |ui| {
                info_row(ui, &tk, "Direção", &format!("{rotation:.0}° · {where_text}"));
                ui.add(Slider::new(&mut rotation, 0.0..=359.0).step(1.0).width(ui.available_width()));
                info_row(ui, &tk, "Altura", &format!("{alt:.0}°"));
                ui.add(Slider::new(&mut alt, 5.0..=90.0).step(1.0).width(ui.available_width()));
            });
            if il.direction.is_some() {
                il.direction = Some([rotation, alt]);
            }
            info_row(ui, &tk, "Intensidade", &format!("{:.0}%", il.sun * 100.0));
            ui.add(Slider::new(&mut il.sun, 0.0..=1.6).step(0.02).width(ui.available_width()));
            info_row(ui, &tk, "Cor", temperature(il.sun_color));
            ui.add(Slider::new(&mut il.sun_color, -1.0..=1.0).step(0.05).width(ui.available_width()));
            ui.add_space(2.0);
            ui.add(Switch::new(&mut il.shadows).label("Sombra projetada").description(
                "Na direção do acabamento vale a do render; em outra, é calculada na tela pela profundidade",
            ));
        });

        Card::new().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::card_header(
                ui,
                "Ambiente",
                "Lado escuro, linhas e sombras: a luz que vem de todo lado.",
            );
            info_row(
                ui,
                &tk,
                "Intensidade",
                &format!("{:.0}%", il.ambient * 100.0),
            );
            ui.add(
                Slider::new(&mut il.ambient, 0.0..=1.4)
                    .step(0.02)
                    .width(ui.available_width()),
            );
            info_row(ui, &tk, "Cor", temperature(il.ambient_color));
            ui.add(
                Slider::new(&mut il.ambient_color, -1.0..=1.0)
                    .step(0.05)
                    .width(ui.available_width()),
            );
        });

        Card::new().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::card_header(
                ui,
                "Objetos acesos",
                "Lâmpadas, velas, telas e neon iluminam em volta, na cor deles.",
            );
            info_row(ui, &tk, "Força", &format!("{:.0}%", il.emissive_gain * 100.0));
            ui.add(
                Slider::new(&mut il.emissive_gain, 0.0..=1.5)
                    .step(0.05)
                    .width(ui.available_width()),
            );
            info_row(ui, &tk, "Alcance", &format!("{:.1} m", il.emissive_range));
            ui.add(
                Slider::new(&mut il.emissive_range, 0.3..=3.0)
                    .step(0.1)
                    .width(ui.available_width()),
            );
        });

        Card::new().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::card_header(
                ui,
                "Luzes pontuais",
                format!(
                    "{} na cena. Arraste o marcador; Shift + arrastar muda a altura.",
                    il.lights.len()
                ),
            );
            let b = Button::new(if self.placing_light {
                "Clique na tela…"
            } else {
                "Pôr luz"
            })
            .icon(Icon::Lightbulb)
            .sm()
            .full_width();
            if ui
                .add(if self.placing_light { b } else { b.outline() })
                .tooltip("L")
                .clicked()
            {
                self.placing_light = !self.placing_light;
            }
            let mut remove = None;
            for (i, l) in il.lights.iter_mut().enumerate() {
                ui.add_space(2.0);
                let active = self.selected_light == Some(i);
                let r = ui
                    .horizontal(|ui| {
                        let (rr, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        let [r, g, b] = l.color.srgb();
                        ui.painter()
                            .circle_filled(rr.center(), 6.0, Color32::from_rgb(r, g, b));
                        ui.painter()
                            .circle_stroke(rr.center(), 6.0, Stroke::new(1.0, tk.border));
                        let name = format!("Luz {} · {}", i + 1, l.color.label());
                        let txt = text(
                            name,
                            13.0,
                            if active {
                                Weight::Semibold
                            } else {
                                Weight::Regular
                            },
                        );
                        ui.add(egui::Label::new(txt.color(tk.foreground)).sense(Sense::click()))
                    })
                    .inner;
                if r.clicked() {
                    self.selected_light = if active { None } else { Some(i) };
                    self.sel = None;
                }
                if !active {
                    continue;
                }
                let mut color = l.color;
                ui.add(
                    Select::new(format!("cena-luz-cor-{i}"), &mut color)
                        .options(LightColor::ALL.iter().map(|c| (*c, c.label().to_owned())))
                        .width(ui.available_width()),
                );
                l.color = color;
                info_row(
                    ui,
                    &tk,
                    "Intensidade",
                    &format!("{:.0}%", l.intensity * 100.0),
                );
                ui.add(
                    Slider::new(&mut l.intensity, 0.0..=1.5)
                        .step(0.05)
                        .width(ui.available_width()),
                );
                info_row(ui, &tk, "Alcance", &format!("{:.1} m", l.range));
                ui.add(
                    Slider::new(&mut l.range, 0.3..=3.0)
                        .step(0.1)
                        .width(ui.available_width()),
                );
                let mut h = l.pos[2] as f32;
                info_row(ui, &tk, "Altura", &format!("{h:.2} m"));
                if ui
                    .add(
                        Slider::new(&mut h, 0.0..=3.0)
                            .step(0.05)
                            .width(ui.available_width()),
                    )
                    .changed()
                {
                    l.pos[2] = h as f64;
                }
                if ui
                    .add(
                        Button::new("Remover luz")
                            .icon(Icon::Trash2)
                            .destructive()
                            .sm(),
                    )
                    .tooltip("Del")
                    .clicked()
                {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                il.lights.remove(i);
                self.selected_light = None;
            }
        });

        Card::new().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let ms = self.lit_image.as_ref().map(|i| i.ms).unwrap_or(0.0);
            kit::card_header(ui, "Cálculo", format!("Luz recalculada em {ms:.0} ms."));
        });

        // touching a control (other than the preset choice and the lights) switches to "Personalizada"
        let without_preset = |x: &Lighting| {
            let mut x = x.clone();
            x.lights.clear();
            x.preset = Preset::Standard;
            x
        };
        if il.preset == before.preset && without_preset(&il) != without_preset(&before) {
            il.preset = Preset::Custom;
        }
        if il != before {
            self.light = il;
            self.light_dirty = true;
        }
    }

    fn selection_card(&mut self, ui: &mut Ui, s: usize) {
        let tk = t(ui);
        let it = self.items[s].clone();
        let rotation = self.lib.sprite(&it).map(|sp| (sp.rot, sp.rotations.len() == 4, sp.exact_bbox));
        let elevation = self
            .lib
            .resolve(&it)
            .map(|(p, si)| scene::world_bbox(&self.lib.packs[p], &self.lib.packs[p].sprites[si], it.pos)[2]);
        let info = self.lib.sprite(&it).map(|sp| {
            (
                sp.w,
                sp.h,
                sp.group.clone(),
                sp.kind,
                sp.materials
                    .iter()
                    .map(|m| m.trim_start_matches("px_").replace('_', " "))
                    .collect::<Vec<_>>(),
            )
        });
        Card::new().show(ui, |ui| {
            kit::card_header(ui, short_name(&it.sprite), it.pack.as_str());
            if let Some((w, h, group, kind, mats)) = &info {
                ui.horizontal_wrapped(|ui| {
                    if *kind == Kind::Object && short_name(group) != short_name(&it.sprite) {
                        ui.add(Badge::new(format!("junto de {}", short_name(group))).secondary());
                    }
                    ui.add(
                        Badge::new(if *kind == Kind::Backdrop {
                            "piso/parede"
                        } else {
                            "objeto"
                        })
                        .outline(),
                    );
                    ui.add(Badge::new(format!("{w} × {h} px")).outline());
                });
                if !mats.is_empty() {
                    ui.label(
                        text(
                            format!("Materiais: {}", mats.join(", ")),
                            12.0,
                            Weight::Regular,
                        )
                        .color(tk.muted_foreground),
                    );
                }
            }
            ui.add_space(4.0);
            let mut d = [0i32; 3];
            for (k, name) in ["x", "y", "altura"].iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(text(*name, 13.0, Weight::Medium).color(tk.foreground));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::icon_only(Icon::Plus).outline().xs())
                            .clicked()
                        {
                            d[k] += 1;
                        }
                        ui.label(
                            text(it.pos[k].to_string(), 13.0, Weight::Regular).color(tk.foreground),
                        );
                        if ui
                            .add(Button::icon_only(Icon::Minus).outline().xs())
                            .clicked()
                        {
                            d[k] -= 1;
                        }
                    });
                });
            }
            if d != [0; 3] {
                self.move_selection(d);
            }
            if let Some(z) = elevation {
                info_row(ui, &tk, "base", &format!("{:.0} cm do chão", z.max(0.0) * 100.0));
            }
            if let Some(sp) = self.lib.sprite(&self.items[s])
                && !sp.module.is_empty()
            {
                let n = scene::snap_step(&self.lib, &self.items[s]);
                let m = |v: i32| v / n.max(1);
                info_row(
                    ui,
                    &tk,
                    "módulo",
                    &format!("{} · {} × {} px", sp.module, sp.w, sp.h),
                );
                info_row(
                    ui,
                    &tk,
                    "posição",
                    &format!("módulo {}, {}", m(self.items[s].pos[0]), m(self.items[s].pos[1])),
                );
            }
            if let Some((rot, rotates, exact)) = rotation {
                ui.horizontal(|ui| {
                    ui.label(text("giro", 13.0, Weight::Medium).color(tk.foreground));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(rotates, Button::icon_only(Icon::RotateCw).outline().xs())
                            .tooltip("Girar à direita (R)")
                            .clicked()
                        {
                            self.rotate_selection(-1);
                        }
                        ui.label(
                            text(if rotates { format!("{rot}°") } else { "não gira".into() }, 13.0, Weight::Regular)
                                .color(tk.foreground),
                        );
                        if ui
                            .add_enabled(rotates, Button::icon_only(Icon::RotateCcw).outline().xs())
                            .tooltip("Girar à esquerda (Shift+R)")
                            .clicked()
                        {
                            self.rotate_selection(1);
                        }
                    });
                });
                if !exact {
                    ui.label(
                        text("Pivô estimado pelos pixels (peça sem caixa no pacote)", 12.0, Weight::Regular)
                            .color(tk.muted_foreground),
                    );
                }
            }
            ui.add_space(4.0);
            // two equal columns: the three buttons on a single row overflowed the card width
            let (mut floor, mut dup) = (false, false);
            ui.columns(2, |c| {
                floor = c[0]
                    .add(Button::new("No chão").icon(Icon::ArrowDownToLine).outline().sm().full_width())
                    .tooltip("Desce o item até a base encostar no chão")
                    .clicked();
                dup = c[1]
                    .add(Button::new("Duplicar").icon(Icon::Copy).outline().sm().full_width())
                    .tooltip("Ctrl+D")
                    .clicked();
            });
            if floor {
                self.drop_selection();
            }
            if dup {
                self.duplicate_selection();
            }
            if ui
                .add(Button::new("Remover").icon(Icon::Trash2).destructive().sm().full_width())
                .tooltip("Del")
                .clicked()
            {
                self.remove_selection();
            }
        });
    }

    /// Settings of the selected object: its light (if it is lit), shadow, whether it receives the scene light, and the animation.
    fn settings_card(&mut self, ui: &mut Ui, s: usize) {
        let tk = t(ui);
        let Some(sp) = self.lib.sprite(&self.items[s]) else { return };
        let emits_light = light::emits_light(sp);
        let animated = sp.frames.len() > 1 && sp.fps > 0.0;
        let fps = sp.fps;
        let backdrop = sp.kind == Kind::Backdrop;
        let before = self.items[s].settings.clone();
        let mut a = before.clone();
        let scroll_here = std::mem::take(&mut self.scroll_to_object_card);
        let card = Card::new().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::card_header(
                ui,
                "Objeto",
                "Ajustes só deste item. Ficam salvos na cena.",
            );
            if emits_light {
                ui.add(
                    Switch::new(&mut a.light_on)
                        .label("Ilumina em volta")
                        .description("A luz do objeto aceso, além da força geral da aba Luz"),
                );
                ui.add_enabled_ui(a.light_on, |ui| {
                    info_row(ui, &tk, "Força", &format!("{:.0}%", a.light_strength * 100.0));
                    ui.add(Slider::new(&mut a.light_strength, 0.0..=3.0).step(0.05).width(ui.available_width()));
                    info_row(ui, &tk, "Alcance", &format!("{:.0}%", a.light_range * 100.0));
                    ui.add(Slider::new(&mut a.light_range, 0.3..=2.5).step(0.05).width(ui.available_width()));
                    let mut color = a.light_color;
                    let mut opts: Vec<(Option<LightColor>, String)> = vec![(None, "A do objeto".to_owned())];
                    opts.extend(LightColor::ALL.iter().map(|c| (Some(*c), c.label().to_owned())));
                    ui.add(
                        Select::new(format!("cena-obj-cor-{s}"), &mut color)
                            .options(opts)
                            .icon(Icon::Palette)
                            .width(ui.available_width()),
                    );
                    a.light_color = color;
                });
                ui.add_space(2.0);
            }
            if !backdrop {
                ui.add(
                    Switch::new(&mut a.casts_shadow)
                        .label("Faz sombra")
                        .description("Nos outros objetos, no piso e na parede"),
                );
            }
            ui.add(
                Switch::new(&mut a.receives_light)
                    .label("Recebe a luz da cena")
                    .description("Desligado, fica como saiu do acabamento"),
            );
            if animated {
                ui.add_space(2.0);
                info_row(
                    ui,
                    &tk,
                    "Velocidade",
                    &if a.anim_speed <= 0.0 {
                        "parada".to_owned()
                    } else {
                        format!("{:.0}% · {:.0} quadros/s", a.anim_speed * 100.0, fps * a.anim_speed)
                    },
                );
                ui.add(Slider::new(&mut a.anim_speed, 0.0..=3.0).step(0.05).width(ui.available_width()));
                info_row(ui, &tk, "Defasagem", &format!("{:.1} s", a.anim_phase));
                ui.add(Slider::new(&mut a.anim_phase, 0.0..=2.0).step(0.1).width(ui.available_width()));
            }
            if ui
                .add_enabled(
                    !a.is_default(),
                    Button::new("Voltar ao padrão").icon(Icon::RotateCcw).outline().sm().full_width(),
                )
                .clicked()
            {
                a = scene::ItemSettings::default();
            }
        });
        if scroll_here {
            card.response.scroll_to_me(Some(Align::TOP));
        }
        let released = !ui.input(|i| i.pointer.any_down());
        if a != before {
            // one "undo" per control drag, not one per frame
            if !self.settings_drag {
                self.checkpoint();
            } else {
                self.modified = true;
                self.dirty = true;
            }
            self.items[s].settings = a;
            self.light_dirty = true;
            self.settings_drag = !released;
        } else if released {
            self.settings_drag = false;
        }
    }

    // ------------------------------------------------------------------ hierarchy

    /// Scene tree, as in Unity: Objects, Floor and wall, and Lights. Clicking selects, double-clicking frames the item,
    /// the eye hides it (the item stays in the scene and in the file, but leaves the composition) and the right-click menu has the actions.
    fn hierarchy(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.add(
                Input::new(&mut self.hierarchy_filter)
                    .placeholder("Filtrar")
                    .icon(Icon::Search)
                    .width(ui.available_width() - 4.0),
            );
        });
        ui.add_space(6.0);
        let filter_text = self.hierarchy_filter.trim().to_lowercase();
        // groups: item indices by kind
        let mut objects = Vec::new();
        let mut backdrop = Vec::new();
        for (i, it) in self.items.iter().enumerate() {
            let name = short_name(&it.sprite).to_string();
            if !filter_text.is_empty() && !name.to_lowercase().contains(&filter_text) {
                continue;
            }
            match self.lib.sprite(it).map(|s| s.kind) {
                Some(Kind::Backdrop) => backdrop.push((i, name)),
                _ => objects.push((i, name)),
            }
        }
        objects.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        backdrop.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));

        let scroll_to = if self.sel != self.hierarchy_scroll { self.sel } else { None };
        self.hierarchy_scroll = self.sel;
        let mut action: Option<(usize, &'static str)> = None;
        let mut light_sel: Option<usize> = None;
        ScrollArea::vertical()
            .id_salt("cena-hier")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (title_text, list, open) in [
                    ("Objetos", &objects, true),
                    ("Piso e parede", &backdrop, false),
                ] {
                    let id = ui.make_persistent_id(("cena-hier-grupo", title_text));
                    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open)
                        .show_header(ui, |ui| {
                            ui.label(text(title_text, 12.0, Weight::Semibold).color(tk.foreground));
                            ui.label(
                                text(format!("{}", list.len()), 11.0, Weight::Regular)
                                    .color(tk.muted_foreground),
                            );
                        })
                        .body(|ui| {
                            for (i, name) in list.iter() {
                                if let Some(a) = self.hierarchy_row(ui, &tk, *i, name, scroll_to == Some(*i)) {
                                    action = Some((*i, a));
                                }
                            }
                        });
                }
                let id = ui.make_persistent_id("cena-hier-luzes");
                egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
                    .show_header(ui, |ui| {
                        ui.label(text("Luzes", 12.0, Weight::Semibold).color(tk.foreground));
                        ui.label(
                            text(format!("{}", self.light.lights.len()), 11.0, Weight::Regular)
                                .color(tk.muted_foreground),
                        );
                    })
                    .body(|ui| {
                        if self.light.lights.is_empty() {
                            ui.label(
                                text("Nenhuma luz pontual (tecla L)", 12.0, Weight::Regular)
                                    .color(tk.muted_foreground),
                            );
                        }
                        for (l, light) in self.light.lights.iter().enumerate() {
                            let marked = self.selected_light == Some(l);
                            let (r, resp) =
                                ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click());
                            let backdrop = if marked {
                                tk.primary.gamma_multiply(0.18)
                            } else if resp.hovered() {
                                tk.accent
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(r, 4.0, backdrop);
                            let c = light.color.srgb();
                            ui.painter().circle_filled(
                                egui::pos2(r.left() + 14.0, r.center().y),
                                4.5,
                                Color32::from_rgb(c[0], c[1], c[2]),
                            );
                            ui.painter().text(
                                egui::pos2(r.left() + 26.0, r.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("Luz {} · {}", l + 1, light.color.label()),
                                egui::FontId::proportional(12.5),
                                tk.foreground,
                            );
                            if resp.clicked() {
                                light_sel = Some(l);
                            }
                        }
                    });
            });
        if let Some(l) = light_sel {
            self.selected_light = Some(l);
            self.sel = None;
            self.dirty = true;
            self.focus_tab = Some(Tab::Light);
        }
        if let Some((i, a)) = action {
            match a {
                "select" => {
                    self.sel = Some(i);
                    self.selected_light = None;
                    self.dirty = true;
                }
                "focus" => {
                    self.sel = Some(i);
                    self.focus_item(i);
                }
                "toggle_hidden" => {
                    self.items[i].hidden = !self.items[i].hidden;
                    if self.items[i].hidden && self.sel == Some(i) {
                        self.sel = None;
                    }
                    self.checkpoint();
                }
                "duplicate" => {
                    self.sel = Some(i);
                    self.duplicate_selection();
                }
                "remove" => {
                    self.sel = Some(i);
                    self.remove_selection();
                }
                "to_floor" => {
                    self.sel = Some(i);
                    self.drop_selection();
                }
                _ => {}
            }
        }
    }

    /// One hierarchy row: eye, name and rotation badge. Returns the requested action.
    fn hierarchy_row(
        &self,
        ui: &mut Ui,
        tk: &kit::tokens::Tokens,
        i: usize,
        name: &str,
        scroll_to: bool,
    ) -> Option<&'static str> {
        let it = &self.items[i];
        let marked = self.sel == Some(i);
        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click());
        let backdrop = if marked {
            tk.primary.gamma_multiply(0.18)
        } else if resp.hovered() {
            tk.accent
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(r, 4.0, backdrop);
        if scroll_to {
            resp.scroll_to_me(Some(Align::Center));
        }
        // eye
        let eye = egui::Rect::from_center_size(egui::pos2(r.left() + 13.0, r.center().y), egui::vec2(18.0, 18.0));
        let ro = ui.interact(eye, ui.scope_id().with(("eye", i)), Sense::click());
        let eye_color = if it.hidden { tk.muted_foreground.gamma_multiply(0.6) } else { tk.muted_foreground };
        kit::paint_icon(ui.painter(), eye.center(), if it.hidden { Icon::EyeOff } else { Icon::Eye }, 13.0, eye_color);
        let color_name = if it.hidden {
            tk.muted_foreground
        } else if marked {
            tk.foreground
        } else {
            tk.foreground.gamma_multiply(0.92)
        };
        ui.painter().text(
            egui::pos2(r.left() + 28.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(12.5),
            color_name,
        );
        let mut suffix = Vec::new();
        if let Some(s) = self.lib.sprite(it)
            && s.frames.len() > 1
        {
            suffix.push("anim".to_string());
        }
        if let Some((_, g)) = it.sprite.split_once('@') {
            suffix.push(format!("{g}°"));
        }
        if !suffix.is_empty() {
            ui.painter().text(
                egui::pos2(r.right() - 6.0, r.center().y),
                egui::Align2::RIGHT_CENTER,
                suffix.join(" · "),
                egui::FontId::proportional(11.0),
                tk.muted_foreground,
            );
        }
        let mut out = None;
        if ro.clicked() {
            out = Some("toggle_hidden");
        } else if resp.double_clicked() {
            out = Some("focus");
        } else if resp.clicked() {
            out = Some("select");
        }
        resp.context_menu(|ui| {
            if ui.button("Enquadrar").clicked() {
                out = Some("focus");
                ui.close();
            }
            if ui.button(if it.hidden { "Mostrar" } else { "Esconder" }).clicked() {
                out = Some("toggle_hidden");
                ui.close();
            }
            if ui.button("Pôr no chão").clicked() {
                out = Some("to_floor");
                ui.close();
            }
            if ui.button("Duplicar").clicked() {
                out = Some("duplicate");
                ui.close();
            }
            if ui.button("Remover").clicked() {
                out = Some("remove");
                ui.close();
            }
        });
        out
    }

    /// Centers the view on the item (double-click in the hierarchy).
    fn focus_item(&mut self, i: usize) {
        if let Some((p, si)) = self.lib.resolve(&self.items[i]) {
            let pk = &self.lib.packs[p];
            let sp = &pk.sprites[si];
            let (gx, gy, _, _) = scene::placement(pk, sp, self.items[i].pos);
            self.center = [
                (gx as f64 + sp.w as f64 / 2.0).round(),
                (gy as f64 + sp.h as f64 / 2.0).round(),
            ];
            self.zoom = self.zoom.max(4);
        }
        self.dirty = true;
    }

    // ------------------------------------------------------------------ status bar

    fn status(&mut self, ui: &mut Ui) {
        let tk = t(ui);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui
                .add(Button::icon_only(Icon::ZoomOut).ghost().xs())
                .tooltip("Diminuir")
                .clicked()
            {
                self.zoom = (self.zoom - 1).max(1);
            }
            ui.label(text(format!("{}×", self.zoom), 12.0, Weight::Medium).color(tk.foreground));
            if ui
                .add(Button::icon_only(Icon::ZoomIn).ghost().xs())
                .tooltip("Aumentar")
                .clicked()
            {
                self.zoom = (self.zoom + 1).min(ZOOM_MAX);
            }
            kit::separator_vertical(ui, 14.0);
            if let Some(g) = self.pointer {
                let (gx, gy) = (g[0].floor() as i32, g[1].floor() as i32);
                let under = self
                    .composite
                    .idx(gx, gy)
                    .and_then(|q| {
                        (self.composite.item[q] >= 0).then(|| self.composite.item[q] as usize)
                    })
                    .and_then(|i| self.items.get(i))
                    .map(|i| format!(" · {}", short_name(&i.sprite)))
                    .unwrap_or_default();
                ui.label(
                    text(format!("px {gx}, {gy}{under}"), 12.0, Weight::Regular)
                        .color(tk.muted_foreground),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    text(
                        format!("{} · {}", self.map.label(), self.lib.root.display()),
                        12.0,
                        Weight::Regular,
                    )
                    .color(tk.muted_foreground),
                );
            });
        });
    }
}

impl eframe::App for CenaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(mut capture) = self.capture.take() {
            if self.script.is_empty() {
                let steps = shot_scene_steps().unwrap_or_else(capture_steps);
                let names: Vec<&str> = steps.iter().map(|s| s.0).collect();
                if let Tick::Setup(i) = capture.tick(&ctx, &names) {
                    (steps[i].1)(self, &ctx);
                    if !self.script.is_empty() {
                        self.play(&Scripted::SETTLE);
                    }
                }
            } else {
                // the step's input is still playing: the screenshot waits for it (the window stays hidden, as
                // `Capture::tick` keeps it)
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                ctx.request_repaint();
            }
            self.capture = Some(capture);
        }
        self.shortcuts(&ctx);
        self.sync_update(&ctx);
        self.refresh(&ctx);
        kit::window_fix_restored_size(&ctx, MIN_SIZE.into(), DEFAULT_SIZE.into());
        let tk = kit::tokens(&ctx);

        egui::Panel::top("cena-header")
            .resizable(false)
            .exact_size(HEADER_H)
            .frame(Frame::new().fill(tk.background).inner_margin(Margin {
                left: 14,
                right: 12,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| self.header(ui));

        egui::Panel::bottom("cena-status")
            .resizable(false)
            .exact_size(STATUS_H)
            .frame(Frame::new().fill(tk.background).inner_margin(Margin {
                left: 10,
                right: 12,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| self.status(ui));

        // the dockable tabs fill the rest of the window (and the detached windows)
        if let Some(a) = self.focus_tab.take() {
            // While a tab is maximized this only brings `a` to the front of its group, ready for when the layout
            // comes back: the maximized view stays (dragging a light on the maximized canvas asks for the Light tab
            // on every click, and leaving the view then would move the canvas under the pointer).
            let st = self.docked.space.state_mut();
            if let Some(path) = st.find_tab(&a) {
                let _ = st.set_active_tab(path);
            }
        }
        // a tab of the layout dragged from a detached window brings the layout back, so its drop targets show
        if self.maximized.is_some() && layout_dragged(&ctx, &self.docked) {
            self.maximized = None;
        }
        Maximized::check(&mut self.maximized, &self.docked);
        let mut docked = std::mem::replace(&mut self.docked, crate::docking::default_layout());
        let mut maximized = self.maximized.take();
        let style = tab_style(&ctx, &tk);
        let title_font = egui::TextStyle::Button.resolve(&ctx.global_style());
        crate::docking::translate_labels(&mut docked);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(tk.border))
            .show(ui, |ui| {
                self.tab_titles.clear();
                self.tab_bodies.clear();
                self.hovered_tab = None;
                let mut viewer = DockViewer {
                    app: self,
                    main: true,
                    maximized: maximized.as_ref().map(|m| m.tab),
                    title_font,
                };
                let area = match &mut maximized {
                    // only the maximized tab, in a dock of its own: the layout stays as it was
                    Some(m) => egui_stack::DockArea::dock(&mut m.space, MAIN_DOCK)
                        .draggable_tabs(false)
                        .group_handles(egui_stack::GroupHandles::NONE)
                        .show_builtin_tab_menu(false)
                        .group_context_menus(false),
                    None => egui_stack::DockArea::dock(&mut docked.space, MAIN_DOCK),
                };
                area.style(style.clone())
                    .show_close_buttons(false)
                    .show_add_buttons(false)
                    .show_leaf_close_all_buttons(false)
                    .show_leaf_collapse_buttons(false)
                    .show_inside(ui, &mut viewer);
            });
        {
            let mut viewer = DockViewer {
                app: self,
                main: false,
                maximized: None,
                title_font: egui::FontId::default(),
            };
            docked
                .floats()
                .style(style)
                .work_area(
                    egui_stack::WorkArea::new()
                        .space()
                        .outside(egui_stack::Outside::Native),
                )
                .show(&ctx, &mut viewer);
        }
        self.docked = docked;
        self.maximized = maximized;
        if let Some(tab) = self.maximize_request.take() {
            Maximized::toggle(&mut self.maximized, &self.docked, tab);
            ctx.request_repaint();
        }
        if self.animated && self.animate && self.capture.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(25));
        }

        // what changed in this frame shows in the next one
        if self.dirty
            || self.image_dirty
            || self.drag.is_some()
            || self.fresh.is_some()
            || self.fit_view
        {
            ctx.request_repaint();
        }
        kit::show_toasts(&ctx);
        kit::window_resize_handles(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.capture.is_some() {
            return;
        }
        eframe::set_value(storage, eframe::APP_KEY, self);
    }

    /// Capture mode only: plays the step's scripted input (see `Scripted`) as real egui events.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.capture.is_none() || raw.viewport_id != egui::ViewportId::ROOT {
            return;
        }
        let Some(&next) = self.script.front() else { return };
        let pos = self.script_pointer;
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        match next {
            Scripted::ToTitle(tab) | Scripted::ToBody(tab) => {
                let drawn = match next {
                    Scripted::ToTitle(_) => &self.tab_titles,
                    _ => &self.tab_bodies,
                };
                // not drawn yet: try again on the next frame
                let Some(p) = drawn.iter().find(|(t, _)| *t == tab).map(|(_, r)| r.center()) else {
                    return;
                };
                self.script_pointer = p;
                raw.events.push(egui::Event::PointerMoved(p));
            }
            Scripted::ToControl(control) => {
                let Some(p) = self.toolbar_rects.iter().find(|(c, _)| *c == control).map(|(_, r)| r.center())
                else {
                    return;
                };
                self.script_pointer = p;
                raw.events.push(egui::Event::PointerMoved(p));
            }
            Scripted::Click => raw.events.extend([button(true), button(false)]),
            Scripted::Press => raw.events.push(button(true)),
            Scripted::Release => raw.events.push(button(false)),
            Scripted::MoveBy(d) => {
                self.script_pointer += d;
                raw.events.push(egui::Event::PointerMoved(self.script_pointer));
            }
            Scripted::RightClick => {
                for pressed in [true, false] {
                    raw.events.push(egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            Scripted::Wheel(dy) => raw.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, dy),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            }),
            Scripted::ShiftSpace => {
                raw.events.push(egui::Event::ModifiersChanged(Modifiers::SHIFT));
                for pressed in [true, false] {
                    raw.events.push(egui::Event::Key {
                        key: Key::Space,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Modifiers::SHIFT,
                    });
                }
                raw.events.push(egui::Event::ModifiersChanged(Modifiers::NONE));
            }
            Scripted::Gone => raw.events.push(egui::Event::PointerGone),
            Scripted::Hold(secs) => {
                let time = raw.time.unwrap_or(0.0);
                let until = *self.script_hold.get_or_insert(time + secs);
                if time < until {
                    return;
                }
                self.script_hold = None;
            }
        }
        self.script.pop_front();
    }
}

/// A tab or a tab group of the layout is being dragged (from a detached window, while a tab is maximized).
fn layout_dragged(ctx: &egui::Context, docked: &egui_stack::Docked<Tab>) -> bool {
    let id = docked.space.id();
    docked.space.dragging().is_some()
        || egui_stack::DockArea::dragged_tab(ctx, id).is_some()
        || egui_stack::DockArea::dragged_node(ctx, id).is_some()
}

// ------------------------------------------------------------------ dockable tabs

/// The tab look with the design-system colors: tab bar on the background, active tab on the card, thin dividers
/// that light up on hover (dragging resizes, as in Blender).
fn tab_style(ctx: &egui::Context, tk: &kit::tokens::Tokens) -> egui_stack::Style {
    let mut st = egui_stack::Style::from_egui(&ctx.global_style());
    st.dock_area_padding = None;
    st.main_surface_border_stroke = Stroke::NONE;
    st.separator.width = 1.0;
    st.separator.extra_interact_width = 4.0;
    st.separator.color_idle = tk.border;
    st.separator.color_hovered = tk.ring;
    st.separator.color_dragged = tk.primary;
    st.tab_bar.bg_fill = tk.background;
    st.tab_bar.height = 30.0;
    st.tab_bar.hline_color = tk.border;
    st.tab_bar.corner_radius = egui::CornerRadius::ZERO;
    let base = egui_stack::TabInteractionStyle {
        outline_color: Color32::TRANSPARENT,
        corner_radius: egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 },
        bg_fill: tk.background,
        text_color: tk.muted_foreground,
    };
    let active = egui_stack::TabInteractionStyle {
        outline_color: tk.border,
        bg_fill: tk.card,
        text_color: tk.foreground,
        ..base.clone()
    };
    st.tab.inactive = base.clone();
    st.tab.inactive_with_kb_focus = base.clone();
    st.tab.hovered = egui_stack::TabInteractionStyle {
        bg_fill: tk.accent,
        text_color: tk.accent_foreground,
        ..base.clone()
    };
    st.tab.active = active.clone();
    st.tab.focused = active.clone();
    st.tab.active_with_kb_focus = active.clone();
    st.tab.focused_with_kb_focus = active;
    st.tab.tab_body.bg_fill = tk.card;
    st.tab.tab_body.stroke = Stroke::NONE;
    st.tab.tab_body.inner_margin = Margin::ZERO;
    st.tab.tab_body.corner_radius = egui::CornerRadius::ZERO;
    st.tab.hline_below_active_tab_name = false;
    st.tab.padding = 10.0;
    st.overlay.selection_color = tk.primary.gamma_multiply(0.25);
    st
}

/// Draws each tab with the app content.
struct DockViewer<'a> {
    app: &'a mut CenaApp,
    /// Drawing the main window's dock, or the maximized tab in its place (a detached window has nothing to
    /// maximize: it already shows its tabs on their own).
    main: bool,
    /// The tab maximized in the main window, if any.
    maximized: Option<Tab>,
    /// Font of the tab titles (the maximized tab's title carries an icon after its name).
    title_font: egui::FontId,
}

impl egui_stack::TabViewer for DockViewer<'_> {
    type Tab = Tab;

    #[allow(deprecated)]
    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::new(("cena-aba", *tab))
    }

    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        if self.main && self.maximized == Some(*tab) {
            // the maximized tab: its name and a "minimize" icon (the color is the tab style's)
            let mut job = egui::text::LayoutJob::default();
            job.append(
                tab.title_text(),
                0.0,
                egui::TextFormat {
                    font_id: self.title_font.clone(),
                    color: Color32::PLACEHOLDER,
                    valign: Align::Center,
                    ..Default::default()
                },
            );
            job.append(
                &Icon::Minimize2.unicode().to_string(),
                6.0,
                egui::TextFormat {
                    font_id: egui::FontId::new(12.0, kit::icons::family()),
                    color: Color32::PLACEHOLDER,
                    valign: Align::Center,
                    ..Default::default()
                },
            );
            return job.into();
        }
        tab.title_text().into()
    }

    fn on_tab_button(&mut self, tab: &mut Tab, response: &egui::Response) {
        if !self.main {
            return;
        }
        self.app.tab_titles.push((*tab, response.rect));
        if response.double_clicked() {
            self.app.maximize_request = Some(*tab);
        }
        if self.maximized == Some(*tab) {
            let _ = response.clone().on_hover_text("Clique duplo para restaurar");
        }
    }

    fn context_menu(&mut self, ui: &mut Ui, tab: &mut Tab, _path: egui_stack::TabPath) {
        if !self.main {
            return;
        }
        let label = if self.maximized.is_some() { "Restaurar layout" } else { "Maximizar" };
        if ui.button(label).clicked() {
            self.app.maximize_request = Some(*tab);
            ui.close();
        }
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Tab) {
        if self.main {
            let body = ui.max_rect();
            self.app.tab_bodies.push((*tab, body));
            if ui.rect_contains_pointer(body) {
                self.app.hovered_tab = Some(*tab);
            }
        }
        // The same widget ids wherever the tab is drawn (its place in the layout, maximized, a detached window):
        // its scroll positions and open sections stay as they were when it moves or is maximized.
        let scope = UiBuilder::new().scope_id(egui::Id::unique(("cena-tab-body", *tab)));
        let app = &mut *self.app;
        ui.scope_builder(scope, |ui| match tab {
            Tab::Scene => app.screen(ui),
            Tab::Library => {
                Frame::new()
                    .inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 0 })
                    .show(ui, |ui| app.library(ui));
            }
            Tab::Hierarchy => {
                Frame::new()
                    .inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 0 })
                    .show(ui, |ui| app.hierarchy(ui));
            }
            Tab::Inspector => {
                Frame::new()
                    .inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 0 })
                    .show(ui, |ui| app.inspector(ui));
            }
            Tab::Light => {
                Frame::new()
                    .inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 0 })
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("cena-luz")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.add_space(12.0);
                                ui.spacing_mut().item_spacing.y = 10.0;
                                app.light_panel(ui);
                                ui.add_space(12.0);
                            });
                    });
            }
            // gone from every layout once loaded (`complete_layout`)
            Tab::RetiredTools => {}
        });
    }

    fn is_closeable(&self, _tab: &Tab) -> bool {
        false
    }

    fn closeable(&mut self, _tab: &mut Tab) -> bool {
        false
    }

    fn scroll_bars(&self, _tab: &Tab) -> [bool; 2] {
        [false, false]
    }

    fn allowed_in_windows(&self, tab: &mut Tab) -> bool {
        // the scene canvas always stays in the main window; the other tabs can leave it
        *tab != Tab::Scene
    }
}
