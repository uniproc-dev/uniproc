mod feedback;
mod page;
mod settings;

pub use page::Processes;
pub(in crate::pages) use page::open_settings;
pub use settings::ProcessesSettings;
