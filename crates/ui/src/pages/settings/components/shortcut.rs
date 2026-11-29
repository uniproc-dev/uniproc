use app_contracts::features::compact::{CompactState, default_compact_shortcut};
use guinea::hotkeys::{Code, HotKey, Modifiers};
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, ContentDialog, ContentDialogButton, ContentDialogExt,
    ContentDialogResult, CornerRadius, FontWeight, HorizontalAlignment, InputModifiers,
    KeyEventInfo, Orientation, ResourceOverrides, StackPanel, TextWrapping, ThemeBrush, Thickness,
    VerticalAlignment, View,
};

use super::super::compact::CompactSettingsMark;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, space};
use crate::widgets::setting_card::{SettingCard, setting_card};
use crate::widgets::text::{body_medium, caption, text};

#[derive(Clone, Copy, Debug)]
pub enum ShortcutEditorMsg {
    Open(HotKey),
    Captured(KeyEventInfo),
    Focus(bool),
    Reset,
    Clear,
    Closed(ContentDialogResult),
}

pub struct ShortcutEditor {
    open: bool,
    focused: bool,
    modifiers: Modifiers,
    key: Option<Code>,
}

impl ShortcutEditor {
    pub fn new(shortcut: HotKey) -> Self {
        Self {
            open: false,
            focused: false,
            modifiers: shortcut.mods,
            key: Some(shortcut.key),
        }
    }

    pub fn capturing(&self) -> bool {
        self.open && self.focused
    }

    fn shortcut(&self) -> Option<HotKey> {
        (!self.modifiers.is_empty())
            .then(|| self.key)
            .flatten()
            .map(|key| HotKey::new(Some(self.modifiers), key))
    }

    pub fn update(&mut self, message: ShortcutEditorMsg) -> Option<HotKey> {
        match message {
            ShortcutEditorMsg::Open(shortcut) => {
                *self = Self::new(shortcut);
                self.open = true;
            }
            ShortcutEditorMsg::Focus(focused) => self.focused = focused,
            ShortcutEditorMsg::Closed(result) => {
                self.open = false;
                self.focused = false;
                return (result == ContentDialogResult::Primary)
                    .then(|| self.shortcut())
                    .flatten();
            }
            ShortcutEditorMsg::Reset => {
                let shortcut = default_compact_shortcut();
                self.modifiers = shortcut.mods;
                self.key = Some(shortcut.key);
            }
            ShortcutEditorMsg::Clear => {
                self.modifiers = Modifiers::empty();
                self.key = None;
            }
            ShortcutEditorMsg::Captured(event) => {
                if event.status.was_down {
                    return None;
                }
                if event.key.0 == 0x1b {
                    return self.update(ShortcutEditorMsg::Clear);
                }

                self.modifiers = Modifiers::empty();
                for (input, modifier) in [
                    (InputModifiers::CONTROL, Modifiers::CONTROL),
                    (InputModifiers::ALT, Modifiers::ALT),
                    (InputModifiers::SHIFT, Modifiers::SHIFT),
                    (InputModifiers::WINDOWS, Modifiers::META),
                ] {
                    self.modifiers
                        .set(modifier, event.modifiers.contains(input));
                }
                self.key = key_code(event.key.0);
            }
        }
        None
    }

