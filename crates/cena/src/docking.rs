//! Dockable tabs of Cena: Scene, Library, Hierarchy, Inspector and Light. Each tab can be dragged elsewhere,
//! resized by the dividers (as in Blender) and detached: dropped inside the window it becomes a floating
//! window; dropped outside the main window it becomes its own OS window (as in Unity). Closing the detached
//! window puts the tabs back where they were. Double-clicking a tab title maximizes it (it alone fills the main
//! window, as in Unity) and double-clicking again restores the layout. The layout is saved with the app.

use eframe::egui;
use egui_stack::layout::Layout;
use egui_stack::{DockRules, DockSpace, Docked, NodeIndex};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tab {
    Scene,
    Library,
    Hierarchy,
    Inspector,
    Light,
    /// The "Ferramentas" tab of 0.1.4 (snap and grid), replaced by the toolbar of the Scene tab. Kept only so the
    /// layouts 0.1.4 saved still load: [`complete_layout`] takes it out of them.
    #[serde(rename = "Tools")]
    RetiredTools,
}

impl Tab {
    pub const ALL_TABS: [Tab; 5] = [
        Tab::Scene,
        Tab::Library,
        Tab::Hierarchy,
        Tab::Inspector,
        Tab::Light,
    ];

    pub fn title_text(self) -> &'static str {
        match self {
            Tab::Scene => "Cena",
            Tab::Library => "Biblioteca",
            Tab::Hierarchy => "Hierarquia",
            Tab::Inspector => "Inspetor",
            Tab::Light => "Luz",
            Tab::RetiredTools => "Ferramentas",
        }
    }
}

/// The dock filling the main window (the other docks are the detached windows).
pub const MAIN_DOCK: &str = "main";

/// Library on the left, the scene view in the middle, Hierarchy at the top right and Inspector + Light below it.
pub fn default_layout() -> Docked<Tab> {
    let mut space = DockSpace::new();
    space.add_dock(MAIN_DOCK, DockRules::default(), vec![Tab::Scene]);
    let tree = space.dock_mut(MAIN_DOCK).expect("main dock");
    let [center, _] = tree.split_left(NodeIndex::root(), 0.20, vec![Tab::Library]);
    let [_, right] = tree.split_right(center, 0.74, vec![Tab::Hierarchy]);
    tree.split_below(right, 0.40, vec![Tab::Inspector, Tab::Light]);
    Docked::new(Layout::single(MAIN_DOCK), space)
}

/// A tab filling the whole dock area of the main window (double-click on its title, as in Unity). The layout is
/// left as it is: a separate one-tab dock is drawn in its place, so restoring brings back every split, size, tab
/// order and active tab exactly. Never saved: a restart opens the normal layout.
pub struct Maximized {
    pub tab: Tab,
    /// The one-tab dock drawn instead of the main dock. Its tab cannot be dragged anywhere: there is nowhere to drop
    /// it while the layout is hidden.
    pub space: DockSpace<Tab>,
}

impl Maximized {
    pub fn new(tab: Tab) -> Self {
        // two spaces drawn in the same frame need different ids, or they share one drag state
        let mut space = DockSpace::new().with_id(egui::Id::unique("cena-maximized-tab"));
        space.add_dock(MAIN_DOCK, DockRules::default(), vec![tab]);
        Self { tab, space }
    }

    /// Double-click on a tab title (or Shift+Space over a tab): maximizes `tab`, or restores the layout when a tab
    /// is already maximized. Only tabs docked in the main window can be maximized; a detached window is already
    /// on its own.
    pub fn toggle(current: &mut Option<Maximized>, layout: &Docked<Tab>, tab: Tab) {
        *current = match current.take() {
            Some(_) => None,
            None if in_main_dock(layout, tab) => Some(Maximized::new(tab)),
            None => None,
        };
    }

    /// Restores the layout when the maximized tab is no longer in the main dock (the layout was replaced, or the
    /// tab was moved out by code), so nothing is left pointing at a tab that is somewhere else.
    pub fn check(current: &mut Option<Maximized>, layout: &Docked<Tab>) {
        if current.as_ref().is_some_and(|m| !in_main_dock(layout, m.tab)) {
            *current = None;
        }
    }
}

/// `tab` is in the main window's dock (not in a detached window).
pub fn in_main_dock(layout: &Docked<Tab>, tab: Tab) -> bool {
    let space = &layout.space;
    space
        .state()
        .find_tab(&tab)
        .is_some_and(|path| space.dock_surface(MAIN_DOCK) == Some(path.surface))
}

