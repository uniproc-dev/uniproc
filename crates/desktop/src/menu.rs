use crate::window_press::bindings::{
    self, AutomationProperties, DependencyObject, UIElement, VisualTreeHelper,
};
use guinea::Mark;
use ui::widgets::popup_menu::PopupMark;
use windows_core::{Interface, Result};
use windows_reactor::ColorScheme;

pub fn apply_menu_acrylic(
    (id, receiver, scheme, visible, closing): (&'static str, &'static str, ColorScheme, bool, bool),
) -> Option<Box<dyn FnOnce()>> {
    match menu_acrylic(id, receiver, scheme, visible, closing) {
        Ok(cleanup) => cleanup,
        Err(err) => {
            tracing::warn!(%err, "could not apply native menu appearance");
            None
        }
    }
}

fn menu_acrylic(
    id: &str,
    receiver: &str,
    scheme: ColorScheme,
    visible: bool,
    closing: bool,
) -> Result<Option<Box<dyn FnOnce()>>> {
    let Some(root) = crate::window_press::root() else {
        return Ok(None);
    };

    let mut pending = vec![root.cast::<DependencyObject>()?];
    let mut card = None;
    let mut background = None;
    let mut surface = None;

    while let Some(node) = pending.pop() {
        let name = AutomationProperties::GetAutomationId(&node)?;

        if name == id {
            card = Some(node.cast::<bindings::Border>()?);
        }

        if name == receiver {
            background = Some(node.cast::<UIElement>()?);
        }

        if name == PopupMark::Surface.name() {
            surface = Some(node.clone());
        }

        for index in 0..VisualTreeHelper::GetChildrenCount(&node)? {
            pending.push(VisualTreeHelper::GetChild(&node, index)?);
        }
    }

    if let Some(card) = card {
        let xaml = match scheme {
            windows_reactor::ColorScheme::Dark => {
                r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" RequestedTheme="Dark" Background="{ThemeResource AcrylicInAppFillColorDefaultBrush}" BorderBrush="{ThemeResource MenuFlyoutPresenterBorderBrush}" BorderThickness="{ThemeResource MenuFlyoutPresenterBorderThemeThickness}"><Border.Shadow><ThemeShadow/></Border.Shadow></Border>"#
            }
            windows_reactor::ColorScheme::Light => {
                r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" RequestedTheme="Light" Background="{ThemeResource AcrylicInAppFillColorDefaultBrush}" BorderBrush="{ThemeResource MenuFlyoutPresenterBorderBrush}" BorderThickness="{ThemeResource MenuFlyoutPresenterBorderThemeThickness}"><Border.Shadow><ThemeShadow/></Border.Shadow></Border>"#
            }
        };

        let source = bindings::XamlReader::Load(xaml)?.cast::<bindings::Border>()?;
        card.SetBackground(&source.Background()?)?;
        card.SetBorderBrush(&source.BorderBrush()?)?;
        card.SetBorderThickness(source.BorderThickness()?)?;
        let shadow = source.cast::<UIElement>()?.Shadow()?;

        if let Some(background) = background {
            shadow
                .cast::<bindings::ThemeShadow>()?
                .Receivers()?
                .Append(&background)?;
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
        return Ok(Some(Box::new(move || {
            let _ = storyboard.Stop();
        })));
    }

    Ok(None)
}
