use amethystate::amethystate;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedSlot {
    pub key: String,
    pub name: String,
    pub image: String,
    pub seen: u64,
}

#[amethystate(prefix = "process-chart")]
pub struct ProcessChartSettings {
    #[amestate(default = false)]
    pub persistent: bool,
    #[amestate(default = 100u64)]
    pub interval_ms: u64,
    #[amestate(default = Vec::new())]
    pub slots: Vec<Option<SavedSlot>>,
}
