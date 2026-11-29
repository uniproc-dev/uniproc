use amethystate::Store;
use app_contracts::features::processes::{ProcessCategory, ProcessColumn, ProcessView, StatusIcon};
use domain::features::processes::settings::ProcessesSettings as Stored;
use guinea::Mark;
use guinea::app::Harness;
use guinea_plugin_store::{StoreAccess, StoreConfig, StorePlugin};
use ui::pages::processes::{ProcessesSettingsMsg, ProcessesSettingsPage, SectionId, Step};

#[path = "../src/pages/processes/table_settings.rs"]
mod table_settings;
use table_settings::open_settings;

fn stored(store: &Store) -> Stored {
    store.try_settings::<Stored>().expect("open test settings")
}

fn all_sections() -> Vec<SectionId> {
    std::iter::once(SectionId::Pinned)
        .chain(ProcessCategory::ORDER.map(SectionId::Category))
        .collect()
}

fn settings_page(h: &mut Harness) -> (Store, ProcessesSettingsPage) {
    let store = h
        .app(|app| {
            let StorePlugin(store, _) = app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
            Ok(store)
        })
        .unwrap();
    let page = ProcessesSettingsPage::new(Some(open_settings(&store).unwrap()));
    (store, page)
}

#[guinea::test(iterations = 4)]
fn an_executable_pin_keeps_its_path_through_remount_and_is_removed_by_unpin(h: &mut Harness) {
    use app_contracts::features::processes::PinnedProcess;
    use ui::pages::processes::{ProcessesMsg, ProcessesPage};

    let (store, _) = settings_page(h);
    let mut overview = ProcessesPage::new(Some(open_settings(&store).unwrap()));
    let pin = PinnedProcess {
        exe_path: r"C:\Process Fixtures\notepad.exe".into(),
        ..Default::default()
    };
    overview.update(ProcessesMsg::TogglePin("notepad.exe".into(), pin.clone()));
    assert_eq!(
        stored(&store).grouping().pins().get("notepad.exe"),
        Some(pin.clone())
    );
    drop(overview);

    let mut reopened = ProcessesPage::new(Some(open_settings(&store).unwrap()));
    reopened.update(ProcessesMsg::TogglePin("notepad.exe".into(), pin));
    assert!(
        stored(&store)
            .grouping()
            .pins()
            .get("notepad.exe")
            .is_none()
    );
}

#[guinea::test(iterations = 4)]
fn changing_status_icons_keeps_independent_choices(h: &mut Harness) {
    let (store, mut page) = settings_page(h);
    let settings = stored(&store);
    let grouping = settings.grouping();
    let choices = grouping.status_icons();
    assert!(choices.get().shows(StatusIcon::Efficiency));

    page.update(ProcessesSettingsMsg::ShowStatusIcon(
        StatusIcon::Efficiency,
        false,
    ));
    page.update(ProcessesSettingsMsg::ShowStatusIcon(
        StatusIcon::Elevated,
        true,
    ));

    let choices = choices.get();
    assert!(!choices.shows(StatusIcon::Efficiency));
    assert!(choices.shows(StatusIcon::Elevated));
    assert!(choices.shows(StatusIcon::Hung));
}

#[guinea::test(iterations = 4)]
fn column_updates_save_order_and_visibility_until_reset(h: &mut Harness) {
    use ProcessColumn::{Cpu, Memory, Pid};

    let (store, mut page) = settings_page(h);
    let settings = stored(&store);
    let columns = settings.columns();
    let visible = |column: ProcessColumn| columns.configs().get(column.id()).unwrap().visible;
    assert!(!visible(Pid));
    assert!(visible(Cpu));

    page.update(ProcessesSettingsMsg::MoveColumn(Cpu, Step::Down));
    assert_eq!(columns.order().get(Memory.id()), Some(3));
    assert_eq!(columns.order().get(Cpu.id()), Some(4));
    page.update(ProcessesSettingsMsg::ShowColumn(Pid, true));
    assert!(visible(Pid));
    page.update(ProcessesSettingsMsg::ShowColumn(Pid, false));
    assert!(!visible(Pid));
    page.update(ProcessesSettingsMsg::ShowColumn(Pid, true));

    page.update(ProcessesSettingsMsg::ResetColumns);
    assert_eq!(columns.order().get(Cpu.id()), None);
    assert_eq!(columns.order().get(Memory.id()), None);
    assert!(!visible(Pid));
}

