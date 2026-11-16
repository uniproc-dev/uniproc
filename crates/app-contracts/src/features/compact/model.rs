use crate::features::processes::{ColumnConfig, ProcessColumn};
use crate::ids::ids;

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
