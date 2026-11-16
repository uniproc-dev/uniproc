use windows_reactor::{
    Border, Callback, Color, Component, ComponentContext, CornerRadius, Grid, PointerEventInfo,
    Thickness, View, ViewContext,
};

use super::Look;
use crate::widgets::table_cell::Highlight;

#[derive(Clone, PartialEq)]
struct Surface {
    content: View,
    look: Look,
    selected: Option<Highlight>,
    mark: Option<&'static str>,
    on_press: Option<Callback<()>>,
}

pub(super) enum Pointer {
    Entered,
    Exited,
}

struct Pointed(bool);

pub fn row_surface(
    content: impl Into<View>,
    look: Look,
    selected: Option<Highlight>,
    mark: Option<&'static str>,
    on_press: Option<Callback<()>>,
) -> View {
    View::component::<Pointed>(Surface {
        content: content.into(),
        look,
        selected,
        mark,
        on_press,
    })
}

impl Component for Pointed {
    type Input = Surface;
    type Message = Pointer;

    fn create(_: &Surface, _: &ComponentContext<Self>) -> Self {
        Self(false)
    }

    fn update(&mut self, message: Pointer, _: &ComponentContext<Self>) {
        self.0 = matches!(message, Pointer::Entered);
    }

    fn view(&self, input: &Surface, cx: &mut ViewContext<Self>) -> View {
        let look = input.look;
        let band = input.selected.unwrap_or(Highlight::Whole);
        let (across, down) = look.inset;
        let color = if input.selected.is_some() {
            look.selected
        } else if self.0 {
            look.hovered
        } else {
            Color::transparent()
        };

        let top = if band.top {
            look.radius
        } else {
            0.0
        };

        let bottom = if band.bottom {
            look.radius
        } else {
            0.0
        };

        let plate = Border::new()
            .margin(Thickness::new(
                across,
                if band.top {
                    down
                } else {
                    0.0
                },
                across,
                if band.bottom {
                    down
                } else {
                    0.0
                },
            ))
            .corner_radius(CornerRadius::new(top, top, bottom, bottom))
            .background(color);
        let plate = if let Some(mark) = input.mark.filter(|_| input.selected.is_some()) {
            plate.automation_id(mark)
        } else {
            plate
        };

        let row = Border::new()
            .min_height(look.row_height)
            .background(Color::transparent())
            .on_pointer_entered(cx.callback(|_: PointerEventInfo| Pointer::Entered))
            .on_pointer_exited(cx.callback(|_: PointerEventInfo| Pointer::Exited))
            .content(Grid::new().children((plate, input.content.clone())));

        match &input.on_press {
            Some(on_press) => {
                let on_press = on_press.clone();
                row.on_pointer_released(move |_: PointerEventInfo| on_press.call(()))
                    .into()
            }
            None => row.into(),
        }
    }
}