#[guinea::test(iterations = 4)]
fn moves_cannot_displace_name_or_pass_the_end(h: &mut Harness) {
    use ProcessColumn::*;

    let (store, mut page) = settings_page(h);
    let columns = stored(&store).columns().order().clone();
    for (column, step) in [
        (Name, Step::Up),
        (Name, Step::Down),
        (Pid, Step::Up),
        (Isolation, Step::Down),
    ] {
        page.update(ProcessesSettingsMsg::MoveColumn(column, step));
        assert_eq!(columns.entries().count(), 0);
    }
    page.update(ProcessesSettingsMsg::MoveColumn(Pid, Step::Down));
    assert_eq!(columns.get(Name.id()), Some(0));
    assert_eq!(columns.get(ProcessName.id()), Some(1));
    assert_eq!(columns.get(Pid.id()), Some(2));
}

#[guinea::test(iterations = 4)]
fn section_updates_save_order_until_reset(h: &mut Harness) {
    let (store, mut page) = settings_page(h);
    let settings = stored(&store);
    let grouping = settings.grouping();
    let ranks = grouping.section_order();
    let service = SectionId::Category(ProcessCategory::WindowsService);
    let background = SectionId::Category(ProcessCategory::BackgroundMicrosoft);
    let default = all_sections();
    let service_rank = default
        .iter()
        .position(|section| *section == service)
        .unwrap();
    assert_eq!(default[service_rank - 1], background);
    assert_eq!(ranks.get(service.name()), None);

    page.update(ProcessesSettingsMsg::MoveSection(service, Step::Up));
    assert_eq!(ranks.get(service.name()), Some((service_rank - 1) as u32));
    assert_eq!(ranks.get(background.name()), Some(service_rank as u32));

    page.update(ProcessesSettingsMsg::ResetSections);
    assert_eq!(ranks.get(service.name()), None);
    assert_eq!(ranks.get(background.name()), None);
}

#[guinea::test(iterations = 4)]
fn memory_uses_values_by_default_and_saves_the_percent_choice(h: &mut Harness) {
    let (store, mut page) = settings_page(h);
    let settings = stored(&store);
    assert!(!settings.columns().memory_as_percent().get());

    page.update(ProcessesSettingsMsg::MemoryAsPercent(true));

    assert!(settings.columns().memory_as_percent().get());
}

#[guinea::test(iterations = 4)]
fn view_mode_and_category_grouping_are_saved_independently(h: &mut Harness) {
    let (store, mut page) = settings_page(h);
    let grouping = stored(&store).grouping();
    assert_eq!(grouping.view_mode().get(), ProcessView::Apps);
    assert!(grouping.by_type().get());

    page.update(ProcessesSettingsMsg::ViewMode(ProcessView::List));
    assert_eq!(grouping.view_mode().get(), ProcessView::List);
    assert!(grouping.by_type().get());
    page.update(ProcessesSettingsMsg::GroupByType(false));
    assert_eq!(grouping.view_mode().get(), ProcessView::List);
    assert!(!grouping.by_type().get());

    let mut reopened = ProcessesSettingsPage::new(Some(open_settings(&store).unwrap()));
    reopened.update(ProcessesSettingsMsg::ViewMode(ProcessView::Tree));
    assert_eq!(grouping.view_mode().get(), ProcessView::Tree);
    assert!(!grouping.by_type().get());
    reopened.update(ProcessesSettingsMsg::GroupByType(true));
    assert_eq!(grouping.view_mode().get(), ProcessView::Tree);
    assert!(grouping.by_type().get());
    reopened.update(ProcessesSettingsMsg::ViewMode(ProcessView::Apps));
    assert_eq!(grouping.view_mode().get(), ProcessView::Apps);
    assert!(grouping.by_type().get());
}
