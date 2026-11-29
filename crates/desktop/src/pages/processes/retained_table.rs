use app_contracts::features::compact::ProcessTableProfile;
use windows_reactor::{Grid, View};

pub(super) fn while_hidden(profile: ProcessTableProfile, retained: Option<&View>) -> Option<View> {
    retained
        .cloned()
        .or_else(|| (profile == ProcessTableProfile::Full).then(|| Grid::new().into()))
}
