//! Dockable tabs of Cena: Scene, Library, Hierarchy, Inspector and Light. Each tab can be dragged elsewhere,
//! resized by the dividers (as in Blender) and detached: dropped inside the window it becomes a floating
//! window; dropped outside the main window it becomes its own OS window (as in Unity). Closing the detached
//! window puts the tabs back where they were. The layout is saved with the app.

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
        }
    }
}

/// Library on the left, the scene view in the middle, Hierarchy at the top right and Inspector + Light below it.
pub fn default_layout() -> Docked<Tab> {
    let mut space = DockSpace::new();
    space.add_dock("main", DockRules::default(), vec![Tab::Scene]);
    let tree = space.dock_mut("main").expect("dock main");
    let [center, _] = tree.split_left(NodeIndex::root(), 0.20, vec![Tab::Library]);
    let [_, right] = tree.split_right(center, 0.74, vec![Tab::Hierarchy]);
    tree.split_below(right, 0.40, vec![Tab::Inspector, Tab::Light]);
    Docked::new(Layout::single("main"), space)
}

/// The saved layout has the 5 tabs, each exactly once (a layout from an old version, or a broken one, falls back to the default).
pub fn valid_layout(d: &Docked<Tab>) -> bool {
    let tabs: Vec<Tab> = d.space.state().iter_all_tabs().map(|(_, t)| *t).collect();
    tabs.len() == Tab::ALL_TABS.len() && Tab::ALL_TABS.iter().all(|a| tabs.contains(a))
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
