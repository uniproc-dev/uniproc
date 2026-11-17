use app_contracts::features::activity::ActivityState;
use guinea::winui::{Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::activity::{ActivityGroupsMsg, ActivityGroupsPage};
use ui::theme::{Palette, scheme_context};
use windows_reactor::{Callback, View};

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
        let forward = cx.on(|message: ActivityGroupsMsg| message);
        let nav = cx.navigate::<ActivityRoute>();
        let back = Callback::new(move |()| {
            let _ = nav.to(ActivityRoute::Overview);
        });

        self.0
            .view(&state, &dispatch, &l10n, palette, forward, back)
    }
}

#[cfg(test)]
mod tests {
    use app_contracts::features::activity::{Clock, Group, Hide, Hue, NewGroup, Pick};
    use domain::features::activity::settings::{remembered_groups, ActivitySettings};
    use domain::features::activity::{ActivityDeps, ActivityFeature};
    use guinea::app::Harness;
    use guinea::winui::harness::{Mounted, PropertyId, PropertyValue};
    use guinea_plugin_store::StoreAccess;
    use ui::pages::activity::ActivityGroupsMark;
    use windows_reactor::Thickness;

    use super::*;
    use crate::routes::Route;

    fn start(h: &mut Harness) -> amethystate::Store {
        let store = crate::test_support::install_with(h, crate::platform::PlatformDeps {
            activity: ActivityDeps {
                now: || 0,
                clock: |_| Clock::default(),
            },
            ..Default::default()
        });
        h.app(|app| app.install::<ActivityFeature>()).unwrap();
        store
    }

