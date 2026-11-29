#[path = "support/processes_fixture.rs"]
mod fixture;
#[path = "support/processes_profile.rs"]
mod profile;

use app_contracts::features::settings::Units;
use guinea::prelude::{Dispatch, Load};
use guinea_plugin_l10n::Localization;
use std::time::Instant;
use ui::l10n::L10n;
use ui::pages::processes::ProcessesPage;
use ui::theme::Palette;
use windows_reactor::Grid;
use windows_reactor::View;
use windows_reactor::{Callback, ColorScheme};

fn main() {
    let samples = profile::Measurements::install();
    let count = std::env::args()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(400);
    let group_size = std::env::var("UNIPROC_PROFILE_GROUP_SIZE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1);
    let l10n = L10n::for_tag("en").unwrap();
    let palette = Palette::of(ColorScheme::Dark);
    let dispatch = Dispatch::nowhere();
    let forward = Callback::new(|_| {});
    let settings = Callback::new(|()| {});
    let services = Default::default();
    let mut report = String::from("case,span,calls,total_ms,median_ms,p95_ms\n");

    for case in ["same_snapshot", "new_equal_snapshot", "metrics_and_rank"] {
        let page = ProcessesPage::new(None);
        let mut state = fixture::state(fixture::rows(count, group_size, 0));
        let draw = |state: &_| -> View {
            let table = page.view(
                state,
                &dispatch,
                &l10n,
                palette,
                forward.clone(),
                settings.clone(),
                Units::default(),
                &services,
                &dispatch,
                false,
                &Default::default(),
            );

            Grid::new()
                .children((
                    table,
                    ui::widgets::action_failure::action_failure(None, &l10n, || {}),
                ))
                .into()
        };

        for _ in 0..5 {
            drop(draw(&state));
        }

        samples.clear();
        let mut build = Vec::new();
        let mut destruction = Vec::new();

        for tick in 1..=50 {
            match case {
                "new_equal_snapshot" => state.rows = Load::Ready(state.rows().to_vec().into()),
                "metrics_and_rank" => {
                    state.rows = Load::Ready(fixture::rows(count, group_size, tick))
                }
                _ => {}
            }

            let started = Instant::now();
            let view = draw(&state);
            build.push(started.elapsed().as_secs_f64() * 1000.0);
            let started = Instant::now();

            drop(view);
            destruction.push(started.elapsed().as_secs_f64() * 1000.0);
        }

        let tag = format!("{case}-{count}-group{group_size}");
        report.push_str(&samples.report(&tag));

        for (name, mut values) in [("build", build), ("drop", destruction)] {
            values.sort_by(f64::total_cmp);
            report.push_str(&format!(
                "{tag},{name},50,{:.6},{:.6},{:.6}\n",
                values.iter().sum::<f64>(),
                values[25],
                values[47]
            ));
        }
    }
    print!("{report}");

    if let Ok(path) = std::env::var("UNIPROC_PROFILE_REPORT") {
        std::fs::write(path, report).unwrap();
    }
}