/// Makes a saved layout fit this version: a tab this version no longer has is taken out (the rest of the layout
/// stays as the user left it), and a tab added since it was saved joins the Inspector's group, behind the tab shown
/// there. Returns `false` for a layout that cannot be used (a tab twice, or no Inspector to put a new tab next to):
/// the caller falls back to the default layout.
pub fn complete_layout(d: &mut Docked<Tab>) -> bool {
    drop_retired_tabs(d);
    let tabs: Vec<Tab> = d.space.state().iter_all_tabs().map(|(_, t)| *t).collect();
    if (1..tabs.len()).any(|i| tabs[..i].contains(&tabs[i])) {
        return false;
    }
    for tab in Tab::ALL_TABS.into_iter().filter(|t| !tabs.contains(t)) {
        let state = d.space.state_mut();
        let Some(path) = state.find_tab(&Tab::Inspector) else {
            return false;
        };
        let Ok(leaf) = state.leaf_mut(path.node_path()) else {
            return false;
        };
        leaf.tabs.push(tab);
    }
    true
}

/// Takes the tabs this version no longer has out of a saved layout. Their group closes if it is left empty, and so
/// does a detached window.
fn drop_retired_tabs(d: &mut Docked<Tab>) {
    while let Some(path) = d.space.state().find_tab(&Tab::RetiredTools) {
        if d.space.state_mut().remove_tab(path).is_none() {
            break;
        }
        let space = &d.space;
        let empty: Vec<String> = space
            .dock_names()
            .filter(|name| *name != MAIN_DOCK)
            .filter(|name| {
                space
                    .dock_surface(name)
                    .is_some_and(|s| !space.state().iter_all_tabs().any(|(p, _)| p.surface == s))
            })
            .map(str::to_owned)
            .collect();
        if !empty.is_empty() {
            for name in empty {
                d.space.remove_dock(&name);
            }
            // the window that showed the dock goes too
            d.repair();
        }
    }
}

