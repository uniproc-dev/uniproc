mod components;
mod marks;
mod page;

pub use marks::PerformanceMark;
pub use components::{ProcessChartProps, ProcessChartView, ProcessCpuChart, process_chart};
pub use page::{PerformanceProps, PerformanceMsg, PerformanceSection, performance_view, cpu_chart_menu, compact_context};
