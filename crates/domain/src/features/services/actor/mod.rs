mod actions;
mod events;
mod tasks;

use super::rows::{sort_rows, to_row};
use crate::features::agents::actions as windows_actions;
use crate::platform::shell::Launch;
use crate::platform::shell::ShellRequest;
use app_contracts::features::window::PressedAway;
use guinea::prelude::*;
use std::rc::Rc;
use std::sync::{Arc, Weak};
use uniproc_windows_agent::api::SERVICE_NAME;

use app_contracts::features::agents::{
    ActionFailure, ActionOutcome, WindowsAction, WindowsReportMessage, WindowsServiceStats,
};
use app_contracts::features::services::{
    Command, Deselect, DismissFailure, FileProperties, OpenServices, RunNewTask, Select,
    ServiceActionKind, ServiceColumn, ServiceOperation, ServiceRow, ServicesMsg, ServicesState,
    Sort,
};

pub struct Acted {
    name: String,
    action: WindowsAction,
    target: Arc<str>,
    outcome: ActionOutcome,
}

#[derive(Debug)]
pub struct ServicesActor {
    push: Push<ServicesState>,
    rows: Rc<[ServiceRow]>,
    last_services: Option<Weak<[WindowsServiceStats]>>,
    sort_column: ServiceColumn,
    descending: bool,
    selected: Option<String>,
    operations: Vec<ServiceOperation>,
    shell: fn(ShellRequest),
    launch: fn(Launch),
}

impl ServicesActor {
    pub fn new(push: Push<ServicesState>, shell: fn(ShellRequest), launch: fn(Launch)) -> Self {
        Self {
            push,
            rows: Rc::from(Vec::new()),
            last_services: None,
            sort_column: ServiceColumn::Name,
            descending: false,
            selected: None,
            operations: Vec::new(),
            shell,
            launch,
        }
    }

    fn publish_rows(&self) {
        self.push.send(ServicesMsg::SetRows {
            rows: self.rows.clone(),
        });
    }

    fn publish_operations(&self) {
        self.push
            .send(ServicesMsg::SetOperations(self.operations.clone().into()));
    }

    fn resort(&mut self) {
        let mut rows = self.rows.to_vec();

        sort_rows(&mut rows, self.sort_column, self.descending);
        self.rows = Rc::from(rows);
    }
}

actor! {
    ServicesActor {
        handlers {
            Sort,
            Select,
            Deselect,
            Command => { task Acted }
            Acted,
            DismissFailure,
            RunNewTask,
            OpenServices,
            FileProperties,
        }
        subscribes { WindowsReportMessage, PressedAway }
    }
}
