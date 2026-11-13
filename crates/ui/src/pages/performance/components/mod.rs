mod statistics;
mod temperatures;
mod hardware;
mod details;
mod processes;

pub(super) use details::details;
pub use processes::{ProcessChartProps, ProcessChartView, ProcessCpuChart, process_chart};

pub(super) use statistics::statistics;
pub(super) use temperatures::current_temperature;
pub(super) use temperatures::temperatures;
