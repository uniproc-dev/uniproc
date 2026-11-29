use super::super::page::ProcessesMsg;
pub(crate) use crate::widgets::process_menu::column_label;
use crate::widgets::selection::selection_indicator_for as selection_bar_for;
use crate::widgets::table::CellFn;
use app_contracts::machine::MachineSummary;
use context::IconCache;
use context::IconRequest;
use std::rc::Rc;
use std::sync::Arc;

use crate::widgets::table::{
    ColumnSpec, heading_frame as header_frame, heading_label, heading_menu as with_column_menu,
    heading_sort,
};
use app_contracts::features::agents::{Architecture, EnvironmentKind, Isolation};
use app_contracts::features::processes::{
    HostedService, ProcessCategory, ProcessColumn, ProcessRow, ProcessStatus,
    ProcessWindow, StatusIcon, StatusIcons,
};
use app_contracts::features::settings::Units;
use guicons::icon;
use windows_reactor::{
    Border, Callback, Color, EncodedImage, Grid, GridLength, HorizontalAlignment, Image,
    PointerEventInfo, StackPanel, TextTrimming, TextWrapping, ThemeBrush, Thickness, Tooltip,
    TooltipExt, VerticalAlignment, View,
};

use crate::format::{self, Rate, percent};
use crate::l10n::L10n;
use crate::theme::{Palette, accent_color, size, space};
use crate::widgets::distro_icon::distro_icon;
use crate::widgets::separator;
use crate::widgets::table_cell::{self, Heat, Metric, metric_cell};
use crate::widgets::text::{body_medium, body_strong, caption, text};

use guinea::winui::MarkExt;

use super::super::marks::ProcessesMark;
use super::column_layout::ColumnLayout;
use super::grouping::{
    Child, DisplayRow, DropEdge, ProcessName, SectionId, SectionRow, WslRow, is_idle,
    is_service_host,
};
use super::section_drag::SectionGesture;
use super::status_badges::StatusBadges;

struct Chevron;

#[expect(non_upper_case_globals)]
impl Chevron {
    const Size: f64 = 10.0;
    const Slot: f64 = 14.0;
}

struct DropLine;

#[expect(non_upper_case_globals)]
impl DropLine {
    const Thickness: f64 = 2.0;
}

struct Cpu;

#[expect(non_upper_case_globals)]
impl Cpu {
    const Zero: f32 = 0.05;
    const HeatThreshold: f32 = 0.01;
}

fn memory_heat_color(row: &ProcessRow, accent: Color, palette: Palette) -> Color {
    if &*row.name == ProcessName::MemoryCompression {
        palette.heat_muted
    } else {
        accent
    }
}

fn expand_chevron(expanded: bool) -> View {
    if expanded {
        icon!(chevron_down_regular)
            .size(Chevron::Size)
            .build_element()
    } else {
        icon!(chevron_right_regular)
            .size(Chevron::Size)
            .build_element()
    }
}

fn fallback_process_icon() -> View {
    icon!(app).size(size::Icon).build_element()
}

