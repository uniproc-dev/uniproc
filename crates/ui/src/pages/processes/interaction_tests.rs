use super::*;

fn pointer(page: &mut ProcessesPage, right: bool) {
    page.update(ProcessesMsg::Pointer(PointerEventInfo {
        x: 40.0,
        y: 60.0,
        is_left_button_pressed: !right,
        is_right_button_pressed: right,
        ..Default::default()
    }));
}

#[test]
fn only_right_press_opens_the_row_menu_and_priority_keeps_its_target() {
    let mut page = ProcessesPage::new(None);
    let target = MenuTarget::Many;
    page.update(ProcessesMsg::Selection(SelectionSet::single(
        Selection::Process(10),
        vec![10],
    )));

    pointer(&mut page, false);
    page.update(ProcessesMsg::MenuFor(Some(target.clone())));
    assert!(page.menu.is_none());

    pointer(&mut page, true);
    page.update(ProcessesMsg::MenuFor(Some(target.clone())));
    assert_eq!(
        page.menu.as_ref(),
        Some(&OpenMenu::at(40.0, 60.0, target.clone()))
    );

    page.update(ProcessesMsg::MenuPriority);
    let menu = page.menu.as_ref().unwrap();
    assert!(menu.priority);
    assert_eq!(menu.target, target);
    assert_eq!((menu.x, menu.y), (40.0, 60.0));
    page.update(ProcessesMsg::MenuDismiss);
    assert!(page.menu.is_none());
    assert_eq!(page.selection.pids(), [10]);
}

#[test]
fn services_are_only_read_while_a_service_row_menu_is_open() {
    let mut page = ProcessesPage::new(None);
    assert!(!page.needs_services());
    pointer(&mut page, true);
    page.update(ProcessesMsg::MenuFor(Some(MenuTarget::Many)));
    assert!(!page.needs_services());

    pointer(&mut page, true);
    page.update(ProcessesMsg::MenuFor(Some(MenuTarget::Service {
        name: "Audiosrv".into(),
    })));
    assert!(page.needs_services());
    page.update(ProcessesMsg::MenuDismiss);
    assert!(!page.needs_services());
}

#[test]
fn end_task_uses_group_copy_and_disables_exited_selections() {
    let l10n = L10n::default();
    assert_eq!(
        end_task_control(&l10n, None, false, true),
        ("End task".into(), true)
    );
    assert_eq!(
        end_task_control(&l10n, None, false, false),
        ("End task".into(), false)
    );
    assert_eq!(
        end_task_control(&l10n, Some(&[21, 22, 23]), false, false),
        ("End tree tasks".into(), true)
    );
    assert_eq!(
        end_task_control(&l10n, Some(&[]), false, false),
        ("End tree tasks".into(), false)
    );
}
