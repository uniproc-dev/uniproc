use crate::widgets::selection::SelectionMark;
use guinea::Mark;
use guinea::winui::MarkExt;
use std::{cell::Cell, rc::Rc, time::Duration};
use windows_reactor::ColorScheme;
use windows_reactor::Context;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Color, Component, ComponentContext, ComponentTimer,
    Grid, GridLength, HorizontalAlignment, Orientation, PointerEventInfo, StackPanel, Thickness,
    VerticalAlignment, View, ViewContext, component,
};

use crate::theme::{Palette, radius, space};
use crate::widgets::separator;
use crate::widgets::text::{caption, text};

struct Menu;

#[expect(non_upper_case_globals)]
impl Menu {
    const Width: f64 = 248.0;
}

pub struct MenuEntry<M, C> {
    pub mark: M,
    pub icon: View,
    pub label: String,
    pub enabled: bool,
    pub command: C,
}

pub enum MenuLine<M, C> {
    Entry(MenuEntry<M, C>),
    Caption(String),
    Separator,
}

impl<M, C> MenuLine<M, C> {
    pub fn entry(mark: M, icon: View, label: String, command: C) -> Self {
        Self::Entry(MenuEntry {
            mark,
            icon,
            label,
            enabled: true,
            command,
        })
    }

    pub fn enabled_if(self, enabled: bool) -> Self {
        match self {
            Self::Entry(entry) => Self::Entry(MenuEntry { enabled, ..entry }),
            line => line,
        }
    }
}

pub struct PopupMenu<M, C> {
    pub x: f64,
    pub y: f64,
    pub lines: Vec<MenuLine<M, C>>,
    pub card: M,
    pub backdrop: M,
    pub palette: Palette,
    pub on_command: Callback<C>,
    pub on_dismiss: Callback<()>,
}

fn line_view<M: Mark, C: Clone + 'static>(
    line: MenuLine<M, C>,
    on_command: &Callback<C>,
    palette: Palette,
) -> View {
    match line {
        MenuLine::Separator => separator(palette)
            .margin(Thickness::xy(0.0, space::Compact))
            .into(),
        MenuLine::Caption(words) => caption(words)
            .foreground(palette.secondary_text)
            .margin(Thickness::new(
                space::Cell,
                space::Compact,
                space::Cell,
                space::Hairline,
            ))
            .into(),
        MenuLine::Entry(entry) => {
            let on_command = on_command.clone();
            let command = entry.command;

            Button::new()
                .mark(entry.mark)
                .style(ButtonStyle::Subtle)
                .is_enabled(entry.enabled)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Left)
                .on_click(move || on_command.call(command.clone()))
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(space::Header)
                        .children((entry.icon, text(entry.label))),
                )
                .into()
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct PopupContent {
    backdrop: View,
    placed: View,
    active: Rc<Cell<bool>>,
    material_id: &'static str,
    receiver_id: &'static str,
}

pub type MenuMaterialBridge =
    fn((&'static str, &'static str, ColorScheme, bool, bool)) -> Option<Box<dyn FnOnce()>>;

pub fn menu_material_context() -> &'static Context<Option<MenuMaterialBridge>> {
    thread_local! {
        static MATERIAL: &'static Context<Option<MenuMaterialBridge>> =
            Box::leak(Box::new(Context::new(None)));
    }

    MATERIAL.with(|context| *context)
}

#[derive(guinea::Mark, Clone, Copy)]
pub enum PopupMark {
    Closing,
    Surface,
}

