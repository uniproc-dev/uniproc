mod plot;
pub(super) use plot::mini_plot;
mod tables;

use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::performance::disk::*;
use app_contracts::features::settings::ByteUnits;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Callback, FontWeight, Grid, GridLength, HorizontalAlignment, TextTrimming, Thickness,
    VerticalAlignment, View,
};

use super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, space};
use crate::widgets::text::{body_medium, body_strong, caption, text, title};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskFileSelection {
    pub owner: DiskProcessId,
    pub id: Option<DiskFileId>,
}

impl DiskFileSelection {
    pub fn same_file(&self, file: &Self) -> bool {
        self.id == file.id && (self.id.is_some() || self.owner == file.owner)
    }

    pub fn find<'a>(&self, process: &'a DiskProcessUsage) -> Option<&'a DiskFileUsage> {
        if self.id.is_none() && self.owner != process.id {
            return None;
        }
        process.files.iter().find(|file| file.id == self.id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskSelection {
    pub processes: BTreeSet<DiskProcessId>,
    pub files: Vec<DiskFileSelection>,
    pub second: Option<usize>,
}

impl DiskSelection {
    pub fn select_process(&mut self, id: DiskProcessId, extend: bool) {
        if extend {
            if !self.processes.remove(&id) {
                self.processes.insert(id);
            }
        } else {
            let was_only = self.processes.len() == 1 && self.processes.contains(&id);
            self.processes.clear();
            if !was_only {
                self.processes.insert(id);
            }
        }
    }

    pub fn select_file(&mut self, file: DiskFileSelection, extend: bool) {
        let index = self
            .files
            .iter()
            .position(|selected| selected.same_file(&file));
        if extend {
            if let Some(index) = index {
                self.files.remove(index);
            } else {
                self.files.push(file);
            }
        } else {
            let was_only = self.files.len() == 1 && index.is_some();
            self.files.clear();
            if !was_only {
                self.files.push(file);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiskSort {
    Read,
    #[default]
    Write,
}

impl DiskSort {
    fn bytes(self, value: DiskBytes) -> u64 {
        match self {
            Self::Read => value.read,
            Self::Write => value.write,
        }
    }
}

#[derive(Clone, Debug)]
pub enum DiskUiAction {
    Process(DiskProcessId, bool),
    File(DiskFileSelection, bool),
    Period(Arc<DiskFrame>, DiskProcessId, usize, bool),
    Clear,
    ClearFiles,
    Sort(DiskSort),
}

pub struct DiskProps<'a> {
    pub disk: Option<&'a DiskDevice>,
    pub frame: Option<&'a Arc<DiskFrame>>,
    pub availability: DiskAvailability,
    pub chart: &'a Rc<Chart>,
    pub operations_chart: &'a Chart,
    pub processes: bool,
    pub selection: &'a DiskSelection,
    pub sort: DiskSort,
    pub action: Callback<DiskUiAction>,
    pub live_rates: View,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub palette: Palette,
    pub l10n: &'a L10n,
}

const PROCESS_PLOT_HEIGHT: f64 = 144.0;
const OPERATIONS_PLOT_HEIGHT: f64 = 80.0;

pub(super) fn disk_label(l10n: &L10n, disk: Option<&DiskDevice>) -> String {
    let Some(disk) = disk else {
        return l10n.performance_disk();
    };
    let mut letters = BTreeSet::new();
    for mount in disk.volumes.iter() {
        let mount = mount.trim_end_matches(['\\', '/']).as_bytes();
        if let [letter, b':'] = mount
            && letter.is_ascii_alphabetic()
        {
            letters.insert(format!("{}:", char::from(letter.to_ascii_uppercase())));
        }
    }
    if letters.is_empty() {
        l10n.performance_disk_number(disk.number)
    } else {
        l10n.performance_disk_with_volumes(
            disk.number,
            letters.into_iter().collect::<Vec<_>>().join(", "),
        )
    }
}

fn title_row(props: &DiskProps<'_>) -> Grid {
    let name = props
        .disk
        .map(|disk| disk.name.as_ref())
        .unwrap_or_default();
    Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .column_spacing(space::Control)
        .children((
            title(disk_label(props.l10n, props.disk)).foreground(props.palette.primary_text),
            text(name)
                .grid_column(1)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Center)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .foreground(props.palette.secondary_text),
        ))
}

fn rate_for(frame: &DiskFrame, second: usize) -> Option<DiskBytes> {
    let from = second * DISK_BUCKETS_PER_SECOND;
    frame.history()[from..from + DISK_BUCKETS_PER_SECOND]
        .iter()
        .try_fold(DiskBytes::default(), |mut total, value| {
            total.add((*value)?);
            Some(total)
        })
}

pub fn disk_rate_values(
    speed: Option<DiskBytes>,
    units: ByteUnits,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let label = |bytes: Option<u64>| {
        bytes.map_or_else(
            || l10n.performance_unavailable(),
            |bytes| format::bytes_per_second(units, bytes),
        )
    };
    let widest_read = l10n.performance_disk_read_rate(format::bytes_per_second(units, u64::MAX));

    Grid::new()
        .columns([GridLength::Auto, GridLength::Auto])
        .column_spacing(space::Control)
        .children((
            Grid::new().children((
                body_medium(widest_read)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .opacity(0.0),
                body_medium(l10n.performance_disk_read_rate(label(speed.map(|rate| rate.read))))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(palette.memory_chart),
            )),
            body_medium(l10n.performance_disk_write_rate(label(speed.map(|rate| rate.write))))
                .font_weight(FontWeight::SEMI_BOLD)
                .grid_column(1)
                .foreground(palette.share_wsl),
        ))
        .into()
}

fn rates(props: &DiskProps<'_>, frame: &DiskFrame, ceiling: u64) -> Grid {
    let second = props.processes.then_some(props.selection.second).flatten();
    let readout = match second {
        Some(second) => disk_rate_values(
            rate_for(frame, second),
            props.units,
            props.l10n,
            props.palette,
        ),
        None => props.live_rates.clone(),
    };
    let axis_maximum = format::bytes_per_second(
        props.units,
        ceiling.saturating_mul(DISK_BUCKETS_PER_SECOND as u64),
    );

    Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
        .column_spacing(space::Control)
        .children((
            readout,
            caption(
                second
                    .map(|i| period_label(props.l10n, i))
                    .unwrap_or_default(),
            )
            .grid_column(1)
            .vertical_alignment(VerticalAlignment::Center)
            .text_trimming(TextTrimming::CharacterEllipsis)
            .foreground(props.palette.secondary_text),
            body_strong(axis_maximum)
                .grid_column(2)
                .vertical_alignment(VerticalAlignment::Center)
                .foreground(props.palette.secondary_text),
        ))
}

fn plot_view(props: &DiskProps<'_>, frame: &DiskFrame, ceiling: u64) -> View {
    Grid::new()
        .mark(PerformanceMark::DiskHistory)
        .children((plot::main_chart(props, frame, ceiling),))
        .into()
}

fn timeline(props: &DiskProps<'_>) -> Grid {
    Grid::new()
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .children((
            caption(props.l10n.performance_history_start())
                .foreground(props.palette.secondary_text),
            caption(props.l10n.performance_history_end())
                .grid_column(1)
                .foreground(props.palette.secondary_text),
        ))
}

fn operations(props: &DiskProps<'_>, frame: &DiskFrame) -> View {
    let ceiling = plot::operations_ceiling(frame);
    let axis_label = ceiling
        .map(|peak| {
            props
                .l10n
                .performance_disk_iops_axis(peak.saturating_mul(DISK_BUCKETS_PER_SECOND as u64))
        })
        .unwrap_or_default();
    let chart = match ceiling {
        Some(peak) => plot::operations_chart(props, frame, peak),
        None => text(props.l10n.performance_disk_iops_unavailable())
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .foreground(props.palette.secondary_text)
            .into(),
    };

    Grid::new()
        .grid_row(4)
        .rows([
            GridLength::Auto,
            GridLength::Pixel(OPERATIONS_PLOT_HEIGHT),
            GridLength::Auto,
        ])
        .row_spacing(space::Compact)
        .children((
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    caption(props.l10n.performance_disk_iops())
                        .foreground(props.palette.secondary_text),
                    caption(axis_label)
                        .grid_column(1)
                        .foreground(props.palette.secondary_text),
                )),
            Border::new()
                .grid_row(1)
                .mark(PerformanceMark::DiskOperations)
                .automation_name(props.l10n.performance_disk_iops())
                .content(chart),
            timeline(props).grid_row(2),
        ))
        .into()
}

pub fn disk_view(props: DiskProps<'_>) -> View {
    let Some(frame) = props.frame else {
        let label = match props.availability {
            DiskAvailability::Unavailable => props.l10n.performance_disk_unavailable(),
            _ => props.l10n.performance_disk_waiting(),
        };
        return Grid::new()
            .rows([GridLength::Auto, GridLength::Star(1.0)])
            .children((
                title_row(&props),
                text(label)
                    .grid_row(1)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center)
                    .foreground(props.palette.secondary_text),
            ))
            .into();
    };

    let (plot_height, lower_height, lower) = if props.processes {
        let tables = Border::new()
            .mark(crate::widgets::selection::SelectionMark::Keeper)
            .grid_row(4)
            .content(tables::view(&props, frame));
        (
            GridLength::Pixel(PROCESS_PLOT_HEIGHT),
            GridLength::Star(1.0),
            tables.into(),
        )
    } else {
        (
            GridLength::Star(1.0),
            GridLength::Auto,
            operations(&props, frame),
        )
    };
    let ceiling = plot::ceiling(frame);
    Grid::new()
        .row_spacing(space::Compact)
        .margin(Thickness::xy(space::Compact, 0.0))
        .rows([
            GridLength::Auto,
            GridLength::Auto,
            plot_height,
            GridLength::Auto,
            lower_height,
        ])
        .children((
            title_row(&props),
            rates(&props, frame, ceiling).grid_row(1),
            Border::new()
                .grid_row(2)
                .mark(crate::widgets::selection::SelectionMark::Keeper)
                .content(plot_view(&props, frame, ceiling)),
            timeline(&props).grid_row(3),
            lower,
        ))
        .into()
}

fn period_label(l10n: &L10n, second: usize) -> String {
    let older = DISK_HISTORY_SECONDS.saturating_sub(second);
    l10n.performance_disk_period(older, older.saturating_sub(1))
}

fn name(l10n: &L10n, process: &DiskProcessUsage) -> String {
    match (process.name.as_deref(), process.id.pid) {
        (Some(name), _) => name.to_owned(),
        (None, Some(pid)) => l10n.performance_disk_pid(pid),
        (None, None) => l10n.performance_disk_unattributed(),
    }
}

fn in_period(buckets: &[(usize, DiskBytes)], window: Option<usize>, total: DiskBytes) -> DiskBytes {
    let Some(second) = window else {
        return total;
    };
    let from = DISK_HISTORY_START + second * DISK_BUCKETS_PER_SECOND;
    let to = from + DISK_BUCKETS_PER_SECOND;
    let mut total = DiskBytes::default();
    for &(_, bytes) in buckets
        .iter()
        .skip_while(|(index, _)| *index < from)
        .take_while(|(index, _)| *index < to)
    {
        total.add(bytes);
    }
    total
}
