mod feedback;
mod page;
mod settings;
mod table_settings;

pub use page::Processes;
pub use settings::ProcessesSettings;
pub(crate) use table_settings::open_profile_settings;
pub(in crate::pages) use table_settings::open_settings;
