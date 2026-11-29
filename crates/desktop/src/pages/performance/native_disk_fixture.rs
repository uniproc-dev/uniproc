use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::performance::disk::{
    DISK_HISTORY_START, DISK_PLOT_BUCKETS, DiskAvailability, DiskBytes, DiskFileId, DiskFileUsage,
    DiskFrame, DiskProcessId, DiskProcessUsage,
};
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, UpdateCx, Window, layout};
use guinea_widgets::chart::Chart;
use ui::l10n::L10n;
use ui::pages::performance::{DiskProps, DiskSelection, DiskSort, DiskUiAction, disk_view};
use ui::theme::Palette;
use windows_reactor::{Border, ColorScheme, View};

use super::record_action;

pub(super) fn window() -> Window {
    Window::of::<DiskRows>()
        .title("Uniproc Performance Disk fixture")
        .client_size(1100.0, 850.0)
}

struct DiskRows {
    chart: Rc<Chart>,
    operations_chart: Chart,
    frame: Arc<DiskFrame>,
    selection: DiskSelection,
}

#[layout]
impl Layout for DiskRows {
    type Message = DiskUiAction;

    fn install(_: &Install) -> anyhow::Result<Self> {
        let bytes = DiskBytes {
            read: 8192,
            write: 1024,
        };
        let id = DiskProcessId {
            pid: Some(12),
            started: None,
        };
        let path: Arc<str> = r"C:\fixture\disk-fixture.bin".into();
        let at = DISK_HISTORY_START + 570;
        let mut buckets = vec![Some(DiskBytes::default()); DISK_PLOT_BUCKETS];
        buckets[at] = Some(bytes);
        let frame = DiskFrame {
            device: 0,
            end_at: 1_000_000_000,
            buckets: buckets.into(),
            operations: Arc::default(),
            incomplete_attribution: Arc::default(),
            processes: Arc::new([DiskProcessUsage {
                id,
                name: Some("disk-fixture.exe".into()),
                total: bytes,
                buckets: Arc::new([(at, bytes)]),
                files: Arc::new([DiskFileUsage {
                    id: Some(DiskFileId(path.clone())),
                    path: Some(path),
                    total: bytes,
                    buckets: Arc::new([(at, bytes)]),
                }]),
            }]),
        };
        Ok(Self {
            chart: Rc::default(),
            operations_chart: Chart::default(),
            frame: Arc::new(frame),
            selection: DiskSelection::default(),
        })
    }

    fn update(&mut self, action: DiskUiAction, _: &mut UpdateCx<'_, Self>) {
        match action {
            DiskUiAction::Process(process, extend) => {
                record_action(format_args!("disk\tprocess\t{:?}\t{extend}", process.pid));
                self.selection.select_process(process, extend);
            }
            DiskUiAction::File(file, extend) => {
                record_action(format_args!(
                    "disk\tfile\t{:?}\t{}\t{extend}",
                    file.owner.pid,
                    file.id.as_ref().map_or("", |id| id.0.as_ref())
                ));
                self.selection.select_file(file, extend);
            }
            DiskUiAction::Period(..) => record_action(format_args!("disk\tperiod")),
            DiskUiAction::Clear => record_action(format_args!("disk\tclear")),
            DiskUiAction::ClearFiles => record_action(format_args!("disk\tclear-files")),
            DiskUiAction::Sort(_) => record_action(format_args!("disk\tsort")),
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        disk_view(DiskProps {
            disk: None,
            frame: Some(&self.frame),
            availability: DiskAvailability::Available,
            chart: &self.chart,
            operations_chart: &self.operations_chart,
            processes: true,
            selection: &self.selection,
            sort: DiskSort::default(),
            action: cx.on(|action| action),
            live_rates: Border::new().into(),
            units: Default::default(),
            cadence_ms: 1_500,
            palette: Palette::of(ColorScheme::Dark),
            l10n: &L10n::default(),
        })
    }
}
