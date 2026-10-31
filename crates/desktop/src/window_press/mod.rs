#[allow(clippy::all, non_snake_case, non_camel_case_types, dead_code)]
mod bindings;
mod activation;

pub use activation::install_deactivation;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use guinea::Mark;
use ui::widgets::selection::SelectionMark;
use windows_core::imp::{ConstBuffer, DelegateBox};
use windows_core::{HRESULT, IInspectable, IUnknown_Vtbl, Interface, Ref, Result, RuntimeType};
use windows_reference::IReference;

use bindings::{
    AutomationProperties, DependencyObject, FocusManager, FocusManagerGotFocusEventArgs,
    PointerRoutedEventArgs, RoutedEventArgs, UIElement, VisualTreeHelper,
};

thread_local! {
    static ROOT: Cell<usize> = const { Cell::new(0) };
    static ROOT_ELEMENT: RefCell<windows_core::Weak<UIElement>> = const { RefCell::new(windows_core::Weak::new()) };
}

pub fn apply_menu_acrylic((id, receiver, scheme, visible, closing): (&'static str, &'static str, windows_reactor::ColorScheme, bool, bool)) -> Option<Box<dyn FnOnce()>> {
    match menu_acrylic(id, receiver, scheme, visible, closing) {
        Ok(cleanup) => cleanup,
        Err(err) => {
            tracing::warn!(%err, "could not apply native menu appearance");
            None
        }
    }
}

fn menu_acrylic(id: &str, receiver: &str, scheme: windows_reactor::ColorScheme, visible: bool, closing: bool) -> Result<Option<Box<dyn FnOnce()>>> {
    let Some(root) = ROOT_ELEMENT.with(|root| root.borrow().upgrade()) else { return Ok(None) };
    let mut pending = vec![root.cast::<DependencyObject>()?];
    let mut card = None;
    let mut background = None;
    let mut surface = None;
    while let Some(node) = pending.pop() {
        let name = AutomationProperties::GetAutomationId(&node)?;
        if name == id { card = Some(node.cast::<bindings::Border>()?); }
        if name == receiver { background = Some(node.cast::<UIElement>()?); }
        if name == ui::widgets::popup_menu::PopupMark::Surface.name() { surface = Some(node.clone()); }
        for index in 0..VisualTreeHelper::GetChildrenCount(&node)? {
            pending.push(VisualTreeHelper::GetChild(&node, index)?);
        }
    }
    if let Some(card) = card {
        let xaml = match scheme {
            windows_reactor::ColorScheme::Dark => r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" RequestedTheme="Dark" Background="{ThemeResource AcrylicInAppFillColorDefaultBrush}" BorderBrush="{ThemeResource MenuFlyoutPresenterBorderBrush}" BorderThickness="{ThemeResource MenuFlyoutPresenterBorderThemeThickness}"><Border.Shadow><ThemeShadow/></Border.Shadow></Border>"#,
            windows_reactor::ColorScheme::Light => r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" RequestedTheme="Light" Background="{ThemeResource AcrylicInAppFillColorDefaultBrush}" BorderBrush="{ThemeResource MenuFlyoutPresenterBorderBrush}" BorderThickness="{ThemeResource MenuFlyoutPresenterBorderThemeThickness}"><Border.Shadow><ThemeShadow/></Border.Shadow></Border>"#,
        };
        let source = bindings::XamlReader::Load(xaml)?.cast::<bindings::Border>()?;
        card.SetBackground(&source.Background()?)?;
        card.SetBorderBrush(&source.BorderBrush()?)?;
        card.SetBorderThickness(source.BorderThickness()?)?;
        let shadow = source.cast::<UIElement>()?.Shadow()?;
        if let Some(background) = background {
            shadow.cast::<bindings::ThemeShadow>()?.Receivers()?.Append(&background)?;
        }
        let card = card.cast::<UIElement>()?;
        card.SetShadow(&shadow)?;
        let mut elevation = card.Translation()?;
        elevation.z = 32.0;
        card.SetTranslation(elevation)?;
        tracing::debug!(%id, "applied native menu acrylic and theme shadow");
    }
    if let Some(surface) = surface.filter(|_| visible || closing) {
        let xaml = if visible {
            r#"<Storyboard xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><DoubleAnimation Storyboard.TargetProperty="Opacity" From="0" To="1" Duration="0:0:0.083"/></Storyboard>"#
        } else {
            r#"<Storyboard xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><DoubleAnimation Storyboard.TargetProperty="Opacity" From="1" To="0" Duration="0:0:0.083"/></Storyboard>"#
        };
        let storyboard = bindings::XamlReader::Load(xaml)?.cast::<bindings::Storyboard>()?;
        bindings::Storyboard::SetTarget(&storyboard.Children()?.GetAt(0)?, &surface)?;
        storyboard.Begin()?;
        return Ok(Some(Box::new(move || { let _ = storyboard.Stop(); })));
    }
    Ok(None)
}