fn window_kind() -> View {
    Border::new()
        .mark(ProcessesMark::WindowKind)
        .width(Chevron::Size + 2.0)
        .height(Chevron::Size + 2.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .content(icon!(window_kind).size(Chevron::Size + 2.0).build_element())
        .into()
}

fn chevron_slot(content: Option<View>, on_press: Option<Callback<()>>, height: f64) -> View {
    let reach = NameLine::Spacing / 2.0;

    let slot = Border::new()
        .width(space::Cell + Chevron::Slot + reach)
        .height(height)
        .padding(Thickness::new(space::Cell, 0.0, reach, 0.0))
        .margin(Thickness::new(-space::Cell, 0.0, -reach, 0.0))
        .vertical_alignment(VerticalAlignment::Center);
    let slot = match content {
        Some(content) => slot.content(content),
        None => slot,
    };

    match on_press {
        Some(on_press) => slot
            .mark(ProcessesMark::Chevron)
            .background(Color::transparent())
            .on_pointer_released(move |_: PointerEventInfo| on_press.call(()))
            .into(),
        None => slot.into(),
    }
}

fn group_count(count: usize, l10n: &L10n, palette: Palette) -> View {
    text(l10n.processes_group_count(count as i64))
        .foreground(palette.tertiary_text)
        .vertical_alignment(VerticalAlignment::Center)
        .margin(Thickness::new(space::Compact, 0.0, 0.0, 0.0))
        .into()
}

struct NameLine {
    indent: f64,
    chevron: View,
    icon: Option<View>,
    label: View,
    count: Option<View>,
    badges: Option<View>,
}

#[expect(non_upper_case_globals)]
impl NameLine {
    const Spacing: f64 = space::Control;
}

fn name_line(line: NameLine) -> View {
    let mut words: Vec<View> = vec![Border::new().grid_column(0).content(line.label).into()];
    words.extend(
        line.count
            .map(|count| Border::new().grid_column(1).content(count).into()),
    );

    let label_and_count = Grid::new()
        .grid_column(2)
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Center)
        .margin(Thickness::new(NameLine::Spacing, 0.0, 0.0, 0.0))
        .children(words);
    let mut parts: Vec<View> = vec![Border::new().grid_column(0).content(line.chevron).into()];
    parts.extend(line.icon.map(|icon| {
        Border::new()
            .grid_column(1)
            .vertical_alignment(VerticalAlignment::Center)
            .margin(Thickness::new(NameLine::Spacing, 0.0, 0.0, 0.0))
            .content(icon)
            .into()
    }));
    parts.push(label_and_count.into());
    parts.extend(line.badges.map(|badges| {
        Border::new()
            .grid_column(3)
            .margin(Thickness::new(space::Control, 0.0, space::Cell, 0.0))
            .vertical_alignment(VerticalAlignment::Center)
            .content(badges)
            .into()
    }));

    Grid::new()
        .columns([GridLength::Auto, GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
        .margin(Thickness::new(space::Cell + line.indent, 0.0, 0.0, 0.0))
        .children(parts)
        .into()
}

#[derive(Clone)]
pub(crate) struct NameCellActions {
    pub(crate) icons: Rc<IconCache>,
    pub(crate) status_icons: StatusIcons,
    pub(crate) toggle_group: Callback<String>,
    pub(crate) toggle_process: Callback<u32>,
    pub(crate) section_gesture: Callback<SectionGesture>,
}

fn indent(depth: u8) -> f64 {
    f64::from(depth.saturating_sub(1)) * (size::Icon + NameLine::Spacing)
}

fn runs_from_package(exe_path: &str, package_full_name: &str) -> bool {
    let Some(name) = package_full_name
        .split('_')
        .next()
        .filter(|name| !name.is_empty())
    else {
        return false;
    };

    let folder = format!("\\{}_", name.to_ascii_lowercase());
    exe_path.to_ascii_lowercase().contains(&folder)
}

fn process_icon(icons: &IconCache, row: &ProcessRow) -> View {
    if is_service_host(row) {
        return table_cell::service_icon();
    }

    let package =
        Some(&*row.package_full_name).filter(|package| runs_from_package(&row.exe_path, package));
    let png = icons.icon(IconRequest {
        path: &row.exe_path,
        package_full_name: package,
    });

    match png {
        Some(png) => png_icon(png),
        None => fallback_process_icon(),
    }
}

fn window_icon(icons: &IconCache, window: &ProcessWindow, owner: &ProcessRow) -> View {
    match icons.window_icon(window.handle) {
        Some(png) => png_icon(png),
        None => process_icon(icons, owner),
    }
}

fn png_icon(png: Arc<[u8]>) -> View {
    Image::new()
        .width(size::Icon)
        .height(size::Icon)
        .vertical_alignment(VerticalAlignment::Center)
        .source_data(EncodedImage::new(png))
        .into()
}

struct NameCell<'a> {
    actions: &'a NameCellActions,
    l10n: &'a L10n,
    palette: Palette,
}

fn name_cell(cell: &NameCell<'_>, d: &DisplayRow) -> View {
    if let Some(section) = &d.section {
        return section_name_cell(cell, d, section);
    }

    match &d.child {
        Some(Child::Service(service)) => return service_name_cell(cell, d, service),
        Some(Child::Window(window)) => return window_name_cell(cell, d, window),
        Some(Child::Console) | None => {}
    }

    let chevron = if matches!(d.wsl, Some(WslRow::Environment { .. })) {
        chevron_slot(Some(expand_chevron(d.is_expanded)), None, d.height())
    } else if d.has_children && d.tree {
        let toggle = cell.actions.toggle_process.clone();
        let pid = d.row.pid;

        chevron_slot(
            Some(expand_chevron(d.is_expanded)),
            Some(Callback::new(move |()| toggle.call(pid))),
            d.height(),
        )
    } else if d.has_children {
        let toggle = cell.actions.toggle_group.clone();
        let group = d.row.name.to_string();

        chevron_slot(
            Some(expand_chevron(d.is_expanded)),
            Some(Callback::new(move |()| toggle.call(group.clone()))),
            d.height(),
        )
    } else if d.details {
        let toggle = cell.actions.toggle_process.clone();
        let pid = d.row.pid;

        chevron_slot(
            Some(expand_chevron(d.details_expanded)),
            Some(Callback::new(move |()| toggle.call(pid))),
            d.height(),
        )
    } else {
        chevron_slot(None, None, d.height())
    };

    let note = |mark: ProcessesMark, label: String| -> View {
        caption(label)
            .mark(mark)
            .foreground(cell.palette.tertiary_text)
            .vertical_alignment(VerticalAlignment::Center)
            .margin(Thickness::new(space::Control, 0.0, 0.0, 0.0))
            .into()
    };

    let count = if d.absent {
        Some(note(
            ProcessesMark::NotRunning,
            cell.l10n.processes_not_running(),
        ))
    } else if d.exited {
        Some(note(ProcessesMark::Exited, cell.l10n.processes_exited()))
    } else if d.has_children && !d.tree {
        Some(group_count(d.group_size, cell.l10n, cell.palette))
    } else {
        None
    };

    let label = match (&d.row.owner, &d.wsl) {
        (Some(owner), _) if !d.has_children && d.child.is_none() => cell.l10n.processes_owned_name(
            owner.others as i64,
            owner.name.to_string(),
            d.row.display_name.to_string(),
        ),
        (_, Some(WslRow::Environment { pid_ns, .. })) if d.row.display_name.is_empty() => {
            cell.l10n.processes_wsl_namespace(pid_ns.to_string())
        }
        _ => d.row.display_name.to_string(),
    };

    let icon = match &d.wsl {
        Some(WslRow::Environment {
            kind: EnvironmentKind::DockerContainer,
            ..
        }) => icon!(docker).size(size::Icon).build_element(),
        Some(WslRow::Environment { .. }) => distro_icon(&d.row.name),
        Some(WslRow::Process { .. }) => icon!(proc_regular).size(size::Icon).build_element(),
        None => process_icon(&cell.actions.icons, &d.row),
    };

    let depth = match d.wsl {
        Some(WslRow::Process { .. }) => d.depth.saturating_sub(1),
        _ => d.depth,
    };

    let status = if d.absent || d.exited || d.wsl.is_some() {
        StatusBadges::default()
    } else {
        d.group_badges.unwrap_or_else(|| StatusBadges::for_process(&d.row))
    };
    let label = table_cell::cell_text(label).vertical_alignment(VerticalAlignment::Center);
    let label = if cell.actions.status_icons.shows(StatusIcon::Suspended)
        && status.suspended != 0
        && status.suspended == d.group_size
    {
        label.foreground(cell.palette.secondary_text)
    } else {
        label
    };

    let line = name_line(NameLine {
        indent: indent(depth),
        chevron,
        icon: Some(icon),
        label: label.into(),
        count,
        badges: status.view(
            cell.actions.status_icons,
            d.group_badges.is_some(),
            false,
            cell.l10n,
            cell.palette,
        ),
    });

    let line = if d.depth > 1
        && !d.has_children
        && !d.absent
        && d.wsl.is_none()
        && d.row
            .windows
            .as_ref()
            .is_some_and(|windows| !windows.is_empty())
    {
        Grid::new()
            .children((
                line,
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .margin(Thickness::new(
                        space::Cell + indent(depth - 1),
                        0.0,
                        0.0,
                        0.0,
                    ))
                    .width(Chevron::Slot)
                    .height(d.height())
                    .content(window_kind()),
            ))
            .into()
    } else {
        line
    };

    let line = table_cell::dimmed(line, d.exited || d.absent);

    name_row(d, line, cell.palette)
}

fn rules(d: &DisplayRow, palette: Palette) -> Option<View> {
    if !has_rules(d) {
        return None;
    }

    let mut lines: Vec<View> = Vec::new();

    if d.rule_below {
        lines.push(
            separator(palette)
                .mark(ProcessesMark::PinnedRule)
                .vertical_alignment(VerticalAlignment::Bottom)
                .into(),
        );
    }

    if let Some(edge) = d.drop_edge {
        lines.push(
            Border::new()
                .mark(ProcessesMark::DropLine)
                .height(DropLine::Thickness)
                .background(ThemeBrush::Accent)
                .vertical_alignment(match edge {
                    DropEdge::Above => VerticalAlignment::Top,
                    DropEdge::Below => VerticalAlignment::Bottom,
                })
                .into(),
        );
    }

    Some(Grid::new().children(lines).into())
}

fn has_rules(d: &DisplayRow) -> bool {
    d.rule_below || d.drop_edge.is_some()
}

fn ruled(d: &DisplayRow, palette: Palette, layers: impl IntoIterator<Item = View>) -> View {
    let mut layers: Vec<View> = layers.into_iter().collect();
    layers.extend(rules(d, palette));

    Grid::new().height(d.height()).children(layers).into()
}

fn name_row(d: &DisplayRow, line: View, palette: Palette) -> View {
    let bar = d.highlight.map(|band| selection_bar_for(d.height(), band));

    ruled(d, palette, bar.into_iter().chain([line]))
}

fn service_name_cell(cell: &NameCell<'_>, d: &DisplayRow, service: &HostedService) -> View {
    let line = name_line(NameLine {
        indent: indent(d.depth),
        chevron: chevron_slot(None, None, d.height()),
        icon: Some(table_cell::service_icon()),
        label: table_cell::cell_text(&*service.display_name)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
        count: None,
        badges: None,
    });

    name_row(d, line, cell.palette)
}

fn window_name_cell(cell: &NameCell<'_>, d: &DisplayRow, window: &ProcessWindow) -> View {
    let title = if window.title.is_empty() {
        d.row.display_name.to_string()
    } else {
        window.title.to_string()
    };

    let line = name_line(NameLine {
        indent: indent(d.depth),
        chevron: chevron_slot(Some(window_kind()), None, d.height()),
        icon: Some(window_icon(&cell.actions.icons, window, &d.row)),
        label: table_cell::cell_text(title)
            .foreground(cell.palette.secondary_text)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
        count: None,
        badges: window.hung.then(StatusBadges::window).and_then(|status| {
            status.view(cell.actions.status_icons, false, true, cell.l10n, cell.palette)
        }),
    });

    name_row(d, line, cell.palette)
}

fn wsl_notes(l10n: &L10n) -> Tooltip {
    let note = |line: String| -> View { text(line).text_wrapping(TextWrapping::Wrap).into() };

    Tooltip::rich(StackPanel::new().spacing(space::Compact).children((
        note(l10n.processes_wsl_note_heading()),
        note(l10n.processes_wsl_note_rows()),
        note(l10n.processes_wsl_note_memory()),
    )))
}

fn section_name_cell(cell: &NameCell<'_>, d: &DisplayRow, section: &SectionRow) -> View {
    let label = body_strong(section_label(cell.l10n, section.id))
        .text_wrapping(TextWrapping::NoWrap)
        .text_trimming(TextTrimming::CharacterEllipsis)
        .vertical_alignment(VerticalAlignment::Center);
    let label: View = if section.id == SectionId::Category(ProcessCategory::Wsl) {
        label
            .mark(ProcessesMark::WslNotes)
            .tooltip_with(wsl_notes(cell.l10n))
    } else {
        label.into()
    };

    let line = name_line(NameLine {
        indent: 0.0,
        chevron: chevron_slot(Some(expand_chevron(d.is_expanded)), None, d.height()),
        icon: None,
        badges: None,
        label,
        count: Some(group_count(d.group_size, cell.l10n, cell.palette)),
    });

    let line = table_cell::dimmed(line, d.lifted);

    section_grip(&cell.actions.section_gesture, section.id)
        .content(ruled(d, cell.palette, [line]))
        .into()
}

fn section_grip(gesture: &Callback<SectionGesture>, section: SectionId) -> Border {
    let (pressed, moved, released, lost) = (
        gesture.clone(),
        gesture.clone(),
        gesture.clone(),
        gesture.clone(),
    );

    Border::new()
        .mark(ProcessesMark::SectionGrip)
        .background(Color::transparent())
        .capture_pointer_on_press(true)
        .on_pointer_pressed(move |pointer: PointerEventInfo| {
            if pointer.is_left_button_pressed {
                pressed.call(SectionGesture::Grab {
                    section,
                    at: pointer.window_y,
                    offset: pointer.y,
                });
            }
        })
        .on_pointer_moved(move |pointer: PointerEventInfo| {
            if pointer.is_left_button_pressed {
                moved.call(SectionGesture::Move {
                    at: pointer.window_y,
                });
            }
        })
        .on_pointer_released(move |_: PointerEventInfo| {
            released.call(SectionGesture::Release);
        })
        .on_pointer_capture_lost(move || {
            lost.call(SectionGesture::Lost);
        })
}

fn sort_mark(sorted: Option<bool>) -> Option<View> {
    sorted.map(|descending| heading_sort(descending).into())
}

fn header(sorted: Option<bool>, parts: impl IntoIterator<Item = View>) -> Grid {
    header_frame().children(
        sort_mark(sorted)
            .into_iter()
            .chain(parts)
            .collect::<Vec<View>>(),
    )
}

fn name_header(label: String, place: &Place) -> View {
    let (sorted, palette) = (place.sorted, place.palette);
    let label = if place.panel {
        body_strong(label).foreground(palette.primary_text)
    } else {
        heading_label(label, palette)
    };

    let label: View = label
        .vertical_alignment(VerticalAlignment::Bottom)
        .margin(Thickness::new(
            space::Cell + Chevron::Slot + NameLine::Spacing,
            0.0,
            0.0,
            0.0,
        ))
        .into();

    with_column_menu(&place.menu, header(sorted, [label]))
}

fn metric_header(label: String, value: String, place: &Place) -> View {
    let (sorted, palette) = (place.sorted, place.palette);
    let value = if place.panel {
        body_medium(value).foreground(palette.primary_text)
    } else {
        text(value)
    };

    let label = if place.panel {
        heading_label(label, palette).foreground(palette.primary_text)
    } else {
        heading_label(label, palette)
    };

    with_column_menu(
        &place.menu,
        header(
            sorted,
            [StackPanel::new()
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(Thickness::xy(space::Cell, 0.0))
                .children((
                    value
                        .text_wrapping(TextWrapping::NoWrap)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .horizontal_alignment(HorizontalAlignment::Right),
                    label
                        .text_wrapping(TextWrapping::NoWrap)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .horizontal_alignment(HorizontalAlignment::Right),
                ))
                .into()],
        ),
    )
}

fn text_header(label: String, place: &Place, align: HorizontalAlignment) -> View {
    with_column_menu(
        &place.menu,
        header(
            place.sorted,
            [heading_label(label, place.palette)
                .text_wrapping(TextWrapping::NoWrap)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .horizontal_alignment(align)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(Thickness::xy(space::Cell, 0.0))
                .into()],
        ),
    )
}

#[derive(Clone)]
struct Place {
    panel: bool,
    width: f64,
    min_width: f64,
    sorted: Option<bool>,
    palette: Palette,
    menu: Callback<()>,
    cell: Option<CellFn<DisplayRow>>,
}

type Column = ColumnSpec<DisplayRow, ProcessColumn>;

fn pid_value(d: &DisplayRow) -> Option<String> {
    if d.section.is_some() || d.absent {
        return None;
    }

    match (&d.wsl, &d.child) {
        (Some(WslRow::Environment { .. }), _) => None,
        (Some(WslRow::Process { .. }), _) => Some(d.row.pid.to_string()),
        (None, Some(Child::Window(_) | Child::Service(_))) => None,
        (None, _) if d.has_children => None,
        (None, _) => Some(d.row.pid.to_string()),
    }
}

fn process_name_value(d: &DisplayRow) -> Option<String> {
    if d.section.is_some() {
        return None;
    }

    match (&d.wsl, &d.child) {
        (Some(WslRow::Environment { .. }), _) => None,
        (None, Some(Child::Window(_) | Child::Service(_))) => None,
        _ => Some(d.row.name.to_string()),
    }
}

fn text_column<F>(
    id: ProcessColumn,
    label: String,
    mut place: Place,
    align: HorizontalAlignment,
    value: F,
) -> Column
where
    F: Fn(&DisplayRow) -> Option<String> + 'static,
{
    let (width, min_width, palette) = (place.width, place.min_width, place.palette);
    let cached = place.cell.take();
    let header = move || text_header(label.clone(), &place, align);

    let cell = cached.unwrap_or_else(|| {
        Rc::new(move |d: &DisplayRow| {
            let text = value(d).map(|value| {
                table_cell::cell_text(value)
                    .horizontal_alignment(align)
                    .vertical_alignment(VerticalAlignment::Center)
                    .margin(Thickness::xy(space::Cell, 0.0))
                    .into()
            });

            ruled(d, palette, text)
        })
    });

    ColumnSpec::new_with_shared_cell(id, header, width, cell)
        .min_width(min_width)
        .flush()
        .sortable()
}

#[derive(Clone, Copy)]
enum DetailScope {
    Process,
    Group,
}

fn detail_row(d: &DisplayRow, scope: DetailScope) -> Option<&ProcessRow> {
    if d.section.is_some() || d.absent {
        return None;
    }

    match (&d.wsl, &d.child, scope) {
        (Some(WslRow::Environment { .. }), _, _) => None,
        (None, Some(Child::Window(_) | Child::Service(_)), _) => None,
        (None, _, DetailScope::Process) if d.has_children => None,
        _ => Some(&d.row),
    }
}

fn detail_column<F>(
    id: ProcessColumn,
    l10n: &L10n,
    place: Place,
    scope: DetailScope,
    text: F,
) -> Column
where
    F: Fn(&L10n, &ProcessRow) -> String + 'static,
{
    let words = l10n.clone();

    text_column(
        id,
        column_label(l10n, id),
        place,
        HorizontalAlignment::Left,
        move |d| {
            detail_row(d, scope)
                .map(|row| text(&words, row))
                .filter(|shown| !shown.is_empty())
        },
    )
}

fn status_label(l10n: &L10n, status: ProcessStatus) -> String {
    match status {
        ProcessStatus::Running => String::new(),
        ProcessStatus::Suspended => l10n.processes_status_suspended(),
        ProcessStatus::Efficiency => l10n.processes_status_efficiency(),
    }
}

fn platform_label(l10n: &L10n, architecture: Architecture) -> String {
    match architecture {
        Architecture::Unknown => String::new(),
        Architecture::X86 => l10n.processes_platform_x86(),
        Architecture::X64 => l10n.processes_platform_x64(),
        Architecture::Arm => l10n.processes_platform_arm(),
        Architecture::Arm64 => l10n.processes_platform_arm64(),
        Architecture::Arm64X86Compatible => l10n.processes_platform_arm64_x86(),
        Architecture::Arm64X64Compatible => l10n.processes_platform_arm64_x64(),
    }
}

fn elevated_label(l10n: &L10n, elevated: Option<bool>) -> String {
    match elevated {
        Some(true) => l10n.processes_elevated_yes(),
        Some(false) => l10n.processes_elevated_no(),
        None => String::new(),
    }
}

fn isolation_label(l10n: &L10n, isolation: Isolation) -> String {
    match isolation {
        Isolation::Unknown | Isolation::None => String::new(),
        Isolation::AppContainer => l10n.processes_isolation_app_container(),
        Isolation::Uwp => l10n.processes_isolation_uwp(),
        Isolation::Silo => l10n.processes_isolation_silo(),
    }
}

fn gpu_engine_label(l10n: &L10n, row: &ProcessRow) -> String {
    row.details
        .gpu_engine
        .as_ref()
        .map(|label| l10n.processes_gpu_engine(label.adapter.to_string(), label.engine.to_string()))
        .unwrap_or_default()
}

fn name_column(mut place: Place, actions: NameCellActions, l10n: L10n) -> Column {
    let header_l10n = l10n.clone();
    let (width, min_width, palette) = (place.width, place.min_width, place.palette);
    let cached = place.cell.take();
    let header = move || name_header(header_l10n.processes_col_name(), &place);

    let cell = cached.unwrap_or_else(|| {
        Rc::new(move |d: &DisplayRow| {
            let cell = NameCell {
                actions: &actions,
                l10n: &l10n,
                palette,
            };

            name_cell(&cell, d)
        })
    });

    ColumnSpec::new_with_shared_cell(ProcessColumn::Name, header, width, cell)
        .min_width(min_width)
        .flush()
        .sortable()
}

struct MetricColumn<F, H> {
    id: ProcessColumn,
    label: String,
    total: String,
    place: Place,
    value: F,
    heat: H,
    threshold: f32,
}

fn metric_column<F, H>(column: MetricColumn<F, H>) -> Column
where
    F: Fn(&ProcessRow) -> (String, bool) + 'static,
    H: Fn(&ProcessRow) -> (f32, Color) + 'static,
{
    let MetricColumn {
        id,
        label,
        total,
        mut place,
        value,
        heat,
        threshold,
    } = column;
    let (width, min_width, palette) = (place.width, place.min_width, place.palette);
    let cached = place.cell.take();
    let header = move || metric_header(label.clone(), total.clone(), &place);

    let cell = cached.unwrap_or_else(|| {
        Rc::new(move |d: &DisplayRow| {
            if d.absent || d.child.as_ref().is_some_and(|child| !child.has_metrics()) {
                return ruled(d, palette, []);
            }

            let (text, zero) = value(&d.row);
            let heat = if d.section.is_some() || zero {
                None
            } else {
                let (share, color) = heat(&d.row);

                Some(Heat {
                    share,
                    threshold,
                    color,
                })
            };

            let cell = metric_cell(
                Metric {
                    text,
                    zero,
                    heat,
                    height: d.height(),
                },
                palette,
            );

            match rules(d, palette) {
                Some(rules) => Grid::new().children((cell, rules)).into(),
                None => cell,
            }
        })
    });

    ColumnSpec::new_with_shared_cell(id, header, width, cell)
        .min_width(min_width)
        .flush()
        .sortable()
}

pub(crate) struct ColumnInputs<'a> {
    pub(crate) panel: bool,
    pub(crate) layout: &'a ColumnLayout,
    pub(crate) machine: Option<MachineSummary>,
    pub(crate) rows: &'a [ProcessRow],
    pub(crate) memory_as_percent: bool,
    pub(crate) units: Units,
    pub(crate) actions: NameCellActions,
    pub(crate) sort_column: ProcessColumn,
    pub(crate) descending: bool,
    pub(crate) palette: Palette,
    pub(crate) l10n: &'a L10n,
    pub(crate) header_menu: Callback<()>,
    pub(crate) target: Callback<ProcessesMsg>,
}

