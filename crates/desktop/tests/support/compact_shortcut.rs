use app_contracts::features::compact::default_compact_shortcut;
use guinea::feature::ScopeContext;
use guinea::hotkeys::{
    Code, HotKey, HotkeyBinding, HotkeyError, HotkeyRegistration, HotkeyStatus, Modifiers,
};

pub fn unavailable(
    cx: &ScopeContext,
    _: HotkeyBinding,
) -> anyhow::Result<Option<HotkeyRegistration>> {
    let writer = cx.feed::<HotkeyStatus>();
    writer.set(HotkeyStatus {
        requested: Some(default_compact_shortcut()),
        effective: Some(HotKey::new(
            Some(Modifiers::CONTROL | Modifiers::ALT),
            Code::KeyP,
        )),
        error: Some(HotkeyError("occupied fixture".into())),
    });
    let status = writer.feed();
    cx.follow(status, move |_| {
        let _ = &writer;
    });
    Ok(Some(HotkeyRegistration { status }))
}