pub fn install(publish: impl Fn() + 'static) -> Option<windows_core::EventRevoker> {
    let publish: Rc<dyn Fn()> = Rc::new(publish);
    match FocusManager::GotFocus(move |sender, args| on_focus(sender, args, publish.clone())) {
        Ok(revoker) => Some(revoker),
        Err(err) => {
            tracing::warn!(%err, "could not watch focus to find the window root");
            None
        }
    }
}

fn on_focus(_: Ref<IInspectable>, args: Ref<FocusManagerGotFocusEventArgs>, publish: Rc<dyn Fn()>) {
    match listen_at_root(&args, publish) {
        Ok(()) => {}
        Err(err) if err.code().is_ok() => tracing::trace!("the newly focused element has no window root"),
        Err(err) => tracing::warn!(%err, "could not listen to presses on the window root"),
    }
}

fn listen_at_root(args: &Ref<FocusManagerGotFocusEventArgs>, publish: Rc<dyn Fn()>) -> Result<()> {
    let Ok(element) = args.ok()?.NewFocusedElement()?.cast::<UIElement>() else {
        return Ok(());
    };
    let root = element.XamlRoot()?.Content()?;
    ROOT_ELEMENT.with(|held| *held.borrow_mut() = root.downgrade().unwrap_or_else(|_| windows_core::Weak::new()));
    let identity = root.as_raw() as usize;
    if ROOT.get() == identity {
        return Ok(());
    }
    let handler = IInspectable::from(IReference::from(pressed_handler(publish)));
    root.AddHandler(&UIElement::PointerPressedEvent()?, &handler, true)?;
    ROOT.set(identity);
    tracing::debug!("listening to presses on the window root");
    Ok(())
}

#[repr(C)]
pub struct PressedHandlerVtbl {
    base: IUnknown_Vtbl,
    invoke: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT,
}

windows_core::imp::define_interface!(
    PressedHandler,
    PressedHandlerVtbl,
    0xa48a71e1_8bb4_5597_9e31_903a3f6a04fb
);

impl RuntimeType for PressedHandler {
    const SIGNATURE: ConstBuffer = ConstBuffer::new()
        .push_slice(b"delegate(")
        .push_other(ConstBuffer::for_interface::<Self>())
        .push_slice(b")");
}

type PressedBox = DelegateBox<PressedHandler, Rc<dyn Fn()>>;

const PRESSED: PressedHandlerVtbl = PressedHandlerVtbl {
    base: IUnknown_Vtbl {
        QueryInterface: PressedBox::QueryInterface,
        AddRef: PressedBox::AddRef,
        Release: PressedBox::Release,
    },
    invoke: invoke_pressed,
};

fn pressed_handler(publish: Rc<dyn Fn()>) -> PressedHandler {
    let raw = Box::into_raw(Box::new(PressedBox::new(&PRESSED, publish)));
    unsafe { PressedHandler::from_raw(raw as *mut c_void) }
}

unsafe extern "system" fn invoke_pressed(
    this: *mut c_void,
    _sender: *mut c_void,
    args: *mut c_void,
) -> HRESULT {
    let args = unsafe { PointerRoutedEventArgs::from_raw_borrowed(&args) };
    let handler = unsafe { &*(this as *const PressedBox) };
    if let Some(args) = args
        && let Err(err) = on_pressed(args, handler.invoke.as_ref())
    {
        tracing::warn!(%err, "could not read a window press");
    }
    HRESULT(0)
}

fn on_pressed(args: &PointerRoutedEventArgs, publish: &dyn Fn()) -> Result<()> {
    let source = args
        .cast::<RoutedEventArgs>()?
        .OriginalSource()?
        .cast::<DependencyObject>()?;
    let away = is_away(automation_ids(source));
    tracing::debug!(away, "window pressed");
    if away {
        publish();
    }
    Ok(())
}

fn automation_ids(from: DependencyObject) -> impl Iterator<Item = String> {
    std::iter::successors(Some(from), |node| VisualTreeHelper::GetParent(node).ok())
        .map(|node| AutomationProperties::GetAutomationId(&node).unwrap_or_default())
}

fn is_away(mut ids: impl Iterator<Item = String>) -> bool {
    let keeper = SelectionMark::Keeper.name();
    !ids.any(|id| id == keeper)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(ids: &[&str]) -> impl Iterator<Item = String> {
        ids.iter().map(|id| id.to_string())
    }

    #[test]
    fn a_press_inside_a_keeper_keeps_the_selection() {
        let keeper = SelectionMark::Keeper.name();
        assert!(!is_away(path(&["", "Row", keeper, "", "Navigation"])));
    }

    #[test]
    fn a_press_with_no_keeper_on_its_way_to_the_root_is_away() {
        assert!(is_away(path(&["", "Row", "", "Navigation"])));
        assert!(is_away(path(&[])));
    }
}
