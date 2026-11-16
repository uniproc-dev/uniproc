use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tracing::{Subscriber, span::Id};
use tracing_subscriber::{Layer, layer::Context, prelude::*, registry::LookupSpan};

#[derive(Clone, Default)]
pub struct Measurements(Arc<Mutex<BTreeMap<&'static str, Vec<f64>>>>);

impl PartialEq for Measurements {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

struct Timing(Option<Instant>);

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Measurements {
    fn on_new_span(&self, _: &tracing::span::Attributes<'_>, id: &Id, cx: Context<'_, S>) {
        cx.span(id).unwrap().extensions_mut().insert(Timing(None));
    }

    fn on_enter(&self, id: &Id, cx: Context<'_, S>) {
        cx.span(id)
            .unwrap()
            .extensions_mut()
            .get_mut::<Timing>()
            .unwrap()
            .0 = Some(Instant::now());
    }

    fn on_exit(&self, id: &Id, cx: Context<'_, S>) {
        let span = cx.span(id).unwrap();
        let started = span
            .extensions_mut()
            .get_mut::<Timing>()
            .unwrap()
            .0
            .take()
            .unwrap();
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        self.0
            .lock()
            .unwrap()
            .entry(span.name())
            .or_default()
            .push(ms);
    }
}

impl Measurements {
    pub fn install() -> Self {
        let samples = Self::default();

        if std::env::var("UNIPROC_PROFILE_SPANS").is_ok_and(|value| value == "1") {
            tracing_subscriber::registry()
                .with(
                    samples
                        .clone()
                        .with_filter(tracing_subscriber::filter::filter_fn(|metadata| {
                            metadata.name().starts_with("processes_probe.")
                        })),
                )
                .init();
        }
        samples
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }

    pub fn report(&self, case: &str) -> String {
        let samples = std::mem::take(&mut *self.0.lock().unwrap());
        let mut output = String::new();

        for (name, mut values) in samples {
            values.sort_by(f64::total_cmp);
            output.push_str(&format!(
                "{case},{name},{},{:.6},{:.6},{:.6}\n",
                values.len(),
                values.iter().sum::<f64>(),
                values[values.len() / 2],
                values[(values.len() * 95 / 100).min(values.len() - 1)]
            ));
        }
        output
    }
}
