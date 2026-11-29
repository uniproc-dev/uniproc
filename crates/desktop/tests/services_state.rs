use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use app_contracts::features::agents::{
    ActionFailure, ActionOutcome, WindowsAction, WindowsActionRequest, WindowsReport,
    WindowsReportMessage, WindowsServiceState, WindowsServiceStats,
};
use app_contracts::features::services::{
    Command, FileProperties, Select, ServiceActionKind, ServiceColumn, ServicesState, Sort,
};
use app_contracts::features::window::{PressedAway, SetWindowPresented, WindowPresentationState};
use domain::features::agents::actions::{self, ActsOnWindows, WindowsTransport};
use domain::features::agents::providers::windows::{SERVICE_DISPLAY_NAME, SERVICE_NAME};
use domain::features::services::settings::ServicesSettings;
use domain::features::services::{ServicesDeps, ServicesFeature};
use domain::features::window_presentation::{
    ApplicationPresentationPlugin, WindowPresentationFeature, WindowPresentationSource,
};
use domain::platform::shell::ShellRequest;
use futures::channel::oneshot;
use guinea::Mark;
use guinea::app::Harness;
use guinea_plugin_store::{StoreAccess, StoreConfig, StorePlugin};
use ui::pages::services::{
    ServicesMsg, ServicesPage, ServicesSettingsMaps, ServicesSettingsMsg, ServicesSettingsPage,
};
use ui::widgets::table::Resized;

#[derive(Default)]
struct PendingServiceActions(Mutex<Vec<(WindowsAction, oneshot::Sender<u32>)>>);

impl ActsOnWindows for PendingServiceActions {
    fn act(&self, action: WindowsAction) -> futures::future::BoxFuture<'static, u32> {
        let (send, recv) = oneshot::channel();
        self.0.lock().unwrap().push((action, send));
        Box::pin(async move { recv.await.unwrap_or(u32::MAX) })
    }
}

fn report(h: &Harness, services: Vec<WindowsServiceStats>) {
    h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
        services: services.into(),
        ..Default::default()
    })))
    .settle();
}

#[guinea::test(iterations = 4)]
fn hidden_services_accept_a_report_and_keep_the_selection(h: &mut Harness) {
    h.plugin::<ApplicationPresentationPlugin>(()).unwrap();
    h.install::<WindowPresentationFeature>(&WindowPresentationSource::Manual)
        .unwrap();
    h.install::<ServicesFeature>(&ServicesDeps::default())
        .unwrap();
    let sample = |display_name: &str| {
        vec![WindowsServiceStats {
            name: "sample".into(),
            display_name: display_name.into(),
            ..Default::default()
        }]
    };
    report(h, sample("Before"));
    h.act::<ServicesState>(Select("sample".into())).settle();
    h.act::<WindowPresentationState>(SetWindowPresented(false))
        .settle();
    assert!(!h.state::<WindowPresentationState>().presented);
    report(h, sample("After"));
    assert_eq!(
        h.state::<ServicesState>().rows()[0].display_name.as_ref(),
        "After"
    );
    assert_eq!(
        h.state::<ServicesState>().selected.as_deref(),
        Some("sample")
    );

    h.act::<WindowPresentationState>(SetWindowPresented(true))
        .settle();
    assert!(h.state::<WindowPresentationState>().presented);
    assert_eq!(
        h.state::<ServicesState>().selected.as_deref(),
        Some("sample")
    );
    h.publish(PressedAway).settle();
    assert!(h.state::<ServicesState>().selected.is_none());
}

#[guinea::test(iterations = 4, exclusive = "service-properties")]
fn file_properties_use_the_configured_executable_without_queuing_a_command(h: &mut Harness) {
    static OPENED: AtomicU32 = AtomicU32::new(0);
    OPENED.store(0, Ordering::SeqCst);
    h.install::<ServicesFeature>(&ServicesDeps {
        shell: |request| {
            assert_eq!(
                request,
                ShellRequest::FileProperties(r"C:\Service Fixtures\host.exe".into())
            );
            OPENED.fetch_add(1, Ordering::SeqCst);
        },
        launch: |_| panic!("file properties launched a tool"),
    })
    .unwrap();
    report(
        h,
        vec![WindowsServiceStats {
            name: "sample".into(),
            display_name: "Sample".into(),
            image_path: r#""C:\Service Fixtures\host.exe" --service"#.into(),
            state: WindowsServiceState::Stopped,
            ..Default::default()
        }],
    );
    h.act::<ServicesState>(FileProperties("sample".into()))
        .settle();
    assert_eq!(OPENED.load(Ordering::SeqCst), 1);
    assert!(h.state::<ServicesState>().operations.is_empty());
}

#[guinea::test(iterations = 4)]
fn sorting_selects_the_column_and_resets_then_reverses_direction(h: &mut Harness) {
    h.install::<ServicesFeature>(&ServicesDeps::default())
        .unwrap();
    assert_eq!(h.state::<ServicesState>().sort_column, ServiceColumn::Name);
    h.act::<ServicesState>(Sort(ServiceColumn::Status)).settle();
    let state = h.state::<ServicesState>();
    assert_eq!(state.sort_column, ServiceColumn::Status);
    assert!(!state.descending);
    h.act::<ServicesState>(Sort(ServiceColumn::Status)).settle();
    assert!(h.state::<ServicesState>().descending);
}

