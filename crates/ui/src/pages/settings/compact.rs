use app_contracts::features::compact::{
    CompactBehavior, CompactMonitor, CompactPosition, CompactState, SetCompactBehavior,
    SetCompactMonitor, SetCompactPosition,
};
use guinea::prelude::Dispatch;
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, CornerRadius, Grid, GridLength, HorizontalAlignment,
    ResourceOverrides, ThemeBrush, Thickness, TooltipExt, VerticalAlignment, View,
};

use super::components::shortcut::{ShortcutEditor, ShortcutEditorMsg, shortcut_label};
use crate::l10n::L10n;
use crate::theme::{Palette, radius, space};
use crate::widgets::breadcrumb::{Breadcrumb, breadcrumb};
use crate::widgets::setting_card::{SettingCard, choice, setting_card};
use crate::widgets::settings_column::{settings_column, settings_section};
use crate::widgets::text::{caption, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq, guinea::Mark)]
pub enum CompactSettingsMark {
    Back,
    Show,
    Position,
    Monitor,
    Top,
    Right,
    Bottom,
    Left,
    Behavior,
    ShortcutEdit,
    ShortcutCapture,
    ShortcutReset,
    ShortcutClear,
    ShortcutError,
}

impl CompactSettingsMark {
    pub fn position(position: CompactPosition) -> Self {
        match position {
            CompactPosition::Top => Self::Top,
            CompactPosition::Right => Self::Right,
            CompactPosition::Bottom => Self::Bottom,
            CompactPosition::Left => Self::Left,
        }
    }
}

pub struct CompactSettingsProps<'a> {
    pub state: &'a CompactState,
    pub dispatch: &'a Dispatch,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub back_hovered: bool,
    pub on_back_hover: Callback<bool>,
    pub back: Callback<()>,
    pub table_controls: View,
    pub show: Option<Callback<()>>,
    pub shortcut: &'a ShortcutEditor,
    pub on_shortcut: Callback<ShortcutEditorMsg>,
}

fn position_label(l10n: &L10n, position: CompactPosition) -> String {
    match position {
        CompactPosition::Top => l10n.settings_compact_position_top(),
        CompactPosition::Right => l10n.settings_compact_position_right(),
        CompactPosition::Bottom => l10n.settings_compact_position_bottom(),
        CompactPosition::Left => l10n.settings_compact_position_left(),
    }
}

fn placement(props: &CompactSettingsProps<'_>) -> View {
    let mut choices: Vec<View> = Vec::new();

    for position in CompactPosition::ALL {
        let selected = props.state.position == position;
        let label = position_label(props.l10n, position);
        let accessible = if selected {
            props.l10n.settings_compact_position_selected(label.clone())
        } else {
            label.clone()
        };
        let (row, column) = match position {
            CompactPosition::Top => (0, 1),
            CompactPosition::Right => (1, 2),
            CompactPosition::Bottom => (2, 1),
            CompactPosition::Left => (1, 0),
        };
        let tile = Border::new()
            .width(42.0)
            .height(24.0)
            .corner_radius(CornerRadius::uniform(3.0))
            .border_thickness(Thickness::uniform(space::Hairline))
            .border_brush(props.palette.secondary_text);
        let tile = if selected {
            tile.background(ThemeBrush::Accent)
        } else {
            tile.background(props.palette.layer_fill)
        };
        let dispatch = props.dispatch.clone();

        choices.push(
            Button::new()
                .mark(CompactSettingsMark::position(position))
                .automation_name(accessible)
                .style(ButtonStyle::Subtle)
                .resource_overrides(
                    ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(5.0)),
                )
                .grid_row(row)
                .grid_column(column)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .on_click(move || dispatch.emit(SetCompactPosition(position)))
                .content(tile)
                .tooltip(label),
        );
    }

    choices.push(
        caption(props.l10n.settings_compact_screen())
            .foreground(props.palette.tertiary_text)
            .grid_row(1)
            .grid_column(1)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
    );

    Border::new()
        .mark(CompactSettingsMark::Position)
        .width(250.0)
        .height(160.0)
        .margin(Thickness::xy(0.0, space::Control))
        .padding(Thickness::uniform(space::Control))
        .corner_radius(CornerRadius::uniform(radius::Card))
        .border_thickness(Thickness::uniform(space::Hairline))
        .border_brush(props.palette.divider_stroke)
        .background(props.palette.card_fill)
        .content(
            Grid::new()
                .rows([GridLength::Star(1.0); 3])
                .columns([GridLength::Star(1.0); 3])
                .children(choices),
        )
        .into()
}

pub fn compact_settings_view(props: CompactSettingsProps<'_>) -> View {
    let l10n = props.l10n;
    let palette = props.palette;
    let crumbs = breadcrumb(
        CompactSettingsMark::Back,
        Breadcrumb {
            parent: l10n.settings_title(),
            current: l10n.settings_compact_title(),
            hovered: props.back_hovered,
        },
        palette,
        props.on_back_hover.clone(),
        props.back.clone(),
    );
    let position = setting_card(
        SettingCard {
            icon: None,
            title: l10n.settings_compact_position(),
            description: l10n.settings_compact_position_description(),
            control: placement(&props),
        },
        palette,
    );
    let dispatch = props.dispatch.clone();
    let monitor = setting_card(
        SettingCard {
            icon: None,
            title: l10n.settings_compact_monitor(),
            description: l10n.settings_compact_monitor_description(),
            control: choice(
                CompactSettingsMark::Monitor,
                &CompactMonitor::ALL,
                props.state.monitor,
                |monitor| match monitor {
                    CompactMonitor::Current => l10n.settings_compact_monitor_current(),
                    CompactMonitor::ActiveWindow => l10n.settings_compact_monitor_active_window(),
                },
                move |monitor| dispatch.emit(SetCompactMonitor(monitor)),
            ),
        },
        palette,
    );
    let dispatch = props.dispatch.clone();
    let behavior = setting_card(
        SettingCard {
            icon: None,
            title: l10n.settings_compact_behavior(),
            description: l10n.settings_compact_behavior_description(),
            control: choice(
                CompactSettingsMark::Behavior,
                &CompactBehavior::ALL,
                props.state.behavior,
                |behavior| match behavior {
                    CompactBehavior::Transient => l10n.settings_compact_behavior_transient(),
                    CompactBehavior::ToggleOnly => l10n.settings_compact_behavior_toggle(),
                },
                move |behavior| dispatch.emit(SetCompactBehavior(behavior)),
            ),
        },
        palette,
    );
    let show = props.show;
    let header = Grid::new()
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .children((
            crumbs,
            Button::new()
                .mark(CompactSettingsMark::Show)
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center)
                .is_enabled(show.is_some())
                .on_click(move || {
                    if let Some(show) = &show {
                        show.call(());
                    }
                })
                .content(text(l10n.settings_compact_show()))
                .tooltip(shortcut_label(
                    l10n,
                    props
                        .state
                        .effective_shortcut
                        .unwrap_or(props.state.shortcut),
                )),
        ));

    settings_column((
        header,
        settings_section(
            l10n.settings_compact_window(),
            (
                position,
                monitor,
                behavior,
                props
                    .shortcut
                    .view(props.state, l10n, palette, props.on_shortcut),
            ),
        ),
        settings_section(
            l10n.settings_compact_table(),
            (
                caption(l10n.settings_compact_table_description())
                    .foreground(palette.secondary_text),
                props.table_controls,
            ),
        ),
    ))
}
