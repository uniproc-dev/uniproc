use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::performance::disk::*;
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Callback, Grid, GridLength, HorizontalAlignment, InputModifiers, PointerEventInfo,
    StackPanel, TextTrimming, Thickness, TooltipExt, View,
};

use super::plot::{HeatInput, HeatMap, process_color};
use super::{
    DiskFileSelection, DiskProps, DiskSort, DiskUiAction, PerformanceMark, in_period, name,
};
use crate::format;
use crate::theme::{radius, space};
use crate::widgets::table::{ColumnSpec, Look, SortState, table};
use crate::widgets::text::{caption, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq, guinea::Mark)]
enum Column {
    Name,
    Read,
    Write,
    History,
}

struct ProcessRow {
    id: DiskProcessId,
    name: String,
    bytes: DiskBytes,
    history: HeatInput,
    has_file_io: bool,
}

struct FileRow {
    file: DiskFileSelection,
    name: String,
    detail: Option<Arc<str>>,
    bytes: DiskBytes,
    history: HeatInput,
}

#[tracing::instrument(skip_all, level = "debug", name = "disk_io.tables")]
pub(super) fn view(props: &DiskProps<'_>, frame: &Arc<DiskFrame>) -> Grid {
    let all = frame
        .processes
        .iter()
        .filter(|process| process.total.combined() > 0)
        .collect::<Vec<_>>();
    let selected = all
        .iter()
        .copied()
        .filter(|process| props.selection.processes.contains(&process.id))
        .collect::<Vec<_>>();
    let file_sources = if selected.is_empty() {
        &all
    } else {
        &selected
    };
    let incomplete = props.selection.second.is_some_and(|second| {
        let start = second * DISK_BUCKETS_PER_SECOND;
        frame.history()[start..start + DISK_BUCKETS_PER_SECOND]
            .iter()
            .any(Option::is_none)
    }) || frame
        .history()
        .iter()
        .skip_while(|bucket| bucket.is_none())
        .any(Option::is_none);
    let attribution_incomplete = frame.has_incomplete_attribution(props.selection.second);
    let status = match (incomplete, attribution_incomplete) {
        (true, true) => Some(
            props
                .l10n
                .performance_disk_incomplete_samples_and_attribution(),
        ),
        (true, false) => Some(props.l10n.performance_disk_incomplete()),
        (false, true) => Some(props.l10n.performance_disk_incomplete_attribution()),
        (false, false) => None,
    };
    let heading = Grid::new()
        .grid_row(1)
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .margin(Thickness::xy(space::Compact, 0.0))
        .children((
            text(match selected.as_slice() {
                [] => props.l10n.performance_disk_files(),
                [process] => props
                    .l10n
                    .performance_disk_files_for(name(props.l10n, process)),
                _ => props
                    .l10n
                    .performance_disk_files_for_selection(selected.len()),
            })
            .foreground(props.palette.primary_text),
            status
                .map(|status| {
                    View::from(
                        caption(status)
                            .grid_column(1)
                            .foreground(props.palette.secondary_text),
                    )
                })
                .unwrap_or_else(|| Border::new().into()),
        ));

    Grid::new()
        .row_spacing(space::Compact)
        .rows([
            GridLength::Star(1.0),
            GridLength::Auto,
            GridLength::Star(1.0),
        ])
        .children((
            Border::new()
                .mark(PerformanceMark::DiskProcesses)
                .content(processes(props, frame)),
            heading,
            Border::new()
                .grid_row(2)
                .mark(PerformanceMark::DiskFiles)
                .content(files(props, frame, file_sources)),
        ))
}

