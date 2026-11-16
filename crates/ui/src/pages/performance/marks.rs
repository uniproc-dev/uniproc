#[derive(Clone, Copy, Debug, PartialEq, Eq, guinea::Mark)]
pub enum PerformanceMark {
    CpuResource,
    MemoryResource,
    Details,
    CoreTemperatures,
    Selector,
    OverviewTab,
    DetailsTab,
    OverviewBody,
    DetailBody,
    TemperatureChart,
    PowerChart,
    ProcessInspection,
    ProcessHistory,
    ChartMenu,
    ChartMenuBackdrop,
    PersistentComposition,
}