#[guinea::test(iterations = 4)]
fn pending_service_commands_are_deduplicated_and_removed_on_reply(h: &mut Harness) {
    h.app(|app| {
        actions::install(app);
        Ok(())
    })
    .unwrap();
    h.install::<ServicesFeature>(&ServicesDeps::default())
        .unwrap();
    let transport = Arc::new(PendingServiceActions::default());
    h.publish(WindowsTransport::Connected(transport.clone()))
        .settle();
    report(
        h,
        (0..4)
            .map(|i| WindowsServiceStats {
                name: format!("sample-{i}").into(),
                display_name: format!("Sample {i}").into(),
                state: WindowsServiceState::Running,
                ..Default::default()
            })
            .collect(),
    );

    assert!(h.state::<ServicesState>().operations.is_empty());
    for i in 0..4 {
        h.act::<ServicesState>(Select(format!("sample-{i}")))
            .settle();
        h.act::<ServicesState>(Command(ServiceActionKind::Stop));
        h.settled();
        assert_eq!(h.state::<ServicesState>().operations.len(), i + 1);
    }
    h.act::<ServicesState>(Command(ServiceActionKind::Restart))
        .settle();
    assert_eq!(transport.0.lock().unwrap().len(), 4);
    h.act::<ServicesState>(Select("sample-0".into())).settle();
    assert_eq!(h.state::<ServicesState>().operations.len(), 4);

    for i in 0..4 {
        let (action, reply) = transport.0.lock().unwrap().remove(0);
        let name = format!("sample-{i}");
        assert_eq!(action, WindowsAction::ServiceStop { name: name.clone() });
        reply
            .send(if i == 3 {
                5
            } else {
                0
            })
            .unwrap();
        h.settled();
        let state = h.state::<ServicesState>();
        assert_eq!(state.operations.len(), 3 - i);
        assert!(state.operations.iter().all(|op| op.name.as_ref() != name));
    }
    assert_eq!(
        h.state::<ServicesState>().failure,
        Some(ActionFailure {
            action: WindowsAction::ServiceStop {
                name: "sample-3".into()
            },
            target: "Sample 3".into(),
            outcome: ActionOutcome::Denied,
        })
    );
}

#[guinea::test(iterations = 8)]
fn a_busy_stop_reports_the_display_name_and_outcome(h: &mut Harness) {
    h.install::<ServicesFeature>(&ServicesDeps::default())
        .unwrap();
    let _service = h
        .bus()
        .answer_fn(|_: WindowsActionRequest| ActionOutcome::Busy);
    report(
        h,
        vec![WindowsServiceStats {
            name: "Audiosrv".into(),
            display_name: "Windows Audio".into(),
            state: WindowsServiceState::Running,
            ..Default::default()
        }],
    );
    h.act::<ServicesState>(Select("Audiosrv".into())).settle();
    assert!(h.state::<ServicesState>().failure.is_none());
    h.act::<ServicesState>(Command(ServiceActionKind::Stop))
        .settle();
    assert_eq!(
        h.state::<ServicesState>().failure,
        Some(ActionFailure {
            action: WindowsAction::ServiceStop {
                name: "Audiosrv".into()
            },
            target: "Windows Audio".into(),
            outcome: ActionOutcome::Busy,
        })
    );
}

#[guinea::test(iterations = 8)]
fn uniproc_does_not_stop_its_own_service(h: &mut Harness) {
    h.install::<ServicesFeature>(&ServicesDeps::default())
        .unwrap();
    let asked = Arc::new(AtomicU32::new(0));
    let counted = asked.clone();
    let _service = h.bus().answer_fn(move |_: WindowsActionRequest| {
        counted.fetch_add(1, Ordering::SeqCst);
        ActionOutcome::Done
    });
    report(
        h,
        vec![WindowsServiceStats {
            name: SERVICE_NAME.into(),
            display_name: SERVICE_DISPLAY_NAME.into(),
            state: WindowsServiceState::Running,
            ..Default::default()
        }],
    );
    h.act::<ServicesState>(Select(SERVICE_NAME.into())).settle();
    for kind in [
        ServiceActionKind::Stop,
        ServiceActionKind::Pause,
        ServiceActionKind::Restart,
    ] {
        h.act::<ServicesState>(Command(kind)).settle();
    }
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[guinea::test(iterations = 4)]
fn visibility_order_and_width_share_the_same_saved_columns(h: &mut Harness) {
    let StorePlugin(store, _) = h.plugin::<StorePlugin>(StoreConfig::in_memory()).unwrap();
    let settings = store.try_settings::<ServicesSettings>().unwrap();
    let open = || {
        let settings = store.try_settings::<ServicesSettings>().unwrap();
        ServicesSettingsMaps {
            columns: settings.columns().clone(),
            order: settings.order().clone(),
        }
    };

    let column = ServiceColumn::ImagePath;
    let mut page = ServicesSettingsPage::new(open());
    page.update(ServicesSettingsMsg::ShowColumn(ServiceColumn::Name, false));
    assert!(settings.columns().get(ServiceColumn::Name.id()).is_none());
    page.update(ServicesSettingsMsg::ShowColumn(column, true));
    assert!(settings.columns().get(column.id()).unwrap().visible);
    page.update(ServicesSettingsMsg::MoveColumn(column, false));
    let rank = settings.order().get(column.id()).unwrap();
    let service_name_rank = settings
        .order()
        .get(ServiceColumn::ServiceName.id())
        .unwrap();
    assert!(rank < service_name_rank);

    let mut overview = ServicesPage::new(open());
    overview.update(ServicesMsg::Resized(Resized {
        column: column.name(),
        width: 410.0,
    }));
    drop(page);
    drop(overview);

    let saved = open();
    let config = saved.columns.get(column.id()).unwrap();
    assert!(config.visible);
    assert_eq!(config.width, 410);
    assert_eq!(saved.order.get(column.id()), Some(rank));

    let mut reopened = ServicesSettingsPage::new(saved);
    reopened.update(ServicesSettingsMsg::ResetColumns);
    assert!(settings.columns().get(column.id()).is_none());
    assert!(settings.order().get(column.id()).is_none());
}
