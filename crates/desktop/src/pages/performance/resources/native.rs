use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use guinea::Mark;
use send_wrapper::SendWrapper;
use ui::pages::performance::PerformanceMark;
use windows_core::{EventRevoker, Interface, Result};
use windows_reactor::Callback;

use crate::frame_ready;
use crate::window_press::bindings::{
    AutomationProperties, Control, DependencyObject, FocusManager, FrameworkElement, Thickness,
    UIElement, VisualTreeHelper,
};
use crate::window_press::root;

pub(super) fn apply_after_frame() -> Box<dyn Any> {
    let on_focus = Rc::new(RefCell::new(None::<EventRevoker>));
    let waiting = SendWrapper::new(Rc::downgrade(&on_focus));
    let event = FocusManager::GotFocus(move |_, args| {
        if !waiting.valid() {
            return;
        }
        let Some(waiting) = waiting.upgrade() else {
            return;
        };

        let focused_root = args
            .ok()
            .and_then(|args| args.NewFocusedElement())
            .and_then(|element| element.cast::<UIElement>())
            .and_then(|element| element.XamlRoot())
            .and_then(|root| root.Content());
        if focused_root.is_ok_and(apply_to_root) {
            waiting.borrow_mut().take();
        }
    });
    match event {
        Ok(event) => *on_focus.borrow_mut() = Some(event),
        Err(error) => {
            tracing::warn!(%error, "could not watch focus for native Disks expander spacing");
        }
    }

    let waiting = on_focus.clone();
    let frame = frame_ready::schedule(Callback::new(move |()| {
        let still_waiting = waiting.borrow().is_some();
        if still_waiting && root().is_some_and(apply_to_root) {
            waiting.borrow_mut().take();
        }
    }));

    Box::new((on_focus, frame))
}

fn apply_to_root(root: UIElement) -> bool {
    match apply_spacing(root) {
        Ok(true) => {
            tracing::debug!(target: "uniproc::performance", "applied native Disks expander spacing");
            true
        }
        Ok(false) => false,
        Err(error) => {
            tracing::warn!(%error, "could not apply native Disks expander spacing");
            false
        }
    }
}

fn apply_spacing(root: UIElement) -> Result<bool> {
    let disk_category = PerformanceMark::DiskCategory.name();
    let Some(expander) = find_in_tree(root.cast()?, |node| {
        Ok(AutomationProperties::GetAutomationId(node)? == disk_category)
    })?
    else {
        return Ok(false);
    };

    let control = expander.cast::<Control>()?;
    remove_insets(&control)?;
    control.ApplyTemplate()?;

    // WinUI gives the header ToggleButton its own padding in the native template.
    let Some(header) = find_in_tree(expander, |node| match node.cast::<FrameworkElement>() {
        Ok(element) => Ok(element.Name()? == "ExpanderHeader"),
        Err(_) => Ok(false),
    })?
    else {
        return Ok(false);
    };

    remove_insets(&header.cast()?)?;
    Ok(true)
}

fn remove_insets(control: &Control) -> Result<()> {
    let zero = Thickness::default();
    control.SetPadding(zero)?;
    control.SetBorderThickness(zero)
}

fn find_in_tree(
    root: DependencyObject,
    matches: impl Fn(&DependencyObject) -> Result<bool>,
) -> Result<Option<DependencyObject>> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if matches(&node)? {
            return Ok(Some(node));
        }

        for index in 0..VisualTreeHelper::GetChildrenCount(&node)? {
            pending.push(VisualTreeHelper::GetChild(&node, index)?);
        }
    }

    Ok(None)
}
