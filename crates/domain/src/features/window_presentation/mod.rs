mod actor;
mod application;
mod install;

pub use application::{ApplicationPresentation, ApplicationPresentationPlugin};
pub use install::{WindowPresentationFeature, WindowPresentationSource};

#[cfg(test)]
mod tests;