fn processes(props: &DiskProps<'_>, frame: &Arc<DiskFrame>) -> View {
    // A press on the heatmap belongs to period selection, even as it bubbles through the row.
    let claimed = Rc::new(Cell::new(None));
    let heatmap_press = claimed.clone();
    let claim = Callback::new(move |pointer| heatmap_press.set(Some(press_key(pointer))));
    let mut rows = frame
        .processes
        .iter()
        .filter(|process| process.total.combined() > 0)
        .map(|process| {
            let name = name(props.l10n, process);
            let select = props.action.clone();
            let input_frame = frame.clone();
            let id = process.id;
            let has_file_io = props
                .selection
                .files
                .iter()
                .filter_map(|file| file.find(process))
                .any(|file| {
                    in_period(&file.buckets, props.selection.second, file.total).combined() > 0
                });

            ProcessRow {
                id,
                bytes: in_period(&process.buckets, props.selection.second, process.total),
                history: HeatInput {
                    buckets: process.buckets.clone(),
                    coverage: frame.buckets.clone(),
                    palette: props.palette,
                    second: props.selection.second,
                    name: props.l10n.performance_disk_history_for(name.clone()),
                    select: Some(Callback::new(move |(second, extend)| {
                        select.call(DiskUiAction::Period(
                            input_frame.clone(),
                            id,
                            second,
                            extend,
                        ))
                    })),
                    claim_press: Some(claim.clone()),
                    file_peak: None,
                },
                name,
                has_file_io,
            }
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|row| {
        (
            std::cmp::Reverse(row.has_file_io),
            std::cmp::Reverse(props.sort.bytes(row.bytes)),
            row.id,
        )
    });

    let selected = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| props.selection.processes.contains(&row.id))
        .map(|(i, _)| i..i + 1)
        .collect();
    let action = props.action.clone();
    let select = action.clone();
    let targets: Vec<_> = rows.iter().map(|row| row.id).collect();
    let sort = props.action.clone();
    let palette = props.palette;
    let columns = columns(
        props,
        props.l10n.performance_disk_process(),
        true,
        move |row: &ProcessRow| {
            Grid::new()
                .columns([GridLength::Pixel(8.0), GridLength::Star(1.0)])
                .column_spacing(space::Compact)
                .children((
                    Border::new()
                        .width(7.0)
                        .height(7.0)
                        .corner_radius(radius::Control)
                        .background(process_color(palette, row.id)),
                    text(&row.name)
                        .grid_column(1)
                        .foreground(palette.primary_text)
                        .text_trimming(TextTrimming::CharacterEllipsis),
                ))
                .into()
        },
        |row| row.bytes,
        |row| row.history.clone(),
    );
    let empty = rows.is_empty().then(|| {
        caption(props.l10n.performance_disk_no_traffic())
            .foreground(props.palette.secondary_text)
            .into()
    });
    table(rows, columns)
        .look(Look::standard(props.palette))
        .corner_radius(radius::Card)
        .empty_view(empty)
        .selected_spans(selected)
        .row_indicators()
        .on_row_press(move |(index, event): (usize, PointerEventInfo)| {
            if claimed.take() != Some(press_key(event)) {
                let extend = event.modifiers.contains(InputModifiers::CONTROL);
                select.call(DiskUiAction::Process(targets[index], extend));
            }
        })
        .on_empty_press(Callback::new(move |()| action.call(DiskUiAction::Clear)))
        .sort(
            SortState {
                field_id: Some(match props.sort {
                    DiskSort::Read => Column::Read,
                    DiskSort::Write => Column::Write,
                }),
                descending: true,
            },
            move |column| {
                if matches!(column, Column::Read | Column::Write) {
                    sort.call(DiskUiAction::Sort(if column == Column::Read {
                        DiskSort::Read
                    } else {
                        DiskSort::Write
                    }));
                }
            },
        )
        .build()
}

fn files(props: &DiskProps<'_>, frame: &DiskFrame, selected: &[&DiskProcessUsage]) -> View {
    let files = selected_files(selected);
    let peak = files
        .iter()
        .flat_map(|(_, file)| file.buckets.iter())
        .filter(|(index, _)| *index >= DISK_HISTORY_START)
        .map(|(_, bytes)| bytes.read.max(bytes.write))
        .max()
        .unwrap_or(1)
        .max(1);
    let mut rows = files
        .into_iter()
        .map(|(key, file)| {
            let name = file
                .path
                .as_deref()
                .and_then(|path| path.rsplit(['\\', '/']).next())
                .filter(|name| !name.is_empty())
                .map_or_else(|| props.l10n.performance_disk_unknown_file(), str::to_owned);
            FileRow {
                file: key,
                detail: file.path.clone(),
                bytes: in_period(&file.buckets, props.selection.second, file.total),
                history: HeatInput {
                    buckets: file.buckets.clone(),
                    coverage: frame.buckets.clone(),
                    palette: props.palette,
                    second: props.selection.second,
                    name: props.l10n.performance_disk_history_for(name.clone()),
                    select: None,
                    claim_press: None,
                    file_peak: Some(peak),
                },
                name,
            }
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|row| std::cmp::Reverse(row.bytes.combined()));

    let highlighted = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            props
                .selection
                .files
                .iter()
                .any(|file| file.same_file(&row.file))
        })
        .map(|(i, _)| i..i + 1)
        .collect();
    let action = props.action.clone();
    let select = action.clone();
    let targets: Vec<_> = rows.iter().map(|row| row.file.clone()).collect();
    let palette = props.palette;
    let columns = columns(
        props,
        props.l10n.performance_disk_file(),
        false,
        move |row: &FileRow| {
            let labels = StackPanel::new().children((
                text(&row.name)
                    .foreground(palette.primary_text)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                row.detail
                    .as_deref()
                    .map(|path| {
                        View::from(
                            caption(path)
                                .foreground(palette.secondary_text)
                                .text_trimming(TextTrimming::CharacterEllipsis),
                        )
                    })
                    .unwrap_or_else(|| Border::new().into()),
            ));
            if let Some(path) = row.detail.as_deref() {
                Border::new().content(labels).tooltip(path).into()
            } else {
                labels.into()
            }
        },
        |row| row.bytes,
        |row| row.history.clone(),
    );

    let empty = rows.is_empty().then(|| {
        caption(props.l10n.performance_disk_no_traffic())
            .foreground(props.palette.secondary_text)
            .into()
    });
    table(rows, columns)
        .look(Look::standard(props.palette))
        .corner_radius(radius::Card)
        .empty_view(empty)
        .selected_spans(highlighted)
        .row_indicators()
        .on_row_press(move |(index, event): (usize, PointerEventInfo)| {
            let extend = event.modifiers.contains(InputModifiers::CONTROL);
            select.call(DiskUiAction::File(targets[index].clone(), extend));
        })
        .on_empty_press(Callback::new(move |()| {
            action.call(DiskUiAction::ClearFiles)
        }))
        .build()
}

