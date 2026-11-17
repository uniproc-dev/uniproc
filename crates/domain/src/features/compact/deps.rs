use guinea::feature::ScopeContext;
use guinea::hotkeys::{HotkeyBinding, HotkeyRegistration};

use super::actor::ShortcutPressed;

#[derive(Clone, Copy, Debug)]
pub struct CompactDeps {
    pub register: fn(&ScopeContext, HotkeyBinding) -> anyhow::Result<Option<HotkeyRegistration>>,
}

impl CompactDeps {
    pub fn without_shortcuts() -> Self {
        Self {
            register: |_, _| Ok(None),
        }
    }
}

impl Default for CompactDeps {
    fn default() -> Self {
        Self {
            register: |cx, binding| Ok(Some(cx.global_hotkey(binding, ShortcutPressed)?)),
        }
    }
}
