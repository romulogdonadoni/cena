//! # kit — shadcn/ui-style design system for egui
//!
//! - **Tokens** with the same names as shadcn's CSS variables (`background`,
//!   `primary`, `muted-foreground`…), Zinc/Slate/Stone/Gray/Neutral base colors
//!   and theme colors; light and dark.
//! - **Typography** with the Geist font (variable: weights 400–800) and Geist Mono.
//! - **Icons**: Lucide (~1,600, shadcn's default set).
//! - **Components**: Button, Badge, Card, Input, Textarea, Field, Checkbox,
//!   Switch, Radio, Select, DropdownMenu, Tabs, Slider, Table, Avatar, Alert,
//!   Progress, Skeleton, Separator, Kbd, Tooltip, Dialog, AlertDialog, Sheet,
//!   Toast, Sidebar, IconTile, Popover, Toolbar (ToolButton), TreeRow.
//! - **Window**: custom title bar (dragging, maximize, window buttons and resize
//!   edges) for windows without the system frame.
//!
//! ```ignore
//! // when creating the app
//! kit::install(&cc.egui_ctx, kit::ThemeConfig::default());
//!
//! // on any screen
//! use kit::prelude::*;
//! if ui.add(Button::new("Save").icon(Icon::Save)).clicked() {
//!     kit::toast(ui.ctx(), Toast::success("Saved"));
//! }
//! ```

pub mod capture;
pub mod components;
pub mod icons;
pub mod style;
pub mod text;
pub mod tokens;

pub use components::badge::{Badge, BadgeVariant};
pub use components::button::{Button, ButtonSize, ButtonVariant};
pub use components::card::{
    Card, card_description, card_footer, card_header, card_header_action, card_title,
};
pub use components::data::{Avatar, IconTile, Table, TableRow};
pub use components::dialog::{
    AlertResult, Dialog, NavEntry, Sheet, SheetUi, SidebarDialog, SidebarDialogUi, alert_dialog,
    dialog_footer,
};
pub use components::feedback::{
    Alert, AlertVariant, Progress, TooltipExt, kbd, separator, separator_vertical, skeleton,
    spinner,
};
pub use components::input::{Input, Textarea, field, label};
pub use components::lottie::{Lottie, LottieAsset, animations, token_for_slot};
pub use components::menu::{
    ContextMenu, DropdownMenu, MenuItem, menu_description, menu_item, menu_label, menu_separator,
    menu_sub,
};
pub use components::popover::Popover;
pub use components::select::Select;
pub use components::sidebar::{
    SidebarBlock, SidebarItem, sidebar_block, sidebar_frame, sidebar_group_action,
    sidebar_group_label, sidebar_menu_button, sidebar_separator,
};
pub use components::slider::Slider;
pub use components::tabs::Tabs;
pub use components::toast::{
    Toast, ToastKind, set_toasts_enabled, show_toasts, take_toast_actions, toast, toast_action,
};
pub use components::toggle::{Checkbox, Switch, radio, radio_group};
pub use components::toolbar::{
    TOOLBAR_HEIGHT, ToolButton, ToolButtonResponse, toolbar, toolbar_separator,
};
pub use components::tree::{TREE_INDENT, TREE_ROW_HEIGHT, TreeRow, TreeRowResponse};
pub use components::window::{
    WINDOW_CONTROLS_WIDTH, is_maximized, window_controls, window_drag_area,
    window_fix_restored_size, window_resize_handles,
};
pub use icons::{Icon, IconWidget, all_icons, icon, icon_text, paint_icon};
pub use style::{ThemeMode, install, media_tokens, set_theme, t, theme_config, tokens};
pub use text::{
    RichTextExt, Weight, append_inline, code, galley, galley_truncated, galley_wrapped, h1, h2, h3,
    h4, inline, inline_job, large, lead, muted, p, small, text,
};
pub use tokens::{BaseColor, Hue, RADIUS_OPTIONS, ThemeColor, ThemeConfig, Tokens, hex, mix, over};

/// Everything a screen typically uses: `use kit::prelude::*;`
pub mod prelude {
    pub use crate::{
        Alert, Avatar, Badge, Button, ButtonSize, Card, Checkbox, Dialog, DropdownMenu, Icon,
        IconTile, Input, MenuItem, Progress, Select, Sheet, Slider, Switch, Table, Tabs, Textarea,
        Toast, TooltipExt, Weight, t,
    };
}
