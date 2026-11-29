mod details;
mod hardware;
pub(super) mod memory_processes;
mod participant_plot;
mod participant_table;
pub use participant_table::ParticipantInteraction;
mod processes;
mod statistics;
mod temperatures;

pub(super) use details::details;
pub use processes::{ProcessChartProps, ProcessCpuChart, process_chart};

pub(super) use statistics::statistics;