    pub fn view(
        &self,
        state: &CompactState,
        l10n: &L10n,
        palette: Palette,
        forward: Callback<ShortcutEditorMsg>,
    ) -> View {
        let open = forward.clone();
        let current = state.shortcut;
        let preview = keycaps(current.mods, Some(current.key), false, l10n, palette);
        let edit = Button::new()
            .mark(CompactSettingsMark::ShortcutEdit)
            .style(ButtonStyle::Subtle)
            .automation_name(l10n.settings_compact_shortcut_title())
            .resource_overrides(
                ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(0.0)),
            )
            .on_click(move || open.call(ShortcutEditorMsg::Open(current)))
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(4.0)
                    .children((
                        preview,
                        caption("\u{e70f}")
                            .font_family("Segoe Fluent Icons")
                            .foreground(palette.secondary_text)
                            .vertical_alignment(VerticalAlignment::Center)
                            .margin(Thickness::new(0.0, 0.0, 4.0, 0.0)),
                    )),
            );

        let mut content = vec![setting_card(
            SettingCard {
                icon: None,
                title: l10n.settings_compact_shortcut_title(),
                description: l10n.settings_compact_shortcut_description(),
                control: edit.into(),
            },
            palette,
        )];

        if state.shortcut_failed {
            let message = match state.effective_shortcut {
                Some(effective) => {
                    l10n.settings_compact_shortcut_conflict(shortcut_label(l10n, effective))
                }
                None => l10n.settings_compact_shortcut_unavailable(),
            };
            content.push(
                caption(message)
                    .mark(CompactSettingsMark::ShortcutError)
                    .foreground(palette.critical)
                    .margin(Thickness::new(
                        space::Card,
                        space::Control,
                        space::Card,
                        space::Control,
                    ))
                    .into(),
            );
        }

        StackPanel::new()
            .children(content)
            .content_dialog(self.dialog(l10n, palette, forward))
    }

    fn dialog(
        &self,
        l10n: &L10n,
        palette: Palette,
        forward: Callback<ShortcutEditorMsg>,
    ) -> ContentDialog {
        let focused = forward.clone();
        let blurred = forward.clone();
        let reset = forward.clone();
        let clear = forward.clone();
        let closed = forward;
        let preview: View = if self.modifiers.is_empty() && self.key.is_none() {
            caption(l10n.settings_compact_shortcut_record())
                .foreground(palette.secondary_text)
                .into()
        } else {
            keycaps(self.modifiers, self.key, true, l10n, palette)
        };

        let capture = Border::new()
            .mark(CompactSettingsMark::ShortcutCapture)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .is_tab_stop(true)
            .allow_focus_on_interaction(true)
            .focus_on_pointer_release(true)
            .corner_radius(CornerRadius::uniform(radius::Overlay))
            .height(104.0)
            .background(palette.layer_fill)
            .on_got_focus(move |_| focused.call(ShortcutEditorMsg::Focus(true)))
            .on_lost_focus(move |_| blurred.call(ShortcutEditorMsg::Focus(false)))
            .content(
                StackPanel::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center)
                    .children((preview,)),
            );
        let invalid: View = if self.key.is_some() && self.modifiers.is_empty() {
            caption(l10n.settings_compact_shortcut_invalid())
                .foreground(palette.critical)
                .text_wrapping(TextWrapping::Wrap)
                .into()
        } else {
            StackPanel::new().into()
        };
        let content = StackPanel::new()
            .min_width(498.0)
            .spacing(space::Card)
            .children((
                text(l10n.settings_compact_shortcut_record()).text_wrapping(TextWrapping::Wrap),
                capture,
                StackPanel::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .orientation(Orientation::Horizontal)
                    .spacing(space::Header)
                    .children((
                        Button::new()
                            .mark(CompactSettingsMark::ShortcutReset)
                            .style(ButtonStyle::Subtle)
                            .content(shortcut_command(
                                "\u{e777}",
                                l10n.settings_compact_shortcut_reset(),
                            ))
                            .on_click(move || reset.call(ShortcutEditorMsg::Reset)),
                        Button::new()
                            .mark(CompactSettingsMark::ShortcutClear)
                            .style(ButtonStyle::Subtle)
                            .content(shortcut_command(
                                "\u{e894}",
                                l10n.settings_compact_shortcut_clear(),
                            ))
                            .on_click(move || clear.call(ShortcutEditorMsg::Clear)),
                    )),
                invalid,
            ));

        ContentDialog::new()
            .is_open(self.open)
            .title(l10n.settings_compact_shortcut_title())
            .primary_button_text(l10n.settings_compact_shortcut_save())
            .close_button_text(l10n.settings_compact_shortcut_cancel())
            .default_button(ContentDialogButton::Primary)
            .is_primary_button_enabled(self.shortcut().is_some())
            .content(content)
            .on_closed(move |result| closed.call(ShortcutEditorMsg::Closed(result)))
    }
}

fn shortcut_command(glyph: &str, label: String) -> View {
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(4.0)
        .children((
            caption(glyph)
                .font_family("Segoe Fluent Icons")
                .vertical_alignment(VerticalAlignment::Center),
            caption(label),
        ))
        .into()
}

