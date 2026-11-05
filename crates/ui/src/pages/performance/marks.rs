#[derive(Clone, Copy, Debug, PartialEq, Eq, guinea::Mark)]
pub enum PerformanceMark {
    CpuResource,
    MemoryResource,
    Details,
    CoreTemperatures,
}