/// The tab menu in Portuguese (right-clicking a tab offers "Destacar em janela").
pub fn translate_labels(d: &mut Docked<Tab>) {
    {
        let m = &mut d.space.state_mut().translations.tab_context_menu;
        if m.eject_button != "Destacar em janela" {
            m.eject_button = "Destacar em janela".into();
            m.close_button = "Fechar".into();
            m.hide_tab_bar_button = "Esconder a barra de abas".into();
            m.show_tab_bar_button = "Mostrar a barra de abas".into();
            m.move_group_menu = "Mover grupo".into();
            m.move_group_new_window = "Para uma janela nova".into();
            m.eject_group_button = "Destacar o grupo em janela".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(d: &Docked<Tab>) -> String {
        serde_json::to_string(d).expect("layout serializes")
    }

    /// Moves `tab` out of the main dock into a detached window, as dragging it out does.
    fn detach(d: &mut Docked<Tab>, tab: Tab) {
        let path = d.space.state().find_tab(&tab).expect("tab in the layout");
        let rect = egui::Rect::from_min_size(egui::pos2(700.0, 180.0), egui::vec2(300.0, 420.0));
        d.space
            .float_out(path, rect, |t| egui::Id::unique(*t))
            .expect("tab floated out");
    }

    #[test]
    fn every_tab_of_the_default_layout_can_be_maximized() {
        let d = default_layout();
        for tab in Tab::ALL_TABS {
            let mut m = None;
            Maximized::toggle(&mut m, &d, tab);
            let m = m.expect("maximized");
            assert_eq!(m.tab, tab);
            // the one-tab dock holds that tab only, under an id of its own
            let tabs: Vec<Tab> = m.space.state().iter_all_tabs().map(|(_, t)| *t).collect();
            assert_eq!(tabs, [tab]);
            assert_ne!(m.space.id(), d.space.id());
        }
    }

    #[test]
    fn double_click_again_restores_the_same_layout() {
        let mut d = default_layout();
        // a layout of the user's own: Light in front of Inspector
        let st = d.space.state_mut();
        let path = st.find_tab(&Tab::Light).unwrap();
        let _ = st.set_active_tab(path);
        let before = saved(&d);
        let mut m = None;
        Maximized::toggle(&mut m, &d, Tab::Inspector);
        assert!(m.as_ref().is_some_and(|m| m.tab == Tab::Inspector));
        Maximized::check(&mut m, &d);
        assert!(m.is_some(), "the maximized tab is still in the main dock");
        // the second double-click comes from the maximized tab's own title
        Maximized::toggle(&mut m, &d, Tab::Inspector);
        assert!(m.is_none());
        assert_eq!(saved(&d), before);
    }

    /// The layout 0.1.4 saved by default: Inspector + Light + Tools below the Hierarchy.
    fn layout_0_1_4() -> Docked<Tab> {
        let mut space = DockSpace::new();
        space.add_dock(MAIN_DOCK, DockRules::default(), vec![Tab::Scene]);
        let tree = space.dock_mut(MAIN_DOCK).unwrap();
        let [center, _] = tree.split_left(NodeIndex::root(), 0.20, vec![Tab::Library]);
        let [_, right] = tree.split_right(center, 0.74, vec![Tab::Hierarchy]);
        tree.split_below(right, 0.40, vec![Tab::Inspector, Tab::Light, Tab::RetiredTools]);
        Docked::new(Layout::single(MAIN_DOCK), space)
    }

    fn tabs(d: &Docked<Tab>) -> Vec<Tab> {
        d.space.state().iter_all_tabs().map(|(_, t)| *t).collect()
    }

    #[test]
    fn a_layout_saved_by_0_1_4_loads_without_the_tools_tab() {
        let mut d = layout_0_1_4();
        // the Tools tab was in front when it was saved
        let st = d.space.state_mut();
        let tools = st.find_tab(&Tab::RetiredTools).unwrap();
        let _ = st.set_active_tab(tools);
        // as 0.1.4 wrote it to disk (eframe saves the app state in RON), read back by this version
        let stored = ron::ser::to_string(&d).expect("layout encodes");
        assert!(stored.contains("Tools"), "0.1.4 saved the tab as `Tools`");
        let mut d: Docked<Tab> = ron::from_str(&stored).expect("a 0.1.4 layout decodes");
        assert!(complete_layout(&mut d));
        let left = tabs(&d);
        assert_eq!(left.len(), Tab::ALL_TABS.len());
        assert!(Tab::ALL_TABS.iter().all(|t| left.contains(t)), "{left:?}");
        // the Inspector's group keeps its place, and shows a tab that is there
        let light = d.space.state().find_tab(&Tab::Light).unwrap();
        let inspector = d.space.state().find_tab(&Tab::Inspector).unwrap();
        assert_eq!(light.node_path(), inspector.node_path());
        let leaf = d.space.state().leaf(light.node_path()).unwrap();
        assert_eq!(leaf.tabs[leaf.active.0], Tab::Light, "the Tools tab's neighbour comes to the front");
        // everything else is the layout as saved: here, today's default with Light in front
        let mut expected = default_layout();
        let st = expected.space.state_mut();
        let path = st.find_tab(&Tab::Light).unwrap();
        let _ = st.set_active_tab(path);
        assert_eq!(saved(&d), saved(&expected));
        // a layout without it is left as it is
        let before = saved(&d);
        assert!(complete_layout(&mut d));
        assert_eq!(saved(&d), before);
    }

    #[test]
    fn a_detached_tools_window_closes_and_the_rest_stays() {
        let mut d = layout_0_1_4();
        detach(&mut d, Tab::RetiredTools);
        detach(&mut d, Tab::Light);
        let stored = ron::ser::to_string(&d).expect("layout encodes");
        let mut d: Docked<Tab> = ron::from_str(&stored).expect("layout decodes");
        assert!(complete_layout(&mut d));
        assert!(!tabs(&d).contains(&Tab::RetiredTools));
        assert_eq!(tabs(&d).len(), Tab::ALL_TABS.len());
        // the Light window is still detached; the Tools one is gone with its dock
        assert!(!in_main_dock(&d, Tab::Light));
        let docks: Vec<&str> = d.space.dock_names().collect();
        assert_eq!(docks.len(), 2, "the main dock and the Light window: {docks:?}");
        assert!(d.repair().is_empty(), "the layout already agrees with the docks");
    }

    #[test]
    fn a_layout_with_a_tab_twice_is_not_used() {
        let mut d = default_layout();
        let path = d.space.state().find_tab(&Tab::Scene).unwrap();
        d.space.state_mut().leaf_mut(path.node_path()).unwrap().tabs.push(Tab::Library);
        assert!(!complete_layout(&mut d));
        assert!(complete_layout(&mut default_layout()));
    }

    #[test]
    fn any_toggle_while_maximized_restores() {
        let d = default_layout();
        let mut m = None;
        Maximized::toggle(&mut m, &d, Tab::Scene);
        Maximized::toggle(&mut m, &d, Tab::Library);
        assert!(m.is_none(), "Shift+Space over another place restores, it does not swap tabs");
    }

    #[test]
    fn a_tab_in_a_detached_window_is_not_maximized() {
        let mut d = default_layout();
        detach(&mut d, Tab::Light);
        assert!(!in_main_dock(&d, Tab::Light));
        assert!(in_main_dock(&d, Tab::Inspector));
        let mut m = None;
        Maximized::toggle(&mut m, &d, Tab::Light);
        assert!(m.is_none());
    }

    #[test]
    fn the_maximized_view_ends_when_its_tab_leaves_the_main_dock() {
        let mut d = default_layout();
        let mut m = None;
        Maximized::toggle(&mut m, &d, Tab::Hierarchy);
        detach(&mut d, Tab::Hierarchy);
        Maximized::check(&mut m, &d);
        assert!(m.is_none());
    }
}
