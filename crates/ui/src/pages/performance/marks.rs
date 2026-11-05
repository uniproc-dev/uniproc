#[derive(Clone, Copy, Debug, PartialEq, Eq, guinea::Mark)]
pub enum PerformanceMark {
    Cpu,
    Memory,
    Details,
    CoreTemperatures,
}