    fn mount(h: &Harness) -> Mounted<'_, ActivityGroups> {
        let mut page = Mounted::mount_at(
            h.child(),
            (),
            Route::Activity(ActivityRoute::Groups),
        )
        .unwrap();
        page.settle();
        page
    }

    fn stored(store: &amethystate::Store) -> ActivitySettings {
        store.try_settings::<ActivitySettings>().expect("open test settings")
    }

    fn groups(h: &Harness) -> Vec<Group> {
        h.state::<ActivityState>().groups.clone()
    }

    fn click(page: &mut Mounted<'_, ActivityGroups>, mark: ActivityGroupsMark) {
        assert!(page.find(mark).is_some(), "no {mark:?} in {:#?}", page.tree());
        page.click(mark).settle();
        page.settle();
    }

    fn expand(page: &mut Mounted<'_, ActivityGroups>, group: &str) {
        page.send(ActivityGroupsMsg::Expand(group.to_string(), true));
        page.settle();
    }

    #[guinea::test(iterations = 4)]
    fn the_built_in_group_is_shown_as_built_in_and_cannot_be_renamed_or_deleted(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        expand(&mut page, Group::WINDOWS_BACKGROUND);

        assert!(page.find(ActivityGroupsMark::Group).is_some(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::BuiltIn).is_some(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::Shown).is_some(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::Rule).is_some(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::Name).is_none(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::Delete).is_none(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::Up).is_none(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::Down).is_none(), "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 4)]
    fn what_a_group_holds_takes_the_whole_width_of_its_card(h: &mut Harness) {
        start(h);
        let h = &*h;
        let page = mount(h);
        let card = page.find(ActivityGroupsMark::Group);
        assert!(card.is_some(), "{:#?}", page.tree());

        let alignment = page.property(card.unwrap(), PropertyId::HorizontalContentAlignment).cloned();

        assert_eq!(
            alignment,
            Some(PropertyValue::Enum {
                kind: "HorizontalAlignment",
                variant: "Stretch"
            })
        );
    }

    #[guinea::test(iterations = 4)]
    fn the_lines_between_what_a_group_holds_run_from_edge_to_edge_of_its_card(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        expand(&mut page, Group::WINDOWS_BACKGROUND);
        let rows = page.find(ActivityGroupsMark::Rows);
        assert!(rows.is_some(), "{:#?}", page.tree());

        let margin = page.property(rows.unwrap(), PropertyId::Margin).cloned();

        let winui_content_padding = 16.0;
        assert_eq!(
            margin,
            Some(PropertyValue::Thickness(Thickness::uniform(-winui_content_padding)))
        );
    }

    fn name_new(page: &mut Mounted<'_, ActivityGroups>, name: &str) {
        page.send(ActivityGroupsMsg::Naming(name.to_string()));
        page.settle();
    }

    fn can_add(page: &Mounted<'_, ActivityGroups>) -> bool {
        let add = page.find(ActivityGroupsMark::Add).expect("an add button");
        page.property(add, PropertyId::IsEnabled) != Some(&PropertyValue::Bool(false))
    }

    #[guinea::test(iterations = 4)]
    fn a_group_named_here_is_added_last_empty_and_kept(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);

        name_new(&mut page, "  Build  ");
        click(&mut page, ActivityGroupsMark::Add);

        let added = groups(h).last().cloned().expect("a group");
        assert_eq!((added.name.as_str(), added.rules.len(), added.shown), ("Build", 0, true));
        assert_ne!(added.hue, groups(h)[0].hue);
        assert_eq!(remembered_groups(&stored(&store)).last().map(|group| group.name.clone()), Some("Build".to_string()));
        assert_eq!(
            page.property(page.find(ActivityGroupsMark::NewName).unwrap(), PropertyId::Text).cloned(),
            Some(PropertyValue::String("".into())),
            "the box is emptied for the next one"
        );
    }

    #[guinea::test(iterations = 4)]
    fn a_group_needs_a_name_to_be_added(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        assert!(!can_add(&page), "{:#?}", page.tree());

        name_new(&mut page, "   ");
        assert!(!can_add(&page), "{:#?}", page.tree());

        name_new(&mut page, "Build");
        assert!(can_add(&page), "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 4)]
    fn a_group_switched_off_here_is_off_on_the_page_and_next_run(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);

        click(&mut page, ActivityGroupsMark::Shown);

        assert!(!groups(h)[0].shown, "{:#?}", groups(h));
        assert!(!remembered_groups(&stored(&store))[0].shown);
    }

    #[guinea::test(iterations = 4)]
    fn a_group_is_moved_recoloured_emptied_and_deleted_from_its_card(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let tool = Pick::Exe("tool.exe".into());
        h.act::<ActivityState>(NewGroup(tool)).settle();
        let mut page = mount(h);
        let id = groups(h)[1].id.clone();
        assert_ne!(groups(h)[1].hue, Hue::Teal);
        expand(&mut page, &id);
        assert!(page.find(ActivityGroupsMark::Name).is_some(), "{:#?}", page.tree());

        click(&mut page, ActivityGroupsMark::Up);
        assert_eq!(groups(h)[0].id, id);

        fn first_control(node: &guinea::winui::harness::Node, mark: ActivityGroupsMark) -> Option<guinea::winui::harness::NodeId> {
            if node.id.as_deref() == Some(guinea::Mark::name(&mark)) { Some(node.at) }
            else { node.children.iter().find_map(|child| first_control(child, mark)) }
        }
        let colour = first_control(&page.tree(), ActivityGroupsMark::Colour).expect("the first group has colour choices");
        page.at(colour).click_here().settle();
        page.settle();
        assert_eq!(groups(h)[0].hue, Hue::Teal);

        let rule = first_control(&page.tree(), ActivityGroupsMark::Rule).expect("the first group has a rule");
        page.at(rule).click_here().settle();
        page.settle();
        assert!(groups(h)[0].rules.is_empty(), "{:#?}", groups(h));
        assert_eq!(groups(h)[1], Group::windows_background());

        click(&mut page, ActivityGroupsMark::Down);
        assert_eq!(groups(h)[1].id, id);

        click(&mut page, ActivityGroupsMark::Delete);
        assert_eq!(groups(h), [Group::windows_background()]);
        assert_eq!(remembered_groups(&stored(&store)), [Group::windows_background()]);
    }

    #[guinea::test(iterations = 4)]
    fn what_is_hidden_is_listed_here_and_shown_again_from_here(h: &mut Harness) {
        start(h);
        let h = &*h;
        h.act::<ActivityState>(Hide(Pick::Exe("conhost.exe".into()))).settle();
        let mut page = mount(h);
        assert!(page.find(ActivityGroupsMark::Hidden).is_some(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::NothingHidden).is_none(), "{:#?}", page.tree());

        click(&mut page, ActivityGroupsMark::ShowAgain);

        assert!(h.state::<ActivityState>().filter.hidden.is_empty());
        assert!(page.find(ActivityGroupsMark::Hidden).is_none(), "{:#?}", page.tree());
        assert!(page.find(ActivityGroupsMark::NothingHidden).is_some(), "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 4)]
    fn the_breadcrumb_leads_back_to_activity(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        page.click(ActivityGroupsMark::Back).settle();

        assert_eq!(page.navigator::<Route>().current(), Some(Route::Activity(ActivityRoute::Overview)));
    }
}
