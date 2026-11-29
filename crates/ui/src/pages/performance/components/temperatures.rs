use app_contracts::features::performance::Resource;

use super::super::resource::ResourceProps;

pub(in crate::pages::performance) fn current_temperature(
    props: &ResourceProps<'_>,
    resource: Resource,
) -> Option<f64> {
    props.state.sample.as_ref()?.temperature(resource)
}
