use app_contracts::features::metrics::{
    MEMORY_OTHER_LAYER, MEMORY_REMAINDER_LAYER, MemoryProcessComposition, MemoryProcessRow,
};
use app_contracts::features::settings::SidebarChart;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, TextTrimming, Thickness, TooltipExt,
    VerticalAlignment, View,
};

use super::participant_plot::{band_view, layer_color, render_layers};
use super::participant_table::{other_processes_button, participant_table};
use super::processes::{heading, percentage_cell};
use crate::format;
use crate::pages::performance::{MemoryParticipants, PerformanceMark, ResourceProps};
use crate::theme::{radius, space};
use crate::widgets::metric_chart::publish_chart;
use crate::widgets::table::ColumnSpec;
use crate::widgets::table_cell::cell_text;
use crate::widgets::text::text;

#[derive(Clone, Copy, PartialEq, Eq, guinea::Mark)]
enum Column {
    Name,
    PrivateWorkingSet,
    Percent,
}

pub(in crate::pages::performance) fn process_plot(
    props: &ResourceProps<'_>,
    chart: &Chart,
    processes: &MemoryParticipants<'_>,
) -> View {
    let composition = processes.state.sample.as_deref();
    let layers = composition.map_or(&[][..], |sample| sample.layers.as_slice());
    let strokes = render_layers(
        chart,
        layers
            .iter()
            .map(|layer| (layer.id, layer.points.as_slice())),
        props.palette,
        processes.interaction.hovered,
        true,
    );
    publish_chart(
        chart,
        SidebarChart::Memory,
        composition.map_or_else(Vec::new, |sample| sample.total.clone()),
        100.0,
        props.cadence_ms,
        props.palette,
        radius::Card,
        strokes,
    );

    band_view(chart, processes.interaction.hover.clone())
}

fn rows(
    props: &ResourceProps<'_>,
    composition: &MemoryProcessComposition,
    processes: &MemoryParticipants<'_>,
) -> View {
    let palette = props.palette;
    let units = props.units;
    let capacity = composition.capacity_bytes;
    let mut rows: Vec<_> = composition
        .rows
        .iter()
        .take_while(|row| row.id == row.layer)
        .cloned()
        .collect();
    if composition.other_process_bytes > 0 {
        let count = composition.rows.len() - rows.len();
        rows.push(MemoryProcessRow {
            id: MEMORY_OTHER_LAYER,
            layer: MEMORY_OTHER_LAYER,
            name: props
                .l10n
                .performance_memory_other_processes(count as i64)
                .into(),
            image: props.l10n.performance_memory_other_processes_tip().into(),
            bytes: composition.other_process_bytes,
        });
        if processes.other_expanded {
            rows.extend(
                composition
                    .rows
                    .iter()
                    .filter(|row| row.layer == MEMORY_OTHER_LAYER)
                    .cloned(),
            );
        }
    }
    if composition.other_memory_bytes > 0 {
        rows.push(MemoryProcessRow {
            id: MEMORY_REMAINDER_LAYER,
            layer: MEMORY_REMAINDER_LAYER,
            name: props.l10n.performance_memory_other().into(),
            image: props.l10n.performance_memory_other_tip().into(),
            bytes: composition.other_memory_bytes,
        });
    }

    let colors: Vec<_> = composition
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| (layer.id, layer_color(palette, index, layer.id)))
        .collect();
    let expanded = processes.other_expanded;
    let toggle_other = processes.toggle_other.clone();
    let name = props.l10n.performance_process_chart_executable();
    let name = ColumnSpec::new_with_header(
        Column::Name,
        move || heading(name.clone(), palette, HorizontalAlignment::Left),
        220.0,
        move |row: &MemoryProcessRow| {
            let color = colors
                .iter()
                .find(|(id, _)| *id == row.layer)
                .map(|(_, color)| *color);
            let name = row.name.to_string();
            let tooltip = if row.image.is_empty() {
                name.clone()
            } else {
                row.image.to_string()
            };
            let cell: View = if row.id == MEMORY_OTHER_LAYER {
                other_processes_button(
                    name,
                    expanded,
                    toggle_other.clone(),
                    PerformanceMark::MemoryOtherProcesses,
                )
            } else {
                cell_text(name)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .into()
            };

            let indent = if row.id != row.layer {
                space::Cell
            } else {
                0.0
            };
            let swatch = Border::new()
                .width(space::Control)
                .height(space::Control)
                .corner_radius(radius::Control / 2.0)
                .vertical_alignment(VerticalAlignment::Center);
            let swatch = match color {
                Some(color) => swatch.background(color),
                None => swatch,
            };
            Grid::new()
                .margin(Thickness::new(indent, 0.0, 0.0, 0.0))
                .columns([GridLength::Pixel(space::Control), GridLength::Star(1.0)])
                .column_spacing(space::Control)
                .children((swatch, Border::new().grid_column(1).content(cell)))
                .tooltip(tooltip)
                .into()
        },
    )
    .fill();

    let pws = props.l10n.performance_memory_private_working_set();
    let size = ColumnSpec::new_with_header(
        Column::PrivateWorkingSet,
        move || heading(pws.clone(), palette, HorizontalAlignment::Right),
        150.0,
        move |row: &MemoryProcessRow| {
            cell_text(format::bytes(units, row.bytes))
                .foreground(palette.primary_text)
                .horizontal_alignment(HorizontalAlignment::Right)
                .into()
        },
    );
    let title = props.l10n.performance_memory_process_percent();
    let heading_title = title.clone();
    let tip = props.l10n.performance_memory_process_percent_tip();
    let maximum = format::percent(100.0);
    let header_maximum = maximum.clone();
    let percent = ColumnSpec::new_with_header(
        Column::Percent,
        move || {
            percentage_cell(
                heading(heading_title.clone(), palette, HorizontalAlignment::Right)
                    .tooltip(tip.clone()),
                &heading_title,
                &header_maximum,
            )
        },
        0.0,
        move |row: &MemoryProcessRow| {
            percentage_cell(
                cell_text(format::percent(row.bytes as f32 / capacity as f32 * 100.0))
                    .foreground(palette.primary_text)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .into(),
                &title,
                &maximum,
            )
        },
    )
    .auto();

    participant_table(
        rows,
        vec![name, size, percent],
        palette,
        processes.interaction.clone(),
        |row| (row.id, row.layer),
    )
}

pub(in crate::pages::performance) fn participants(
    props: &ResourceProps<'_>,
    processes: &MemoryParticipants<'_>,
) -> View {
    let content = processes.state.sample.as_deref().map_or_else(
        || {
            text(props.l10n.performance_memory_process_waiting())
                .margin(Thickness::uniform(space::Header))
                .foreground(props.palette.secondary_text)
                .into()
        },
        |composition| rows(props, composition, processes),
    );
    Border::new()
        .mark(PerformanceMark::MemoryProcessInspection)
        .content(content)
        .into()
}
