use super::*;

#[handler]
fn show_span(In(this, ShowSpan(span), cx): In<ActivityActor, ShowSpan>) {
    this.span = span;
    this.area = None;
    this.remember();
    this.push.send(ActivityMsg::Span(span));
    this.reask();

    cx.task().spawn_optional(this.work());
}

#[handler]
fn show_came(In(this, ShowCame(shown), cx): In<ActivityActor, ShowCame>) {
    this.refilter(|filter| filter.came = shown);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn show_went(In(this, ShowWent(shown), cx): In<ActivityActor, ShowWent>) {
    this.refilter(|filter| filter.went = shown);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn new_only(In(this, NewOnly(only), cx): In<ActivityActor, NewOnly>) {
    this.refilter(|filter| filter.new_only = only);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn show_series(In(this, ShowSeries(shown), cx): In<ActivityActor, ShowSeries>) {
    this.refilter(|filter| filter.series = shown);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn only(In(this, Only(pick), cx): In<ActivityActor, Only>) {
    this.refilter(|filter| filter.only = pick);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn hide(In(this, Hide(pick), cx): In<ActivityActor, Hide>) {
    this.refilter(|filter| {
        if filter.only.as_ref() == Some(&pick) {
            filter.only = None;
        }

        if !filter.hidden.contains(&pick) {
            filter.hidden.push(pick);
        }
    });

    cx.task().spawn_optional(this.work());
}

#[handler]
fn unhide(In(this, Unhide(pick), cx): In<ActivityActor, Unhide>) {
    this.refilter(|filter| filter.hidden.retain(|hidden| *hidden != pick));

    cx.task().spawn_optional(this.work());
}

#[handler]
fn search(In(this, Search(text), cx): In<ActivityActor, Search>) {
    this.refilter(|filter| filter.text = text);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn pick_area(In(this, PickArea(area), cx): In<ActivityActor, PickArea>) {
    this.area = Some(Area {
        from: area.from.min(area.to),
        to: area.from.max(area.to),
        shortest: area.shortest.min(area.longest),
        longest: area.shortest.max(area.longest),
    });

    this.reask();

    cx.task().spawn_optional(this.work());
}

#[handler]
fn clear_area(In(this, _msg, cx): In<ActivityActor, ClearArea>) {
    this.area = None;
    this.reask();

    cx.task().spawn_optional(this.work());
}

#[handler]
fn hover(In(this, Hover(key), cx): In<ActivityActor, Hover>) {
    this.hovering = Some(key);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn show_group(In(this, ShowGroup { group, shown }, cx): In<ActivityActor, ShowGroup>) {
    this.regroup(|groups| with_group(groups, &group, |group| group.shown = shown));

    cx.task().spawn_optional(this.work());
}

#[handler]
fn show_other(In(this, ShowOther(shown), cx): In<ActivityActor, ShowOther>) {
    this.refilter(|filter| filter.other = shown);

    cx.task().spawn_optional(this.work());
}

#[handler]
fn put_in_group(In(this, PutInGroup { group, rule }, cx): In<ActivityActor, PutInGroup>) {
    this.regroup(|groups| {
        take_rule(groups, &rule);

        with_group(groups, &group, |group| group.rules.push(rule));
    });

    cx.task().spawn_optional(this.work());
}

#[handler]
fn new_group(In(this, NewGroup(rule), cx): In<ActivityActor, NewGroup>) {
    this.regroup(|groups| {
        take_rule(groups, &rule);
        let group = Group {
            id: fresh_id(groups),
            name: rule_name(&rule),
            hue: fresh_hue(groups),
            rules: vec![rule],
            shown: true,
        };

        groups.push(group);
    });

    cx.task().spawn_optional(this.work());
}

#[handler]
fn add_group(In(this, AddGroup(name), cx): In<ActivityActor, AddGroup>) {
    let name = name.trim().to_string();

    if name.is_empty() {
        return;
    }

    this.regroup(|groups| {
        let group = Group {
            id: fresh_id(groups),
            name,
            hue: fresh_hue(groups),
            rules: Vec::new(),
            shown: true,
        };

        groups.push(group);
    });

    cx.task().spawn_optional(this.work());
}

#[handler]
fn drop_rule(In(this, DropRule { group, rule }, cx): In<ActivityActor, DropRule>) {
    this.regroup(|groups| {
        with_group(groups, &group, |group| {
            group.rules.retain(|kept| *kept != rule)
        })
    });

    cx.task().spawn_optional(this.work());
}

#[handler]
fn rename_group(In(this, RenameGroup { group, name }, cx): In<ActivityActor, RenameGroup>) {
    if name.trim().is_empty() {
        return;
    }

    this.regroup(|groups| {
        with_group(groups, &group, |group| {
            if !group.is_built_in() {
                group.name = name;
            }
        })
    });

    cx.task().spawn_optional(this.work());
}

#[handler]
fn recolor_group(In(this, RecolorGroup { group, hue }, cx): In<ActivityActor, RecolorGroup>) {
    this.regroup(|groups| with_group(groups, &group, |group| group.hue = hue));

    cx.task().spawn_optional(this.work());
}

#[handler]
fn move_group(In(this, MoveGroup { group, up }, cx): In<ActivityActor, MoveGroup>) {
    this.regroup(|groups| {
        let Some(at) = groups.iter().position(|kept| kept.id == group) else {
            return;
        };

        let to = if up {
            at.checked_sub(1)
        } else {
            Some(at + 1).filter(|to| *to < groups.len())
        };

        if let Some(to) = to {
            groups.swap(at, to);
        }
    });

    cx.task().spawn_optional(this.work());
}

#[handler]
fn delete_group(In(this, DeleteGroup(group), cx): In<ActivityActor, DeleteGroup>) {
    this.regroup(|groups| groups.retain(|kept| kept.id != group || kept.is_built_in()));

    cx.task().spawn_optional(this.work());
}
