use windows_reactor::{FontWeight, TextBlock};

struct FontSize;

#[expect(non_upper_case_globals)]
impl FontSize {
    const Caption: f64 = 12.0;
    const Body: f64 = 14.0;
    const BodyLarge: f64 = 18.0;
    const BodyMedium: f64 = 16.0;
    const Subtitle: f64 = 20.0;
    const PageHeading: f64 = 22.0;
    const Title: f64 = 28.0;
    const Display: f64 = 36.0;
}

pub fn text(content: impl Into<String>) -> TextBlock {
    TextBlock::new().text(content.into())
}

pub fn caption(content: impl Into<String>) -> TextBlock {
    text(content).font_size(FontSize::Caption)
}

pub fn body_strong(content: impl Into<String>) -> TextBlock {
    body(content).font_weight(FontWeight::SEMI_BOLD)
}

pub fn body(content: impl Into<String>) -> TextBlock {
    text(content).font_size(FontSize::Body)
}

pub fn body_large(content: impl Into<String>) -> TextBlock {
    text(content).font_size(FontSize::BodyLarge)
}

pub fn body_medium(content: impl Into<String>) -> TextBlock {
    text(content).font_size(FontSize::BodyMedium)
}

pub fn display(content: impl Into<String>) -> TextBlock {
    text(content).font_size(FontSize::Display)
}

pub fn subtitle(content: impl Into<String>) -> TextBlock {
    text(content)
        .font_size(FontSize::Subtitle)
        .font_weight(FontWeight::SEMI_BOLD)
}

pub fn title(content: impl Into<String>) -> TextBlock {
    text(content).font_size(FontSize::Title)
}

pub fn page_heading(content: impl Into<String>) -> TextBlock {
    text(content).font_size(FontSize::PageHeading)
}
