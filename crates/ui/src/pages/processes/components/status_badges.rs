use app_contracts::features::processes::{ProcessRow, ProcessStatus, StatusIcon, StatusIcons};
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Color, FontIcon, HorizontalAlignment, Orientation, StackPanel, TooltipExt,
    VerticalAlignment, View,
};

use crate::l10n::L10n;
use crate::theme::{Palette, size, space};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StatusBadges {
    pub(crate) hung: usize,
    pub(crate) suspended: usize,
    efficiency: usize,
    elevated: usize,
    debugged: usize,
}

impl StatusBadges {
    pub(crate) fn for_process(row: &ProcessRow) -> Self {
        Self {
            hung: row
                .windows
                .iter()
                .flat_map(|windows| windows.iter())
                .filter(|window| window.hung)
                .count(),
            suspended: usize::from(row.details.status == ProcessStatus::Suspended),
            efficiency: usize::from(row.details.efficiency_mode == Some(true)),
            elevated: usize::from(row.details.elevated == Some(true)),
            debugged: usize::from(row.details.debugged == Some(true)),
        }
    }

    pub(crate) fn for_group<'a>(rows: impl Iterator<Item = &'a ProcessRow>) -> Self {
        let mut total = Self::default();

        for row in rows {
            let member = Self::for_process(row);
            total.hung += member.hung;
            total.suspended += member.suspended;
            total.efficiency += member.efficiency;
            total.elevated += member.elevated;
            total.debugged += member.debugged;
        }

        total
    }

    pub(crate) fn window() -> Self {
        Self { hung: 1, ..Self::default() }
    }

    fn count(self, icon: StatusIcon) -> usize {
        match icon {
            StatusIcon::Hung => self.hung,
            StatusIcon::Suspended => self.suspended,
            StatusIcon::Efficiency => self.efficiency,
            StatusIcon::Elevated => self.elevated,
            StatusIcon::Debugged => self.debugged,
        }
    }

    pub(crate) fn view(
        self,
        show: StatusIcons,
        group: bool,
        window: bool,
        l10n: &L10n,
        palette: Palette,
    ) -> Option<View> {
        let icons: Vec<_> = StatusIcon::ALL
            .into_iter()
            .filter(|&icon| show.shows(icon) && self.count(icon) != 0)
            .map(|icon| {
                let label = match icon {
                    StatusIcon::Hung if !window => l10n.processes_badge_hung_windows(self.hung as i64),
                    _ if group => {
                        l10n.processes_badge_group_count(label(icon, l10n), self.count(icon) as i64)
                    }
                    _ => label(icon, l10n),
                };

                badge(icon, label, palette)
            })
            .collect();

        (!icons.is_empty()).then(|| {
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .vertical_alignment(VerticalAlignment::Center)
                .spacing(space::Compact)
                .children(icons)
                .into()
        })
    }
}

pub(crate) fn label(icon: StatusIcon, l10n: &L10n) -> String {
    match icon {
        StatusIcon::Hung => l10n.processes_badge_hung(),
        StatusIcon::Suspended => l10n.processes_badge_suspended(),
        StatusIcon::Efficiency => l10n.processes_badge_efficiency(),
        StatusIcon::Elevated => l10n.processes_badge_elevated(),
        StatusIcon::Debugged => l10n.processes_badge_debugged(),
    }
}

fn badge(icon: StatusIcon, label: String, palette: Palette) -> View {
    let glyph = match icon {
        StatusIcon::Hung => "\u{e7ba}",
        StatusIcon::Suspended => "\u{e769}",
        StatusIcon::Efficiency => "\u{e8be}",
        StatusIcon::Elevated => "\u{ea18}",
        StatusIcon::Debugged => "\u{ebe8}",
    };

    Border::new()
        .mark(icon)
        .automation_name(label.clone())
        .width(size::Icon)
        .height(20.0)
        .background(Color::transparent())
        .content(
            FontIcon::new()
                .glyph(glyph)
                .font_size(size::Icon)
                .width(size::Icon)
                .height(size::Icon)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .foreground(if icon == StatusIcon::Hung {
                    palette.caution
                } else {
                    palette.secondary_text
                }),
        )
        .tooltip(label)
        .into()
}