#[derive(Default)]
pub(crate) struct CellsCache {
    columns: Vec<(ProcessColumn, CellsContext, CellFn<DisplayRow>)>,
    cells: Rc<[CellFn<DisplayRow>]>,
}

#[derive(Clone, PartialEq)]
struct CellsContext {
    memory_as_percent: bool,
    units: Units,
    memory_total_bytes: u64,
    net_max: f32,
    disk_max: f32,
    gpu_memory_max: f32,
    accent: Color,
    palette: Palette,
    l10n: L10n,
    target: Callback<ProcessesMsg>,
    icons_revision: u64,
    status_icons: StatusIcons,
}

impl CellsContext {
    fn for_column(&self, column: ProcessColumn) -> Self {
        let mut context = self.clone();

        if !matches!(
            column,
            ProcessColumn::Memory
                | ProcessColumn::Disk
                | ProcessColumn::Net
                | ProcessColumn::GpuMemory
        ) {
            context.units = Units::default();
        } else if column != ProcessColumn::Net {
            context.units.network = Default::default();
        }

        if column != ProcessColumn::Memory {
            context.memory_as_percent = false;
            context.memory_total_bytes = 0;
        }
        if column != ProcessColumn::Net {
            context.net_max = 0.0;
        }
        if column != ProcessColumn::Disk {
            context.disk_max = 0.0;
        }
        if column != ProcessColumn::GpuMemory {
            context.gpu_memory_max = 0.0;
        }
        if column != ProcessColumn::Name {
            context.icons_revision = 0;
            context.status_icons = StatusIcons::default();
        }

        context
    }
}

