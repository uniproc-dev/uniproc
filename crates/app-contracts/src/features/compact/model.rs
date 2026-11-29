use crate::features::processes::{ColumnConfig, ProcessColumn};
use crate::ids::ids;
use guinea::hotkeys::{Code, HotKey, Modifiers};

pub fn default_compact_shortcut() -> HotKey {
    let mut modifiers = Modifiers::CONTROL | Modifiers::ALT;

    if cfg!(debug_assertions) {
        modifiers |= Modifiers::SHIFT;
    }

    HotKey::new(Some(modifiers), Code::KeyP)
}

ids! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
    pub enum CompactPosition {
        Top => "top",
        Right => "right",
        #[default]
        Bottom => "bottom",
        Left => "left",
    }
}

ids! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
    pub enum CompactMonitor {
        #[default]
        Current => "current",
        ActiveWindow => "active_window",
    }
}

ids! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
    pub enum CompactBehavior {
        #[default]
        Transient => "transient",
        ToggleOnly => "toggle_only",
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProcessTableProfile {
    #[default]
    Full,
    Compact,
}

impl ProcessTableProfile {
    pub fn column_default(self, column: ProcessColumn) -> ColumnConfig {
        let mut config = column.default_config();

        if self == Self::Compact {
            config.visible = matches!(
                column,
                ProcessColumn::Name | ProcessColumn::Cpu | ProcessColumn::Memory
            );
        }

        config
    }
}