fn keycaps(
    modifiers: Modifiers,
    key: Option<Code>,
    large: bool,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let mut caps: Vec<View> = Vec::new();
    for (modifier, label, glyph) in [
        (Modifiers::META, l10n.settings_compact_key_win(), None),
        (
            Modifiers::CONTROL,
            l10n.settings_compact_key_control(),
            None,
        ),
        (Modifiers::ALT, l10n.settings_compact_key_alt(), None),
        (
            Modifiers::SHIFT,
            l10n.settings_compact_key_shift(),
            Some("\u{e752}"),
        ),
    ] {
        if modifiers.contains(modifier) {
            caps.push(keycap(label, glyph, large, palette));
        }
    }
    if let Some(key) = key {
        caps.push(keycap(key_label(key), None, large, palette));
    }
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .vertical_alignment(VerticalAlignment::Center)
        .spacing(if large {
            8.0
        } else {
            4.0
        })
        .children(caps)
        .into()
}

fn keycap(label: String, glyph: Option<&str>, large: bool, palette: Palette) -> View {
    let content = if large {
        body_medium(label).font_weight(FontWeight::SEMI_BOLD)
    } else {
        text(label)
    };
    let content = if let Some(glyph) = glyph {
        content.text(glyph).font_family("Segoe Fluent Icons")
    } else {
        content
    };
    let content = content
        .foreground(palette.on_accent_text)
        .horizontal_alignment(HorizontalAlignment::Center);
    Border::new()
        .background(ThemeBrush::Accent)
        .border_brush(palette.card_stroke)
        .border_thickness(space::Hairline)
        .is_tab_stop(false)
        .min_width(36.0)
        .padding(if large {
            Thickness::xy(20.0, 16.0)
        } else {
            Thickness::uniform(8.0)
        })
        .corner_radius(CornerRadius::uniform(if large {
            radius::Overlay
        } else {
            radius::Control
        }))
        .content(content)
        .into()
}

pub(in super::super) fn shortcut_label(l10n: &L10n, shortcut: HotKey) -> String {
    l10n.settings_compact_shortcut_label(
        if shortcut.mods.contains(Modifiers::META) {
            l10n.settings_compact_modifier_win()
        } else {
            String::new()
        },
        if shortcut.mods.contains(Modifiers::CONTROL) {
            l10n.settings_compact_modifier_control()
        } else {
            String::new()
        },
        if shortcut.mods.contains(Modifiers::ALT) {
            l10n.settings_compact_modifier_alt()
        } else {
            String::new()
        },
        if shortcut.mods.contains(Modifiers::SHIFT) {
            l10n.settings_compact_modifier_shift()
        } else {
            String::new()
        },
        key_label(shortcut.key),
    )
}

fn key_label(key: Code) -> String {
    match key {
        Code::ArrowUp => return "↑".into(),
        Code::ArrowDown => return "↓".into(),
        Code::ArrowLeft => return "←".into(),
        Code::ArrowRight => return "→".into(),
        _ => {}
    }
    let name = key.to_string();
    name.strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))
        .unwrap_or(&name)
        .to_owned()
}

fn key_code(key: u32) -> Option<Code> {
    use Code::*;
    match key {
        0x41..=0x5a => format!("Key{}", char::from_u32(key)?).parse().ok(),
        0x30..=0x39 => format!("Digit{}", char::from_u32(key)?).parse().ok(),
        0x70..=0x87 => format!("F{}", key - 0x6f).parse().ok(),
        0x60..=0x69 => format!("Numpad{}", key - 0x60).parse().ok(),
        0x08 => Some(Backspace),
        0x09 => Some(Tab),
        0x0d => Some(Enter),
        0x20 => Some(Space),
        0x21 => Some(PageUp),
        0x22 => Some(PageDown),
        0x23 => Some(End),
        0x24 => Some(Home),
        0x25 => Some(ArrowLeft),
        0x26 => Some(ArrowUp),
        0x27 => Some(ArrowRight),
        0x28 => Some(ArrowDown),
        0x2d => Some(Insert),
        0x2e => Some(Delete),
        0x6a => Some(NumpadMultiply),
        0x6b => Some(NumpadAdd),
        0x6d => Some(NumpadSubtract),
        0x6e => Some(NumpadDecimal),
        0x6f => Some(NumpadDivide),
        0xba => Some(Semicolon),
        0xbb => Some(Equal),
        0xbc => Some(Comma),
        0xbd => Some(Minus),
        0xbe => Some(Period),
        0xbf => Some(Slash),
        0xc0 => Some(Backquote),
        0xdb => Some(BracketLeft),
        0xdc => Some(Backslash),
        0xdd => Some(BracketRight),
        0xde => Some(Quote),
        _ => None,
    }
}
