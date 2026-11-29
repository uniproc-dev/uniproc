use amethystate::Store;
use app_contracts::features::compact::ProcessTableProfile;
use domain::features::compact::settings::CompactSettings;
use domain::features::processes::settings::{ProcessesGroupingSettings, ProcessesSettings};
use guinea_plugin_store::StoreAccess;
use ui::pages::processes::ProcessesSettingsMaps;

pub(crate) fn open_settings(store: &Store) -> anyhow::Result<ProcessesSettingsMaps> {
    open_profile_settings(store, ProcessTableProfile::Full)
}

pub(crate) fn open_profile_settings(
    store: &Store,
    profile: ProcessTableProfile,
) -> anyhow::Result<ProcessesSettingsMaps> {
    let maps = |columns, column_order, memory_as_percent, grouping: &ProcessesGroupingSettings| {
        ProcessesSettingsMaps {
            profile,
            columns,
            column_order,
            memory_as_percent,
            status_icons: grouping.status_icons().clone(),
            collapsed_sections: grouping.collapsed_sections().clone(),
            pins: grouping.pins().clone(),
            group_by_type: grouping.by_type().clone(),
            view_mode: grouping.view_mode().clone(),
            section_order: grouping.section_order().clone(),
        }
    };

    Ok(match profile {
        ProcessTableProfile::Full => {
            let settings = store.try_settings::<ProcessesSettings>()?;

            maps(
                settings.columns().configs().clone(),
                settings.columns().order().clone(),
                settings.columns().memory_as_percent().clone(),
                &settings.grouping(),
            )
        }
        ProcessTableProfile::Compact => {
            let settings = store.try_settings::<CompactSettings>()?;

            maps(
                settings.columns().configs().clone(),
                settings.columns().order().clone(),
                settings.columns().memory_as_percent().clone(),
                &settings.grouping(),
            )
        }
    })
}