pub fn popup_menu<M: Mark, C: Clone + 'static>(menu: PopupMenu<M, C>) -> PopupContent {
    let PopupMenu {
        x,
        y,
        lines,
        card,
        backdrop,
        palette,
        on_command,
        on_dismiss,
    } = menu;
    let active = Rc::new(Cell::new(true));
    let accepting = active.clone();
    let on_command = Callback::new(move |command| {
        if accepting.get() {
            on_command.call(command);
        }
    });

    let items: Vec<View> = lines
        .into_iter()
        .map(|line| line_view(line, &on_command, palette))
        .collect();

    let material_id = card.name();

    let card = Border::new()
        .mark(card)
        .grid_row(1)
        .grid_column(1)
        .width(Menu::Width)
        .background(palette.menu_fill)
        .border_brush(palette.card_stroke)
        .border_thickness(Thickness::uniform(space::Hairline))
        .corner_radius(radius::Overlay)
        .padding(Thickness::uniform(space::Compact))
        .content(StackPanel::new().children(items));

    let placed = Grid::new()
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Top)
        .rows([GridLength::Star(1.0), GridLength::Auto])
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .children((
            Border::new().grid_row(0).grid_column(0).width(x).height(y),
            Border::new()
                .mark(SelectionMark::Keeper)
                .grid_row(1)
                .grid_column(1)
                .content(card),
        ));

    let receiver_id = backdrop.name();

    let backdrop = Border::new()
        .mark(backdrop)
        .background(Color::transparent())
        .on_pointer_released(Callback::new(move |_: PointerEventInfo| {
            on_dismiss.call(());
        }));

    PopupContent {
        backdrop: backdrop.into(),
        placed: placed.into(),
        active,
        material_id,
        receiver_id,
    }
}

pub fn popup_layer(menu: Option<PopupContent>) -> View {
    component::<AnimatedPopup>("popup-menu-animation", menu).into()
}

struct AnimatedPopup {
    held: Option<PopupContent>,
    visible: bool,
    timer: Option<ComponentTimer>,
    epoch: u64,
}

enum PopupMessage {
    Reveal(u64),
    Remove(u64),
}

impl Component for AnimatedPopup {
    type Input = Option<PopupContent>;
    type Message = PopupMessage;

    fn create(input: &Self::Input, cx: &ComponentContext<Self>) -> Self {
        Self {
            held: input.clone(),
            visible: false,
            timer: input
                .is_some()
                .then(|| cx.set_timeout(Duration::from_millis(16), PopupMessage::Reveal(0))),
            epoch: 0,
        }
    }

    fn input_changed(&mut self, input: &Self::Input, cx: &ComponentContext<Self>) {
        if let Some(menu) = input {
            self.held = Some(menu.clone());

            if !self.visible {
                self.epoch += 1;
                self.timer = Some(
                    cx.set_timeout(Duration::from_millis(16), PopupMessage::Reveal(self.epoch)),
                );
            }
        } else if let Some(menu) = &self.held {
            menu.active.set(false);
            self.visible = false;
            self.epoch += 1;
            self.timer =
                Some(cx.set_timeout(Duration::from_millis(100), PopupMessage::Remove(self.epoch)));
        }
    }

    fn update(&mut self, message: PopupMessage, _: &ComponentContext<Self>) {
        match message {
            PopupMessage::Reveal(epoch) if epoch == self.epoch => {
                self.visible = true;
                self.timer = None;
            }
            PopupMessage::Remove(epoch) if epoch == self.epoch => {
                self.held = None;
                self.timer = None;
            }
            _ => {}
        }
    }

    fn view(&self, input: &Self::Input, cx: &mut ViewContext<Self>) -> View {
        let Some(menu) = &self.held else {
            return Grid::new().into();
        };

        let material = cx.use_context(menu_material_context());
        let scheme = cx.use_context(crate::theme::scheme_context());
        let id = menu.material_id;
        let receiver = menu.receiver_id;
        let visible = self.visible;
        let closing = input.is_none();
        cx.use_effect("menu-material", (id, visible, closing, scheme), move || {
            material.and_then(|material| material((id, receiver, scheme, visible, closing)))
        });

        let mut layers = Vec::new();

        if let Some(menu) = input {
            layers.push(menu.backdrop.clone());
        }

        let surface = Border::new()
            .mark(PopupMark::Surface)
            .opacity(if self.visible {
                1.0
            } else {
                0.0
            })
            .content(menu.placed.clone());
        let surface = if material.is_none() {
            surface.opacity_transition(Duration::from_millis(83))
        } else {
            surface
        };

        let surface = Border::new().content(surface);
        let surface = if closing {
            surface.mark(PopupMark::Closing)
        } else {
            surface
        };

        layers.push(surface.into());

        Grid::new().children(layers).into()
    }
}
