use amethystate::Store;
use app_contracts::features::process_chart::ProcessChartState;
use guinea::prelude::*;
use guinea_plugin_store::StoreAccess;

use super::actor::ProcessChartActor;
use super::{actor::now_ms, book::Book, settings::ProcessChartSettings};

feature! { pub ProcessChartFeature { exports { ProcessChartState } } }

#[installs]
fn process_chart(app: &mut FeatureBuilder, store: Store) -> anyhow::Result<ProcessChartFeature> {
    let settings = store.try_settings::<ProcessChartSettings>()?;
    let interval = settings.interval_ms().get().clamp(100, 60_000);
    let book = Book::restore(settings.slots().get(), now_ms());
    let seed = ProcessChartState {
        interval_ms: interval,
        persistent: settings.persistent().get(),
        ..Default::default()
    };

    let (state, _) = app
        .state::<ProcessChartState>()
        .seed(seed)
        .driven_by(move |push| ProcessChartActor::new(push, book, settings, interval));

    Ok(ProcessChartFeature(state))
}
