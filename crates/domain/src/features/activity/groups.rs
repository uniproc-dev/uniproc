use app_contracts::features::activity::{Group, Hue, Pick};

pub(super) fn with_group(groups: &mut [Group], id: &str, change: impl FnOnce(&mut Group)) {
    if let Some(group) = groups.iter_mut().find(|group| group.id == id) {
        change(group);
    }
}

pub(super) fn take_rule(groups: &mut [Group], rule: &Pick) {
    for group in groups {
        group.rules.retain(|kept| kept != rule);
    }
}

pub(super) fn rule_name(rule: &Pick) -> String {
    match rule {
        Pick::Exe(name) | Pick::Under(name) | Pick::Folder(name) => name.to_string(),
    }
}

pub(super) fn fresh_id(groups: &[Group]) -> String {
    (1..)
        .map(|n| format!("g{n}"))
        .find(|id| groups.iter().all(|group| group.id != *id))
        .unwrap_or_default()
}

pub(super) fn fresh_hue(groups: &[Group]) -> Hue {
    Hue::ALL
        .into_iter()
        .find(|hue| groups.iter().all(|group| group.hue != *hue))
        .unwrap_or(Hue::ALL[groups.len() % Hue::ALL.len()])
}
