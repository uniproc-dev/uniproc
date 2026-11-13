mod components;
mod marks;
mod page;

pub use marks::PerformanceMark;
pub use components::{ProcessChartProps, ProcessCpuChart, process_chart};
pub use page::{PerformanceProps, PerformanceMsg, PerformanceSection, performance_view};
