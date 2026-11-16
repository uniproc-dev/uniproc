mod actions;
mod events;
mod tasks;

use super::groups::{fresh_hue, fresh_id, rule_name, take_rule, with_group};
use super::install::ActivityDeps;
use super::log::{Ask, Log, row, view};
use super::settings::{ActivitySettings, remember, remember_groups};
use app_contracts::features::agents::{
    ProcessInstance, WindowsProcessEvents, WindowsReport, WindowsReportMessage,
};
use app_contracts::features::window::WindowPresentationChanged;
use guinea::prelude::*;
use std::fmt::Formatter;
use std::fmt::Result;
use std::future::Future;
use std::sync::Arc;

use app_contracts::features::activity::{
    ActivityMsg, ActivityRow, ActivityState, ActivityView, AddGroup, Area, ClearArea, DeleteGroup,
    DropRule, Filter, Group, Hide, Hover, MoveGroup, NewGroup, NewOnly, Only, PickArea, PutInGroup,
    RecolorGroup, RenameGroup, Search, ShowCame, ShowGroup, ShowOther, ShowSeries, ShowSpan,
    ShowWent, Span, Unhide,
};

enum Heard {
    Events(WindowsProcessEvents),
    Running(Arc<WindowsReport>),
}

struct Asked {
    asked: u64,
    now: u64,
    span: Span,
    filter: Filter,
    groups: Vec<Group>,
    area: Option<Area>,
}

pub struct Worked {
    log: Log,
    view: Option<(u64, ActivityView)>,
    hovered: Option<Option<ActivityRow>>,
}

#[derive(Clone, Debug, Event)]
pub struct Refresh;

#[derive(Clone, Debug, Event)]
pub struct Flush;

pub struct ActivityActor {
    push: Push<ActivityState>,
    deps: ActivityDeps,
    settings: ActivitySettings,
    log: Option<Log>,
    heard: Vec<Heard>,
    span: Span,
    filter: Filter,
    groups: Vec<Group>,
    area: Option<Area>,
    asked: u64,
    wanted: bool,
    hovering: Option<Option<ProcessInstance>>,
    stale: bool,
    presented: bool,
}

impl std::fmt::Debug for ActivityActor {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct("ActivityActor")
            .field("span", &self.span)
            .field("filter", &self.filter)
            .field("area", &self.area)
            .finish_non_exhaustive()
    }
}

impl ActivityActor {
    pub fn new(
        push: Push<ActivityState>,
        deps: ActivityDeps,
        settings: ActivitySettings,
        seed: &ActivityState,
    ) -> Self {
        Self {
            push,
            deps,
            settings,
            log: Some(Log::default()),
            heard: Vec::new(),
            span: seed.span,
            filter: seed.filter.clone(),
            groups: seed.groups.clone(),
            area: None,
            asked: 0,
            wanted: false,
            hovering: None,
            stale: false,
            presented: true,
        }
    }

    fn remember(&self) {
        if let Err(err) = remember(&self.settings, self.span, &self.filter) {
            tracing::warn!(?err, "could not remember the activity choices");
        }
    }

    fn work(&mut self) -> Option<impl Future<Output = Worked> + Send + 'static + use<>> {
        if self.heard.is_empty() && !self.wanted && self.hovering.is_none() {
            return None;
        }

        let log = self.log.take()?;
        let heard = std::mem::take(&mut self.heard);
        let asked = (self.wanted && self.presented).then(|| Asked {
            asked: self.asked,
            now: (self.deps.now)(),
            span: self.span,
            filter: self.filter.clone(),
            groups: self.groups.clone(),
            area: self.area,
        });

        self.wanted = false;

        if asked.is_some() {
            self.stale = false;
        }

        let hover = self.hovering.take().map(|key| (key, self.groups.clone()));
        let clock = self.deps.clock;

        Some(tasks::work(log, heard, asked, hover, clock))
    }

    fn publish(&mut self) {
        if self.presented {
            self.wanted = true;
        }
    }

    fn reask(&mut self) {
        self.asked += 1;
        self.publish();
    }

    fn regroup(&mut self, change: impl FnOnce(&mut Vec<Group>)) {
        change(&mut self.groups);

        if let Err(err) = remember_groups(&self.settings, &self.groups) {
            tracing::warn!(?err, "could not keep the activity groups");
        }

        self.push.send(ActivityMsg::Groups(self.groups.clone()));
        self.reask();
    }

    fn refilter(&mut self, change: impl FnOnce(&mut Filter)) {
        change(&mut self.filter);
        self.remember();
        self.push.send(ActivityMsg::Filter(self.filter.clone()));
        self.reask();
    }
}

actor! {
    ActivityActor {
        handlers {
            ShowSpan => { task Worked }
            ShowCame => { task Worked }
            ShowWent => { task Worked }
            NewOnly => { task Worked }
            ShowSeries => { task Worked }
            Only => { task Worked }
            Hide => { task Worked }
            Unhide => { task Worked }
            Search => { task Worked }
            PickArea => { task Worked }
            ClearArea => { task Worked }
            Hover => { task Worked }
            ShowGroup => { task Worked }
            ShowOther => { task Worked }
            PutInGroup => { task Worked }
            NewGroup => { task Worked }
            AddGroup => { task Worked }
            DropRule => { task Worked }
            RenameGroup => { task Worked }
            RecolorGroup => { task Worked }
            MoveGroup => { task Worked }
            DeleteGroup => { task Worked }
            Worked => { task Worked loop }
        }
        subscribes {
            WindowPresentationChanged => { task Worked }
            WindowsProcessEvents => { task Worked }
            WindowsReportMessage => { task Worked }
            Refresh => { task Worked }
            Flush => { task Worked }
        }
    }
}
