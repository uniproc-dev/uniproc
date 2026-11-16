use app_contracts::features::system::SystemTool;
use guinea::Mark;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ToolMark(pub SystemTool);

impl Mark for ToolMark {
    fn name(&self) -> &'static str {
        self.0.id()
    }
}

#[derive(guinea::Mark, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SystemMark {
    Open,
    Pin,
    Forget,
    Tools,
    Favourites,
    NoFavourites,
    Back,
}
