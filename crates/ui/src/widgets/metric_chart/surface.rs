use std::cell::RefCell;
use std::rc::Rc;

use guinea_widgets::chart::Chart;
use windows_reactor::{
    Component, ComponentContext, CompositionHostEvent, ElementObservation, ElementRef, Grid, View,
    ViewContext,
};

use super::ChartGradient;

#[derive(Clone)]
struct PlotInput {
    chart: Rc<Chart>,
    fill: Option<ChartGradient>,
    content: View,
}

impl PartialEq for PlotInput {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.chart, &other.chart)
            && self.fill == other.fill
            && self.content == other.content
    }
}

impl PlotInput {
    fn apply_gradient(&self) {
        if let Some(fill) = self.fill {
            self.chart.set_series_fill_gradient(0, Some(fill.stops()));
            self.chart.set_series_fill_gradient_axis(0, None);
            self.chart.set_series_stroke_gradient_with_axis(
                0,
                Some(([(0.0, 0.0), (0.0, 1.0)], fill.stroke_stops())),
            );
        }
    }
}

struct PlotSurface {
    host: ElementRef<Grid>,
    stroke: Rc<RefCell<(Rc<Chart>, f32)>>,
    fill: Option<ChartGradient>,
    _observation: ElementObservation,
}

impl PlotSurface {
    const STROKE_PIXELS: f32 = 2.0;
}

impl Component for PlotSurface {
    type Input = PlotInput;
    type Message = ();

    fn create(input: &PlotInput, _: &ComponentContext<Self>) -> Self {
        let host = ElementRef::<Grid>::new();
        let stroke = Rc::new(RefCell::new((input.chart.clone(), 1.0)));
        input
            .chart
            .set_series_stroke_width(0, Some(Self::STROKE_PIXELS));
        input.apply_gradient();

        let observation = host.observe_composition_host({
            let stroke = stroke.clone();

            move |event| {
                let reading = match event {
                    CompositionHostEvent::Ready { scale, .. }
                    | CompositionHostEvent::Metrics { scale, .. } => scale as f32,
                };

                let (chart, scale) = &mut *stroke.borrow_mut();
                if reading.is_finite() && reading > 0.0 && *scale != reading {
                    *scale = reading;
                    chart.set_series_stroke_width(0, Some(Self::STROKE_PIXELS / reading));
                }
            }
        });

        Self {
            host,
            stroke,
            fill: input.fill,
            _observation: observation,
        }
    }

    fn input_changed(&mut self, input: &PlotInput, _: &ComponentContext<Self>) {
        let (chart, scale) = &mut *self.stroke.borrow_mut();
        let chart_changed = !Rc::ptr_eq(chart, &input.chart);
        if chart_changed {
            input
                .chart
                .set_series_stroke_width(0, Some(Self::STROKE_PIXELS / *scale));
            *chart = input.chart.clone();
        }

        if chart_changed || self.fill != input.fill {
            input.apply_gradient();
            self.fill = input.fill;
        }
    }

    fn update(&mut self, _: (), _: &ComponentContext<Self>) {}

    fn view(&self, input: &PlotInput, _: &mut ViewContext<Self>) -> View {
        Grid::new()
            .element_ref(&self.host)
            .children((input.content.clone(),))
            .into()
    }
}

pub(crate) fn plot_surface(chart: &Rc<Chart>, content: View, fill: Option<ChartGradient>) -> View {
    View::component::<PlotSurface>(PlotInput {
        chart: chart.clone(),
        fill,
        content,
    })
}
