use std::rc::Rc;

use guicons::icon;
use guinea::winui::MarkExt;
use windows_reactor::{
    AutoSuggestBox, Border, Callback, Context, ElementRef, HorizontalAlignment, InputModifiers,
    KeyEventInfo, PointerEventInfo, RoutedCallback, VerticalAlignment, View, VirtualKey,
};

use crate::theme::Palette;
use crate::widgets::text::text;

#[derive(Clone, Copy, PartialEq, Eq, Debug, guinea::Mark)]
pub enum ListSearchMark {
    SearchField,
    NoMatches,
}

pub type SearchField = ElementRef<AutoSuggestBox>;

#[derive(Clone, Default, PartialEq)]
pub struct ListSearch {
    pub query: Rc<str>,
    pub field: Option<SearchField>,
}

pub fn search_context() -> &'static Context<ListSearch> {
    thread_local! {
        static SEARCH: &'static Context<ListSearch> =
            Box::leak(Box::new(Context::new(ListSearch::default())));
    }

    SEARCH.with(|context| *context)
}

pub fn search_shortcut(field: SearchField) -> RoutedCallback<KeyEventInfo> {
    RoutedCallback::new(move |event: KeyEventInfo| {
        event.key == VirtualKey::F
            && event.modifiers == InputModifiers::CONTROL
            && field.request_focus()
    })
}

pub fn search_box(
    query: Rc<str>,
    placeholder: &str,
    changed: Callback<Rc<str>>,
    field: &SearchField,
    return_focus: ElementRef<Border>,
) -> Border {
    let search = AutoSuggestBox::new()
        .mark(ListSearchMark::SearchField)
        .element_ref(field)
        .automation_name(placeholder)
        .placeholder_text(placeholder)
        .query_icon(icon!(search).build())
        .text(&query)
        .on_text_changed(move |value: Rc<str>| {
            if value != query {
                changed.call(value);
            }
        })
        .vertical_alignment(VerticalAlignment::Center);

    Border::new()
        .on_preview_key_down(RoutedCallback::new(move |event: KeyEventInfo| {
            event.key == VirtualKey::ESCAPE
                && event.modifiers == InputModifiers::NONE
                && return_focus.request_focus()
        }))
        .content(search)
}

pub fn no_matches(label: String, palette: Palette, field: Option<SearchField>) -> View {
    let label = text(label)
        .mark(ListSearchMark::NoMatches)
        .foreground(palette.secondary_text)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center);

    match field {
        Some(field) => Border::new()
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .on_pointer_released(Callback::new(move |_: PointerEventInfo| {
                let _ = field.request_focus();
            }))
            .content(label)
            .into(),
        None => label.into(),
    }
}

pub(crate) struct Search {
    folded: String,
    pid: Option<u32>,
}

impl Search {
    pub(crate) fn new(query: &str) -> Option<Self> {
        let query = query.trim();

        (!query.is_empty()).then(|| Self {
            folded: query.to_lowercase(),
            pid: query.parse().ok(),
        })
    }

    pub(crate) fn matches_pid(&self, pid: u32) -> bool {
        self.pid == Some(pid)
    }

    pub(crate) fn matches(&self, text: &str) -> bool {
        text.contains(&self.folded) || text.to_lowercase().contains(&self.folded)
    }
}
