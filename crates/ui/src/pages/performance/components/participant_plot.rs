use app_contracts::features::performance::{OTHER_PROCESSES_LAYER, UNATTRIBUTED_LAYER};
use guinea_widgets::chart::{BandInterpolation, Chart, ChartBand, Interpolation, Series};
use windows_reactor::{Callback, Color, View};

use crate::theme::{Palette, color_f, opacity};

pub(super) fn layer_color(palette: Palette, index: usize, id: u64) -> Color {
    match id {
        OTHER_PROCESSES_LAYER => palette.tertiary_text,
        UNATTRIBUTED_LAYER => palette.secondary_text,
        _ => palette.hues[index % palette.hues.len()],
    }
}

pub(super) fn render_layers<'a>(
    chart: &Chart,
    layers: impl Iterator<Item = (u64, &'a [(u64, f32, f32)])> + Clone,
    palette: Palette,
    hovered: Option<u64>,
    update_fills: bool,
) -> Vec<Series> {
    if update_fills {
        let bands = layers
            .clone()
            .enumerate()
            .map(|(index, (id, points))| {
                let mut color = color_f(layer_color(palette, index, id));
                color.a = f32::from(opacity::ChartFill) / 255.0;

                ChartBand {
                    id,
                    points: points.to_vec(),
                    color,
                }
            })
            .collect();
        chart.set_band_interpolation(BandInterpolation::Monotone);
        chart.set_bands(bands, None);
    }

    chart.set_highlighted_band(hovered);
    layers
        .enumerate()
        .map(|(index, (id, points))| {
            let mut color = color_f(layer_color(palette, index, id));
            if hovered.is_some_and(|hovered| hovered != id) {
                color.a *= 0.25;
            }

            Series {
                color,
                fill: None,
                interpolation: Interpolation::Monotone,
                points: points.iter().map(|&(at, _, upper)| (at, upper)).collect(),
            }
        })
        .collect()
}

pub(super) fn band_view(chart: &Chart, hover: Callback<Option<u64>>) -> View {
    chart.set_x_selection_enabled(false);
    chart.view_with_bands(|_| {}, |_| {}, move |id| hover.call(id))
}
