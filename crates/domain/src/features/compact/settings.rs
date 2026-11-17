use amethystate::{ReactiveMap, amethystate};
use app_contracts::features::compact::{
    CompactBehavior, CompactMonitor, CompactPosition, default_compact_shortcut,
};
use app_contracts::features::processes::ColumnConfig;
use guinea::hotkeys::HotKey;

use crate::features::processes::settings::ProcessesGroupingSettings;

#[amethystate(prefix = "compact")]
pub struct CompactSettings {
    #[amestate(default = CompactPosition::default().id().to_owned())]
    position: String,

    #[amestate(default = CompactMonitor::default().id().to_owned())]
    monitor: String,

    #[amestate(default = CompactBehavior::default().id().to_owned())]
    behavior: String,

    #[amestate(default = Some(default_compact_shortcut()))]
    shortcut: Option<HotKey>,

    #[amestate(nested)]
    columns: CompactColumnsSettings,

    #[amestate(nested)]
    grouping: ProcessesGroupingSettings,
}

#[amethystate]
pub struct CompactColumnsSettings {
    #[amestate(default = {
        "name": ColumnConfig { width: 280, visible: true },
        "pid": ColumnConfig { width: 80, visible: false },
        "process_name": ColumnConfig { width: 160, visible: false },
        "cpu": ColumnConfig { width: 120, visible: true },
        "memory": ColumnConfig { width: 140, visible: true },
        "net": ColumnConfig { width: 110, visible: false },
        "disk": ColumnConfig { width: 110, visible: false },
    })]
    configs: ReactiveMap<String, ColumnConfig>,

    #[amestate(default = {})]
    order: ReactiveMap<String, u32>,

    #[amestate(default = false)]
    memory_as_percent: bool,
}

impl CompactSettings {
    pub fn monitor_choice(&self) -> CompactMonitor {
        CompactMonitor::from_id(&self.monitor().get()).unwrap_or_default()
    }

    pub fn position_choice(&self) -> CompactPosition {
        CompactPosition::from_id(&self.position().get()).unwrap_or_default()
    }

    pub fn behavior_choice(&self) -> CompactBehavior {
        CompactBehavior::from_id(&self.behavior().get()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::processes::settings::ProcessesSettings;

    #[test]
    fn compact_table_settings_and_pins_do_not_touch_the_full_profile() {
        use amethystate::store::builder::StoreBuilder;
        use app_contracts::features::processes::{PinnedProcess, ProcessView};

        let store = StoreBuilder::in_memory().build().unwrap();
        let full = ProcessesSettings::try_new_with(&store).unwrap();
        let compact = CompactSettings::try_new_with(&store).unwrap();
        let pin = PinnedProcess {
            ..Default::default()
        };

        compact
            .grouping()
            .pins()
            .insert("compact.exe".to_string(), &pin)
            .unwrap();
        compact.grouping().view_mode().set(ProcessView::Tree);
        compact.grouping().by_type().set(false);
        compact
            .columns()
            .configs()
            .insert(
                "cpu".to_string(),
                &ColumnConfig {
                    width: 88,
                    visible: false,
                },
            )
            .unwrap();
        compact
            .columns()
            .order()
            .insert("memory".to_string(), &1)
            .unwrap();
        compact.columns().memory_as_percent().set(true);

        assert!(full.grouping().pins().entries().next().is_none());
        assert_eq!(full.grouping().view_mode().get(), ProcessView::Apps);
        assert!(full.grouping().by_type().get());
        assert_eq!(
            full.columns().configs().get("cpu").unwrap(),
            ColumnConfig {
                width: 120,
                visible: true
            }
        );
        assert!(full.columns().order().entries().next().is_none());
        assert!(!full.columns().memory_as_percent().get());

        full.grouping()
            .pins()
            .insert("full.exe".to_string(), &pin)
            .unwrap();
        full.columns()
            .configs()
            .insert(
                "name".to_string(),
                &ColumnConfig {
                    width: 480,
                    visible: true,
                },
            )
            .unwrap();

        assert!(compact.grouping().pins().get("full.exe").is_none());
        assert!(compact.grouping().pins().get("compact.exe").is_some());
        assert_eq!(compact.columns().configs().get("name").unwrap().width, 280);
    }
}