fn selected_files(processes: &[&DiskProcessUsage]) -> Vec<(DiskFileSelection, DiskFileUsage)> {
    if let [process] = processes {
        return process
            .files
            .iter()
            .filter(|file| file.total.combined() > 0)
            .map(|file| {
                (
                    DiskFileSelection {
                        owner: process.id,
                        id: file.id.clone(),
                    },
                    file.clone(),
                )
            })
            .collect();
    }

    let mut groups = BTreeMap::new();
    for process in processes {
        for file in process
            .files
            .iter()
            .filter(|file| file.total.combined() > 0)
        {
            let key = (file.id.clone(), file.id.is_none().then_some(process.id));
            let entry = groups
                .entry(key)
                .or_insert_with(|| (process.id, file.clone(), BTreeMap::new()));
            for &(at, bytes) in file
                .buckets
                .iter()
                .skip_while(|(at, _)| *at < DISK_HISTORY_START)
            {
                entry
                    .2
                    .entry(at)
                    .or_insert_with(DiskBytes::default)
                    .add(bytes);
            }
        }
    }
    groups
        .into_values()
        .map(|(owner, mut file, buckets)| {
            file.total =
                buckets
                    .values()
                    .copied()
                    .fold(DiskBytes::default(), |mut total, value| {
                        total.add(value);
                        total
                    });
            file.buckets = buckets.into_iter().collect();
            (
                DiskFileSelection {
                    owner,
                    id: file.id.clone(),
                },
                file,
            )
        })
        .collect()
}

fn press_key(event: PointerEventInfo) -> (u32, f64, f64) {
    (event.pointer_id, event.window_x, event.window_y)
}

fn columns<T: 'static>(
    props: &DiskProps<'_>,
    label: String,
    sortable: bool,
    name: impl Fn(&T) -> View + 'static,
    bytes: impl Fn(&T) -> DiskBytes + Copy + 'static,
    heatmap: impl Fn(&T) -> HeatInput + 'static,
) -> Vec<ColumnSpec<T, Column>> {
    let units = props.units;
    let palette = props.palette;
    let metric = |label, id, color| {
        let value = ColumnSpec::new(id, label, 92.0, move |row| {
            let bytes = bytes(row);
            let value = if id == Column::Read {
                bytes.read
            } else {
                bytes.write
            };
            caption(format::bytes(units, value))
                .foreground(color)
                .horizontal_alignment(HorizontalAlignment::Right)
                .into()
        });
        if sortable {
            value.sortable()
        } else {
            value
        }
    };
    vec![
        ColumnSpec::new(Column::Name, label, 190.0, name),
        metric(
            props.l10n.performance_disk_read(),
            Column::Read,
            palette.memory_chart,
        ),
        metric(
            props.l10n.performance_disk_write(),
            Column::Write,
            palette.share_wsl,
        ),
        ColumnSpec::new(
            Column::History,
            props.l10n.performance_disk_io_history(),
            166.0,
            move |row| View::component::<HeatMap>(heatmap(row)),
        )
        .fill()
        .min_width(86.0),
    ]
}
