mod details;
mod hardware;
mod processes;
mod statistics;
mod temperatures;

pub(super) use details::details;
pub use processes::{ProcessChartProps, ProcessCpuChart, process_chart};

pub(super) use statistics::statistics;
pub(super) use temperatures::temperatures;
