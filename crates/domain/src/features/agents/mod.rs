pub mod actions;
pub mod actor;
pub mod backend;
pub mod connection;
pub mod cpu;
pub mod decode;
pub mod linux_report;
pub mod process_events;
pub mod providers;
pub mod rpc;
pub mod settings;
mod temperatures;
pub mod windows_feed;
pub mod windows_report;

mod install;
pub use install::AgentsFeature;
