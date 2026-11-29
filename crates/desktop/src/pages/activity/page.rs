use app_contracts::features::activity::ActivityState;
use app_contracts::features::window::WindowPresentationState;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::activity::{ActivityPage, ActivityPageMsg};
use ui::theme::{Palette, scheme_context};
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Callback, View};

use crate::routes::ActivityRoute;

#[derive(Default)]
pub struct Activity(ActivityPage, RetainedView);

#[page]
impl Page for Activity {
    type Message = ActivityPageMsg;

    fn update(&mut self, message: ActivityPageMsg, cx: &mut UpdateCx<'_, Self>) {
        let (_, dispatch) = cx.read::<ActivityState>();
        self.0.update(message, &dispatch);
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let forward = cx.forward();
        let menu = forward.clone();
        let selection = forward.clone();

        crate::table_events::watch(
            cx,
            Some(Callback::new(move |()| {
                menu.call(ActivityPageMsg::MenuDismiss)
            })),
            Some(Callback::new(move |()| {
                selection.call(ActivityPageMsg::Deselect)
            })),
        );

        let presented = cx.read::<WindowPresentationState>().0.presented;
        self.0.set_active(presented);

        self.1.view(presented, || {
            let (state, dispatch) = cx.read::<ActivityState>();
            let nav = cx.navigate::<ActivityRoute>();
            let manage = nav.to_callback(ActivityRoute::Groups);

            self.0
                .view(&state, &dispatch, &l10n, palette, forward, manage)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;
    use std::time::Duration;

    use app_contracts::features::activity::{
        ActivityRow, Clock, DeleteGroup, DropRule, Filter, Group, Hide, Hover, Hue, MoveGroup,
        NewGroup, Only, Pick, PutInGroup, RecolorGroup, RenameGroup, ShowCame, ShowGroup,
        ShowOther, ShowSeries, ShowSpan, ShowWent, Span,
    };
    use app_contracts::features::agents::{
        ProcessCame, ProcessEvent, ProcessInstance, WindowsProcessEvents,
    };
    use domain::features::activity::settings::{
        ActivitySettings, remember, remembered, remembered_groups,
    };
    use domain::features::activity::{ActivityDeps, ActivityFeature};
    use guinea::app::{Harness, Segment};
    use guinea::prelude::Load;
    use guinea_plugin_store::StoreAccess;

    use super::*;

    const SECOND: u64 = 10_000_000;
    const HOUR: u64 = 3600 * SECOND;
    const BASE: u64 = 1000 * HOUR;

    fn utc(at: u64) -> Clock {
        let seconds = at / SECOND;
        Clock {
            hour: (seconds / 3600 % 24) as u8,
            minute: (seconds / 60 % 60) as u8,
            second: (seconds % 60) as u8,
        }
    }

    fn start(h: &mut Harness) -> amethystate::Store {
        start_at(h, || BASE + HOUR - SECOND)
    }

    fn start_at(h: &mut Harness, now: fn() -> u64) -> amethystate::Store {
        let store = crate::test_support::install_with(
            h,
            crate::platform::PlatformDeps {
                activity: ActivityDeps { now, clock: utc },
                ..Default::default()
            },
        );
        h.app(|app| app.install::<ActivityFeature>()).unwrap();
        store
    }

    thread_local! {
        static DRAWN: Cell<usize> = const { Cell::new(0) };
    }

    fn counted_now() -> u64 {
        DRAWN.with(|drawn| drawn.set(drawn.get() + 1));
        BASE + HOUR - SECOND
    }

    fn watch(h: &Harness) -> Segment<'_> {
        let area = h.child();
        area.install::<domain::features::activity::ActivityWatchFeature>(&())
            .unwrap();
        h.settled();
        area
    }

    fn id(pid: u32) -> ProcessInstance {
        ProcessInstance { pid, sequence: 7 }
    }

    fn came(pid: u32, minute: u64) -> ProcessEvent {
        ProcessEvent::Came(ProcessCame {
            instance: id(pid),
            parent: id(1),
            at: BASE + minute * 60 * SECOND,
            image_path: r"C:\Tools\tool.exe".into(),
            command_line: "tool.exe --check".into(),
            ..Default::default()
        })
    }

    fn tell(h: &Harness, events: Vec<ProcessEvent>) {
        h.publish(WindowsProcessEvents {
            events: Arc::from(events),
            ..WindowsProcessEvents::default()
        })
        .settle();
    }

    fn listed_now(h: &Harness) -> usize {
        match &h.state::<ActivityState>().view {
            Load::Ready(view) => view.rows.len(),
            _ => 0,
        }
    }

    #[guinea::test(iterations = 4)]
    fn hidden_activity_records_without_projecting_and_catches_up_on_restore(h: &mut Harness) {
        use app_contracts::features::window::SetWindowPresented;

        start_at(h, counted_now);
        let _area = watch(h);
        tell(h, vec![came(20, 10)]);
        h.advance(Duration::from_secs(1));
        assert_eq!(listed_now(h), 1);

        h.act::<WindowPresentationState>(SetWindowPresented(false))
            .settle();
        DRAWN.set(0);
        tell(h, vec![came(21, 11), came(22, 12)]);
        h.advance(Duration::from_secs(6));
        assert_eq!(DRAWN.get(), 0);
        assert_eq!(listed_now(h), 1);

        h.act::<WindowPresentationState>(SetWindowPresented(true))
            .settle();
        assert_eq!(listed_now(h), 3);
    }

    #[test]
    fn activity_keeps_the_last_declaration_until_presented_again() {
        use windows_reactor::TextBlock;

        let page = Activity::default();
        let before: View = TextBlock::new().text("before").into();
        let after: View = TextBlock::new().text("after").into();
        assert_eq!(page.1.view(true, || before.clone()), before);
        assert_eq!(
            page.1.view(false, || panic!("built Activity while hidden")),
            before
        );
        assert_eq!(page.1.view(true, || after.clone()), after);
    }

    #[guinea::test(iterations = 4)]
    fn the_log_keeps_everything_while_the_page_is_closed_and_shows_it_all_when_it_opens(
        h: &mut Harness,
    ) {
        start(h);
        let h = &*h;
        tell(h, vec![came(20, 10), came(21, 11)]);
        h.advance(Duration::from_secs(6));
        assert_eq!(listed_now(h), 0, "no view is built for a closed page");

        let _area = watch(h);

        assert_eq!(listed_now(h), 2, "{:#?}", h.state::<ActivityState>().view);
    }

    #[guinea::test(iterations = 8)]
    fn what_is_heard_and_asked_while_a_view_is_being_built_is_in_the_view_after_it(
        h: &mut Harness,
    ) {
        start(h);
        let h = &*h;
        let _area = watch(h);

        h.publish(WindowsProcessEvents {
            events: Arc::from(vec![came(20, 10)]),
            ..WindowsProcessEvents::default()
        });
        h.act::<ActivityState>(ShowCame(false));
        h.publish(WindowsProcessEvents {
            events: Arc::from(vec![came(21, 11)]),
            ..WindowsProcessEvents::default()
        });
        h.act::<ActivityState>(Hover(Some(id(20))));
        h.act::<ActivityState>(ShowCame(true));
        h.settled();

        let state = h.state::<ActivityState>();
        assert!(state.filter.came, "{:#?}", state.filter);
        assert_eq!(listed_now(h), 2, "{:#?}", state.view);
        assert_eq!(state.hovered.as_ref().map(ActivityRow::key), Some(id(20)));
    }

    #[guinea::test(iterations = 4)]
    fn a_flood_of_batches_is_projected_at_most_twice_within_a_second(h: &mut Harness) {
        start_at(h, counted_now);
        let _area = watch(h);
        DRAWN.set(0);

        for pid in 100..140 {
            tell(h, vec![came(pid, 10)]);
        }
        h.advance(Duration::from_secs(1));

        assert!(DRAWN.get() <= 2, "projected {} times", DRAWN.get());
        assert_eq!(listed_now(h), 40);
    }

    fn came_from(pid: u32, parent: u32, path: &str, minute: u64) -> ProcessEvent {
        ProcessEvent::Came(ProcessCame {
            instance: id(pid),
            parent: id(parent),
            at: BASE + minute * 60 * SECOND,
            image_path: path.into(),
            command_line: path.into(),
            ..Default::default()
        })
    }

    fn stored(store: &amethystate::Store) -> ActivitySettings {
        store
            .try_settings::<ActivitySettings>()
            .expect("open test settings")
    }

    #[guinea::test(iterations = 4)]
    fn the_chosen_span_and_hidden_filters_are_persisted(h: &mut Harness) {
        let store = start(h);
        let hidden = Pick::Exe("other.exe".into());
        h.act::<ActivityState>(ShowSpan(Span::Day)).settle();
        h.act::<ActivityState>(Hide(hidden.clone())).settle();
        h.act::<ActivityState>(ShowWent(false)).settle();

        let state = h.state::<ActivityState>();
        assert_eq!(state.span, Span::Day);
        assert!(!state.filter.went);
        assert_eq!(state.filter.hidden, [hidden]);
        assert_eq!(
            remembered(&stored(&store)),
            (Span::Day, state.filter.clone())
        );
    }

    #[guinea::test(iterations = 4)]
    fn the_page_starts_with_what_was_chosen_last_run(h: &mut Harness) {
        let store = crate::test_support::install_with(
            h,
            crate::platform::PlatformDeps {
                activity: ActivityDeps {
                    now: || BASE + HOUR - SECOND,
                    clock: utc,
                },
                ..Default::default()
            },
        );
        let chosen = Filter {
            went: false,
            hidden: vec![Pick::Folder(r"c:\other".into())],
            ..Filter::default()
        };
        remember(&stored(&store), Span::Quarter, &chosen).unwrap();

        h.app(|app| app.install::<ActivityFeature>()).unwrap();

        let state = h.state::<ActivityState>();
        assert_eq!((state.span, &state.filter), (Span::Quarter, &chosen));
    }

    const TASKHOST: &str = r"C:\Windows\System32\taskhostw.exe";

    fn painted(h: &Harness) -> Vec<(String, Option<Hue>)> {
        let state = h.state::<ActivityState>();
        let Load::Ready(view) = &state.view else {
            return Vec::new();
        };
        let mut rows: Vec<(String, Option<Hue>)> = view
            .rows
            .iter()
            .map(|row| match row {
                ActivityRow::Came(came) => (came.name.to_string(), came.hue),
                other => (format!("{other:?}"), other.hue()),
            })
            .collect();
        rows.sort();
        rows
    }

    fn act(h: &Harness, action: impl Sized + 'static) {
        h.act::<ActivityState>(action).settle();
        h.advance(Duration::from_secs(1));
    }

    #[guinea::test(iterations = 4)]
    fn repeats_share_one_row_until_grouping_is_off(h: &mut Harness) {
        const GIT: &str = r"C:\Program Files\Git\cmd\git.exe";
        start(h);
        let _area = watch(h);
        tell(
            h,
            vec![
                came_from(4, 1, r"C:\Tools\launcher.exe", 5),
                came_from(20, 4, GIT, 10),
                came_from(21, 4, GIT, 20),
                came_from(22, 4, GIT, 30),
            ],
        );
        h.advance(Duration::from_secs(1));

        let state = h.state::<ActivityState>();
        let Load::Ready(view) = &state.view else {
            panic!("no Activity view");
        };
        assert_eq!(view.rows.len(), 2);
        let series = view
            .rows
            .iter()
            .find_map(|row| match row {
                ActivityRow::Series(series) => Some(series),
                _ => None,
            })
            .expect("one series");
        assert_eq!(series.names, [("git.exe".into(), 3)]);
        assert!(series.picks.contains(&Pick::Under("launcher.exe".into())));

        act(h, ShowSeries(false));
        let state = h.state::<ActivityState>();
        let Load::Ready(view) = &state.view else {
            panic!("no Activity view after disabling grouping");
        };
        assert_eq!(view.rows.len(), 4);
        assert!(
            view.rows
                .iter()
                .all(|row| matches!(row, ActivityRow::Came(_)))
        );
    }

    #[guinea::test(iterations = 4)]
    fn only_keeps_the_program_then_hiding_it_clears_the_pick(h: &mut Harness) {
        start(h);
        let _area = watch_tool_and_taskhost(h);
        let taskhost = Pick::Exe("taskhostw.exe".into());

        act(h, Only(Some(taskhost.clone())));
        assert_eq!(painted(h), [("taskhostw.exe".into(), Some(Hue::Teal))]);
        assert_eq!(
            h.state::<ActivityState>().filter.only,
            Some(taskhost.clone())
        );

        act(h, Hide(taskhost.clone()));
        assert_eq!(painted(h), [("tool.exe".into(), None)]);
        let state = h.state::<ActivityState>();
        assert_eq!(state.filter.hidden, [taskhost]);
        assert_eq!(state.filter.only, None);
    }

    fn watch_tool_and_taskhost(h: &Harness) -> Segment<'_> {
        let area = watch(h);
        act(h, ShowSeries(false));
        tell(h, vec![came(20, 10), came_from(21, 1, TASKHOST, 20)]);
        h.advance(Duration::from_secs(1));
        area
    }

    #[guinea::test(iterations = 4)]
    fn the_windows_background_group_is_there_from_the_start_and_paints_taskhostw(h: &mut Harness) {
        start(h);
        let h = &*h;
        let _area = watch_tool_and_taskhost(h);

        assert_eq!(
            h.state::<ActivityState>().groups,
            [Group::windows_background()]
        );
        assert_eq!(
            painted(h),
            [
                ("taskhostw.exe".into(), Some(Hue::Teal)),
                ("tool.exe".into(), None)
            ]
        );
    }

    #[guinea::test(iterations = 4)]
    fn a_group_switched_off_leaves_the_page_and_stays_off_for_the_next_run(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let _area = watch_tool_and_taskhost(h);

        act(
            h,
            ShowGroup {
                group: Group::WINDOWS_BACKGROUND.into(),
                shown: false,
            },
        );

        assert_eq!(painted(h), [("tool.exe".into(), None)]);
        assert!(!remembered_groups(&stored(&store))[0].shown);
    }

    #[guinea::test(iterations = 4)]
    fn the_rest_switched_off_leaves_only_grouped_processes_and_is_remembered(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let _area = watch_tool_and_taskhost(h);

        act(h, ShowOther(false));

        assert_eq!(painted(h), [("taskhostw.exe".into(), Some(Hue::Teal))]);
        assert!(!remembered(&stored(&store)).1.other);
    }

    #[guinea::test(iterations = 4)]
    fn a_program_put_in_a_new_group_leaves_the_group_it_was_in(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let _area = watch_tool_and_taskhost(h);
        let tool = Pick::Exe("tool.exe".into());

        act(
            h,
            PutInGroup {
                group: Group::WINDOWS_BACKGROUND.into(),
                rule: tool.clone(),
            },
        );
        assert_eq!(painted(h)[1], ("tool.exe".into(), Some(Hue::Teal)));

        act(h, NewGroup(tool.clone()));

        let groups = h.state::<ActivityState>().groups.clone();
        assert_eq!(groups.len(), 2, "{groups:#?}");
        let new = &groups[1];
        assert_eq!(
            (new.name.as_str(), &new.rules[..]),
            ("tool.exe", std::slice::from_ref(&tool))
        );
        assert_ne!(new.hue, Hue::Teal);
        assert!(!groups[0].rules.contains(&tool), "{groups:#?}");
        assert_eq!(painted(h)[1], ("tool.exe".into(), Some(new.hue)));
        assert_eq!(remembered_groups(&stored(&store)), groups);
    }

    #[guinea::test(iterations = 4)]
    fn a_group_is_renamed_recoloured_moved_emptied_and_deleted_but_the_built_in_one_stays(
        h: &mut Harness,
    ) {
        let store = start(h);
        let h = &*h;
        let _area = watch_tool_and_taskhost(h);
        let tool = Pick::Exe("tool.exe".into());
        act(h, NewGroup(tool.clone()));
        let groups = h.state::<ActivityState>().groups.clone();
        assert_eq!(groups.len(), 2, "{groups:#?}");
        let id = groups[1].id.clone();

        act(
            h,
            RenameGroup {
                group: id.clone(),
                name: "Dev tooling".into(),
            },
        );
        act(
            h,
            RecolorGroup {
                group: id.clone(),
                hue: Hue::Coral,
            },
        );
        act(
            h,
            MoveGroup {
                group: id.clone(),
                up: true,
            },
        );
        let groups = h.state::<ActivityState>().groups.clone();
        assert_eq!(
            (
                groups[0].id.as_str(),
                groups[0].name.as_str(),
                groups[0].hue
            ),
            (id.as_str(), "Dev tooling", Hue::Coral)
        );

        act(
            h,
            RecolorGroup {
                group: id.clone(),
                hue: Hue::Teal,
            },
        );
        assert_eq!(h.state::<ActivityState>().groups[0].hue, Hue::Teal);

        act(
            h,
            DropRule {
                group: id.clone(),
                rule: tool,
            },
        );
        assert!(h.state::<ActivityState>().groups[0].rules.is_empty());
        assert_eq!(
            h.state::<ActivityState>().groups[1],
            Group::windows_background()
        );

        act(
            h,
            MoveGroup {
                group: id.clone(),
                up: false,
            },
        );
        assert_eq!(h.state::<ActivityState>().groups[1].id, id);

        act(h, DeleteGroup(Group::WINDOWS_BACKGROUND.into()));
        act(h, DeleteGroup(id));
        assert_eq!(
            h.state::<ActivityState>().groups,
            [Group::windows_background()]
        );
        assert_eq!(
            remembered_groups(&stored(&store)),
            [Group::windows_background()]
        );
    }

    #[guinea::test(iterations = 4)]
    fn a_group_is_not_renamed_to_nothing(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let _area = watch_tool_and_taskhost(h);
        act(h, NewGroup(Pick::Exe("tool.exe".into())));
        let id = h.state::<ActivityState>().groups[1].id.clone();

        act(
            h,
            RenameGroup {
                group: id.clone(),
                name: "  ".into(),
            },
        );

        let groups = h.state::<ActivityState>().groups.clone();
        assert_eq!(
            (groups[1].id.as_str(), groups[1].name.as_str()),
            (id.as_str(), "tool.exe")
        );
        assert_eq!(remembered_groups(&stored(&store)), groups);
    }
}
