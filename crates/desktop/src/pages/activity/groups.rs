use app_contracts::features::activity::ActivityState;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::activity::{ActivityGroupsMsg, ActivityGroupsPage};
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

use crate::routes::ActivityRoute;

#[derive(Default)]
pub struct ActivityGroups(ActivityGroupsPage);

#[page]
impl Page for ActivityGroups {
    type Message = ActivityGroupsMsg;

    fn update(&mut self, message: ActivityGroupsMsg, _cx: &mut UpdateCx<'_, Self>) {
        self.0.update(message);
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let (state, dispatch) = cx.read::<ActivityState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let forward = cx.forward();
        let nav = cx.navigate::<ActivityRoute>();
        let back = nav.to_callback(ActivityRoute::Overview);

        self.0
            .view(&state, &dispatch, &l10n, palette, forward, back)
    }
}

#[cfg(test)]
mod tests {
    use app_contracts::features::activity::{
        AddGroup, Clock, Group, Hide, Pick, ShowGroup, Unhide,
    };
    use domain::features::activity::settings::{ActivitySettings, remembered_groups};
    use domain::features::activity::{ActivityDeps, ActivityFeature};
    use guinea::app::Harness;
    use guinea_plugin_store::StoreAccess;

    use super::*;

    fn start(h: &mut Harness) -> amethystate::Store {
        let store = crate::test_support::install_with(
            h,
            crate::platform::PlatformDeps {
                activity: ActivityDeps {
                    now: || 0,
                    clock: |_| Clock::default(),
                },
                ..Default::default()
            },
        );
        h.app(|app| app.install::<ActivityFeature>()).unwrap();
        store
    }

    fn stored(store: &amethystate::Store) -> ActivitySettings {
        store
            .try_settings::<ActivitySettings>()
            .expect("open test settings")
    }

    fn groups(h: &Harness) -> Vec<Group> {
        h.state::<ActivityState>().groups.clone()
    }

    #[guinea::test(iterations = 4)]
    fn adding_a_group_trims_its_name_appends_it_and_persists_it(h: &mut Harness) {
        let store = start(h);
        h.act::<ActivityState>(AddGroup("   ".into())).settle();
        assert_eq!(groups(h), [Group::windows_background()]);

        h.act::<ActivityState>(AddGroup("  Build  ".into()))
            .settle();
        let groups = groups(h);
        assert_eq!(groups.len(), 2);
        let added = &groups[1];
        assert_eq!(
            (added.name.as_str(), added.rules.len(), added.shown),
            ("Build", 0, true)
        );
        assert_ne!(added.hue, groups[0].hue);
        assert_eq!(remembered_groups(&stored(&store)), groups);
    }

    #[guinea::test(iterations = 4)]
    fn switching_the_built_in_group_off_persists_it(h: &mut Harness) {
        let store = start(h);
        h.act::<ActivityState>(ShowGroup {
            group: Group::WINDOWS_BACKGROUND.into(),
            shown: false,
        })
        .settle();

        assert!(!groups(h)[0].shown);
        assert!(!remembered_groups(&stored(&store))[0].shown);
    }

    #[guinea::test(iterations = 4)]
    fn showing_a_hidden_program_again_removes_its_filter(h: &mut Harness) {
        start(h);
        let program = Pick::Exe("conhost.exe".into());
        h.act::<ActivityState>(Hide(program.clone())).settle();
        assert_eq!(h.state::<ActivityState>().filter.hidden, [program.clone()]);

        h.act::<ActivityState>(Unhide(program)).settle();
        assert!(h.state::<ActivityState>().filter.hidden.is_empty());
    }
}