#[tracing::instrument(skip_all, level = "trace", name = "processes_probe.columns")]
pub(crate) fn build_columns(
    inputs: ColumnInputs<'_>,
    cache: &mut CellsCache,
) -> (Vec<Column>, Rc<[CellFn<DisplayRow>]>) {
    let ColumnInputs {
        panel,
        layout,
        machine,
        rows,
        memory_as_percent,
        units,
        actions,
        sort_column,
        descending,
        palette,
        l10n,
        header_menu,
        target,
    } = inputs;
    let display_units = units;
    let network = Rate::network(units);
    let disk = Rate::disk(units);
    let units = units.bytes;

    let net_max = rows.iter().map(|r| r.net_bytes).max().unwrap_or(0).max(1) as f32;
    let disk_max = rows.iter().map(|r| r.disk_bytes).max().unwrap_or(0).max(1) as f32;
    let net_total = rows
        .iter()
        .map(|r| r.net_bytes)
        .fold(0, u64::saturating_add);
    let disk_total: u64 = rows.iter().map(|r| r.disk_bytes).sum();
    let memory_total_bytes = machine.as_ref().map_or(0, |m| m.memory_total_bytes);
    let cpu_total = machine
        .as_ref()
        .map(|m| percent(m.cpu_percent))
        .unwrap_or_default();
    let gpu_total = machine
        .as_ref()
        .map(|m| percent(m.gpu_percent))
        .unwrap_or_default();
    let gpu_memory_total = machine
        .as_ref()
        .map(|m| format::bytes(units, m.gpu_memory_used_bytes))
        .unwrap_or_default();
    let gpu_memory_max = rows
        .iter()
        .map(|r| r.gpu_memory_bytes)
        .max()
        .unwrap_or(0)
        .max(1) as f32;
    let memory_share = move |bytes: u64| {
        if memory_total_bytes > 0 {
            bytes as f32 / memory_total_bytes as f32
        } else {
            0.0
        }
    };

    let memory_used = match (machine.as_ref(), memory_as_percent) {
        (Some(m), true) if m.memory_total_bytes > 0 => {
            percent(memory_share(m.memory_used_bytes) * 100.0)
        }
        (Some(m), false) => format::bytes(units, m.memory_used_bytes),
        _ => String::new(),
    };

    let accent = accent_color();
    let visible: Vec<_> = layout
        .columns()
        .into_iter()
        .filter(|column| column.visible)
        .collect();

    let context = CellsContext {
        memory_as_percent,
        units: display_units,
        memory_total_bytes,
        net_max,
        disk_max,
        gpu_memory_max,
        accent,
        palette,
        l10n: l10n.clone(),
        target,
        icons_revision: actions.icons.revision(),
        status_icons: actions.status_icons,
    };

    let mut next = Vec::with_capacity(visible.len());
    let columns: Vec<Column> = visible
        .into_iter()
        .map(|column| {
            let context = context.for_column(column.column);
            let cached = cache
                .columns
                .iter()
                .find(|(id, previous, _)| *id == column.column && *previous == context)
                .map(|(_, _, cell)| cell.clone());
            let place = Place {
                panel,
                width: column.width,
                min_width: column.min_width,
                sorted: (sort_column == column.column).then_some(descending),
                palette,
                menu: header_menu.clone(),
                cell: cached,
            };

            let built = match column.column {
                ProcessColumn::Name => name_column(place, actions.clone(), l10n.clone()),
                ProcessColumn::Pid => text_column(
                    ProcessColumn::Pid,
                    l10n.processes_col_pid(),
                    place,
                    HorizontalAlignment::Right,
                    pid_value,
                ),
                ProcessColumn::ProcessName => text_column(
                    ProcessColumn::ProcessName,
                    l10n.processes_col_process_name(),
                    place,
                    HorizontalAlignment::Left,
                    process_name_value,
                ),
                ProcessColumn::Cpu => metric_column(MetricColumn {
                    id: ProcessColumn::Cpu,
                    label: l10n.processes_col_cpu(),
                    total: cpu_total.clone(),
                    place,
                    value: |r: &ProcessRow| (percent(r.cpu_percent), r.cpu_percent < Cpu::Zero),
                    heat: move |r: &ProcessRow| {
                        let load = if is_idle(r) {
                            0.0
                        } else {
                            r.cpu_percent / 100.0
                        };
                        (load, accent)
                    },
                    threshold: Cpu::HeatThreshold,
                }),
                ProcessColumn::Memory => metric_column(MetricColumn {
                    id: ProcessColumn::Memory,
                    label: l10n.processes_col_memory(),
                    total: memory_used.clone(),
                    place,
                    value: move |r: &ProcessRow| {
                        let shown = if memory_as_percent {
                            percent(memory_share(r.memory_bytes) * 100.0)
                        } else {
                            format::bytes(units, r.memory_bytes)
                        };
                        (shown, r.memory_bytes == 0)
                    },
                    heat: move |r: &ProcessRow| {
                        (
                            memory_share(r.memory_bytes),
                            memory_heat_color(r, accent, palette),
                        )
                    },
                    threshold: Heat::Threshold,
                }),
                ProcessColumn::Net => metric_column(MetricColumn {
                    id: ProcessColumn::Net,
                    label: l10n.processes_col_net(),
                    total: format::rate(network, net_total),
                    place,
                    value: move |r: &ProcessRow| {
                        (format::rate(network, r.net_bytes), r.net_bytes == 0)
                    },
                    heat: move |r: &ProcessRow| (r.net_bytes as f32 / net_max, accent),
                    threshold: Heat::Threshold,
                }),
                ProcessColumn::Disk => metric_column(MetricColumn {
                    id: ProcessColumn::Disk,
                    label: l10n.processes_col_disk(),
                    total: format::rate(disk, disk_total),
                    place,
                    value: move |r: &ProcessRow| {
                        (format::rate(disk, r.disk_bytes), r.disk_bytes == 0)
                    },
                    heat: move |r: &ProcessRow| (r.disk_bytes as f32 / disk_max, accent),
                    threshold: Heat::Threshold,
                }),
                ProcessColumn::Gpu => metric_column(MetricColumn {
                    id: ProcessColumn::Gpu,
                    label: l10n.processes_col_gpu(),
                    total: gpu_total.clone(),
                    place,
                    value: |r: &ProcessRow| (percent(r.gpu_percent), r.gpu_percent < Cpu::Zero),
                    heat: move |r: &ProcessRow| (r.gpu_percent / 100.0, accent),
                    threshold: Cpu::HeatThreshold,
                }),
                ProcessColumn::GpuMemory => metric_column(MetricColumn {
                    id: ProcessColumn::GpuMemory,
                    label: l10n.processes_col_gpu_memory(),
                    total: gpu_memory_total.clone(),
                    place,
                    value: move |r: &ProcessRow| {
                        (
                            format::bytes(units, r.gpu_memory_bytes),
                            r.gpu_memory_bytes == 0,
                        )
                    },
                    heat: move |r: &ProcessRow| {
                        (r.gpu_memory_bytes as f32 / gpu_memory_max, accent)
                    },
                    threshold: Heat::Threshold,
                }),
                ProcessColumn::Status => detail_column(
                    column.column,
                    l10n,
                    place,
                    DetailScope::Process,
                    |l10n, r| status_label(l10n, r.details.status),
                ),
                ProcessColumn::Publisher => {
                    detail_column(column.column, l10n, place, DetailScope::Group, |_, r| {
                        r.details.publisher.to_string()
                    })
                }
                ProcessColumn::User => {
                    detail_column(column.column, l10n, place, DetailScope::Group, |_, r| {
                        r.details.user.to_string()
                    })
                }
                ProcessColumn::CommandLine => {
                    detail_column(column.column, l10n, place, DetailScope::Process, |_, r| {
                        r.details.command_line.to_string()
                    })
                }
                ProcessColumn::ImagePath => {
                    detail_column(column.column, l10n, place, DetailScope::Group, |_, r| {
                        r.exe_path.to_string()
                    })
                }
                ProcessColumn::GpuEngine => detail_column(
                    column.column,
                    l10n,
                    place,
                    DetailScope::Process,
                    gpu_engine_label,
                ),
                ProcessColumn::Platform => {
                    detail_column(column.column, l10n, place, DetailScope::Group, |l10n, r| {
                        platform_label(l10n, r.details.architecture)
                    })
                }
                ProcessColumn::Elevated => detail_column(
                    column.column,
                    l10n,
                    place,
                    DetailScope::Process,
                    |l10n, r| elevated_label(l10n, r.details.elevated),
                ),
                ProcessColumn::Isolation => {
                    detail_column(column.column, l10n, place, DetailScope::Group, |l10n, r| {
                        isolation_label(l10n, r.details.isolation)
                    })
                }
            };

            next.push((column.column, context, built.cell.clone()));
            built
        })
        .collect();

    if cache.cells.len() != columns.len()
        || cache
            .cells
            .iter()
            .zip(&columns)
            .any(|(before, column)| !Rc::ptr_eq(before, &column.cell))
    {
        cache.cells = columns.iter().map(|column| column.cell.clone()).collect();
    }
    cache.columns = next;
    (columns, cache.cells.clone())
}

