mod statistics;
mod temperatures;
mod hardware;
mod details;

pub(super) use details::details;

pub(super) use statistics::statistics;
pub(super) use temperatures::current_temperature;
pub(super) use temperatures::temperatures;
