mod feedback;
mod page;
mod settings;

pub use page::Processes;
pub(crate) use page::open_profile_settings;
pub(in crate::pages) use page::open_settings;
pub use settings::ProcessesSettings;
