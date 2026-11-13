use std::time::Duration;

use guinea_widgets::chart::{
    Chart, ChartGrid, Interpolation, LineChartOptions, LineStroke, Live, LiveFps, Series,
};
use guinea_widgets::color::{hex, hex_alpha};
use windows_reactor::{
    App, Border, Component, ComponentContext, ComponentTimer, Grid, GridLength, StackPanel,
    TextBlock, View, ViewContext,
};

struct Compare {
    charts: [Chart; 2],
    timer: Option<ComponentTimer>,
    tick: u64,
}

impl Compare {
    fn publish(&self) {
        let total: Vec<_> = (0..61)
            .map(|index| {
                let t = self.tick + index;
                (
                    t * 1000,
                    40.0 + (t as f32 * 0.47).sin() * 28.0 + (t as f32 * 1.7).sin() * 8.0,
                )
            })
            .collect();
        for chart in &self.charts {
            chart.publish(
                vec![
                    Series {
                        color: hex(0x60a5fa),
                        interpolation: Interpolation::Monotone,
                        fill: Some(hex_alpha(0x60a5fa, 36)),
                        points: total.clone(),
                    },
                    Series {
                        color: hex(0x60a5fa),
                        interpolation: Interpolation::Monotone,
                        fill: None,
                        points: total.iter().map(|&(t, v)| (t, v * 0.3)).collect(),
                    },
                ],
                LineChartOptions {
                    background: None,
                    border: None,
                    grid: Some(ChartGrid {
                        every_t: Some(5000),
                        at_v: vec![25.0, 50.0, 75.0],
                        color: hex_alpha(0xffffff, 24),
                    }),
                    x_window: Some(60000),
                    y_range: Some((0.0, 100.0)),
                    live: Some(Live {
                        per_second: 1000.0,
                        lag: 1000,
                    }),
                    corner_radius: Some(4.0),
                },
            );
        }
    }
}

impl Component for Compare {
    type Input = ();
    type Message = ();
    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let charts = std::array::from_fn(|index| {
            let chart = Chart::default();
            chart.set_smooth_live(true);
            chart.set_live_fps(if index == 0 {
                LiveFps::Fps30
            } else {
                LiveFps::Fps60
            });
            chart.set_series_stroke(1, LineStroke::Dash);
            chart
        });
        let result = Self {
            charts,
            timer: Some(cx.set_timeout(Duration::from_secs(1), ())),
            tick: 0,
        };
        result.publish();
        result
    }
    fn update(&mut self, _: (), cx: &ComponentContext<Self>) {
        self.tick += 1;
        self.publish();
        self.timer = Some(cx.set_timeout(Duration::from_secs(1), ()));
    }
    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        let columns: Vec<View> = self
            .charts
            .iter()
            .enumerate()
            .map(|(index, chart)| {
                StackPanel::new()
                    .grid_column(index as i32)
                    .spacing(8.0)
                    .children((
                        TextBlock::new().text(if index == 0 { "30 FPS" } else { "60 FPS" }),
                        TextBlock::new().text("% Utilization · Total + Kernel · Demo data"),
                        Border::new().height(240.0).content(chart.view(|_| {})),
                        Grid::new()
                            .columns([GridLength::Star(1.0), GridLength::Auto])
                            .children((
                                TextBlock::new().text("60 seconds"),
                                TextBlock::new().grid_column(1).text("0"),
                            )),
                    ))
                    .into()
            })
            .collect();
        cx.window_frame(
            "Live charts — 30 / 60 FPS",
            Border::new()
                .width(1000.0)
                .padding(windows_reactor::Thickness::uniform(16.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Star(1.0); 2])
                        .column_spacing(16.0)
                        .children(columns),
                ),
        )
    }
}

fn main() {
    App::run_component::<Compare>(()).unwrap();
}