pub(crate) fn section_label(l10n: &L10n, id: SectionId) -> String {
    match id {
        SectionId::Pinned => l10n.processes_category_pinned(),
        SectionId::Category(category) => category_label(l10n, category),
    }
}

pub(crate) fn category_label(l10n: &L10n, category: ProcessCategory) -> String {
    match category {
        ProcessCategory::App => l10n.processes_category_app(),
        ProcessCategory::BackgroundThirdParty => l10n.processes_category_background_third_party(),
        ProcessCategory::Wsl => l10n.processes_category_wsl(),
        ProcessCategory::BackgroundMicrosoft => l10n.processes_category_background_microsoft(),
        ProcessCategory::WindowsService => l10n.processes_category_windows_service(),
        ProcessCategory::WindowsKernel => l10n.processes_category_windows_kernel(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::processes::components::grouping::tests::process;

    #[test]
    fn reports_and_sorting_reuse_cell_renderers_and_network_only_changes_its_column() {
        use app_contracts::features::settings::NetworkUnits;
        let l10n = L10n::default();
        let palette = Palette::of(windows_reactor::ColorScheme::Light);
        let layout = ColumnLayout::default();
        let actions = NameCellActions {
            icons: Rc::new(IconCache::default()),
            status_icons: StatusIcons::default(),
            toggle_group: Callback::new(|_: String| {}),
            toggle_process: Callback::new(|_: u32| {}),
            section_gesture: Callback::new(|_: SectionGesture| {}),
        };
        let header_menu = Callback::new(|()| {});
        let target = Callback::new(|_: ProcessesMsg| {});
        let mut cache = CellsCache::default();
        let mut render = |rows: &[ProcessRow], machine, units, sort_column, descending| {
            build_columns(
                ColumnInputs {
                    panel: false,
                    layout: &layout,
                    machine,
                    rows,
                    memory_as_percent: false,
                    units,
                    actions: actions.clone(),
                    sort_column,
                    descending,
                    palette,
                    l10n: &l10n,
                    header_menu: header_menu.clone(),
                    target: target.clone(),
                },
                &mut cache,
            )
        };
        let units = Units::default();
        let mut rows = [process(10).row, process(20).row];
        let (_, initial) = render(&rows, None, units, ProcessColumn::Cpu, true);
        assert!(!initial.is_empty());
        let (_, repeated) = render(&rows, None, units, ProcessColumn::Cpu, true);
        assert!(Rc::ptr_eq(&initial, &repeated));

        let cpu = Some(MachineSummary { cpu_percent: 31.5, ..Default::default() });
        let (_, new_total) = render(&rows, cpu, units, ProcessColumn::Cpu, true);
        assert!(Rc::ptr_eq(&initial, &new_total));
        rows.reverse();
        let (_, sorted) = render(&rows, None, units, ProcessColumn::Cpu, false);
        assert!(Rc::ptr_eq(&initial, &sorted));

        rows[0].cpu_percent = 35.0;
        let (_, new_cpu) = render(&rows, None, units, ProcessColumn::Cpu, false);
        assert!(Rc::ptr_eq(&sorted, &new_cpu));

        let changed = |columns: &[Column], before: &[CellFn<DisplayRow>]| {
            columns.iter().zip(before)
                .filter(|(column, previous)| !Rc::ptr_eq(&column.cell, previous))
                .map(|(column, _)| column.id)
                .collect::<Vec<_>>()
        };
        rows[0].net_bytes = 1_250_000;
        let (new_columns, new_network) = render(&rows, None, units, ProcessColumn::Cpu, false);
        assert_eq!(changed(&new_columns, &new_cpu), [ProcessColumn::Net]);

        let bytes = Units { network: NetworkUnits::Bytes, ..units };
        let (new_columns, _) = render(&rows, None, bytes, ProcessColumn::Cpu, false);
        assert_eq!(changed(&new_columns, &new_network), [ProcessColumn::Net]);
    }

    #[test]
    fn a_packaged_app_takes_its_package_icon() {
        assert!(runs_from_package(
            r"C:\Program Files\WindowsApps\Claude_2.9939.2.0_x64__pzs8sxrjxfjjc\app\claude.exe",
            "Claude_2.9939.2.0_x64__pzs8sxrjxfjjc",
        ));
        assert!(runs_from_package(
            r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe",
            "MicrosoftWindows.Client.CBS_1000.26100.360.0_x64__cw5n1h2txyewy",
        ));
    }

    #[test]
    fn a_broker_running_for_a_package_keeps_its_own_icon() {
        assert!(!runs_from_package(
            r"C:\Windows\System32\RuntimeBroker.exe",
            "Claude_2.9939.2.0_x64__pzs8sxrjxfjjc",
        ));
        assert!(!runs_from_package(
            r"C:\Windows\System32\RuntimeBroker.exe",
            ""
        ));
    }
}
