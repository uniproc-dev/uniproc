mod compact;
mod components;
mod marks;
mod page;

pub use compact::{CompactSettingsMark, CompactSettingsProps, compact_settings_view};
pub use components::shortcut::{ShortcutEditor, ShortcutEditorMsg};
pub use marks::SettingsMark;
pub use page::settings_view;
