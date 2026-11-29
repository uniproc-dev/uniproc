use std::rc::Rc;
use windows_core::Interface;
use windows_reactor::*;

fn configure_search_style() -> windows_core::Result<()> {
    use reactor_ui_repros::bindings as native;
    let dictionary = native::XamlReader::Load(
        r##"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <ResourceDictionary.ThemeDictionaries>
                <ResourceDictionary x:Key="Default">
                    <SolidColorBrush x:Key="SearchRestBackground" Color="#FF303030"/>
                    <SolidColorBrush x:Key="TextControlBackgroundPointerOver" Color="#FF353535"/>
                    <LinearGradientBrush x:Key="SearchRestBorder" MappingMode="Absolute" StartPoint="0,0" EndPoint="0,2">
                        <GradientStop Offset="0" Color="#20FFFFFF"/>
                        <GradientStop Offset="1" Color="#00FFFFFF"/>
                    </LinearGradientBrush>
                    <LinearGradientBrush x:Key="TextControlBorderBrushPointerOver" MappingMode="Absolute" StartPoint="0,0" EndPoint="0,2">
                        <GradientStop Offset="0" Color="#28FFFFFF"/>
                        <GradientStop Offset="1" Color="#00FFFFFF"/>
                    </LinearGradientBrush>
                </ResourceDictionary>
                <ResourceDictionary x:Key="Light">
                    <SolidColorBrush x:Key="SearchRestBackground" Color="#FFF9F9F9"/>
                    <SolidColorBrush x:Key="TextControlBackgroundPointerOver" Color="#FFFFFFFF"/>
                    <LinearGradientBrush x:Key="SearchRestBorder" MappingMode="Absolute" StartPoint="0,0" EndPoint="0,2">
                        <GradientStop Offset="0" Color="#FFFFFFFF"/>
                        <GradientStop Offset="1" Color="#00FFFFFF"/>
                    </LinearGradientBrush>
                    <LinearGradientBrush x:Key="TextControlBorderBrushPointerOver" MappingMode="Absolute" StartPoint="0,0" EndPoint="0,2">
                        <GradientStop Offset="0" Color="#FFFFFFFF"/>
                        <GradientStop Offset="1" Color="#00FFFFFF"/>
                    </LinearGradientBrush>
                </ResourceDictionary>
                <ResourceDictionary x:Key="HighContrast">
                    <SolidColorBrush x:Key="SearchRestBackground" Color="{ThemeResource SystemColorWindowColor}"/>
                    <SolidColorBrush x:Key="SearchRestBorder" Color="{ThemeResource SystemColorWindowTextColor}"/>
                </ResourceDictionary>
            </ResourceDictionary.ThemeDictionaries>
            <Style TargetType="TextBox">
                <Setter Property="Padding" Value="44,4,12,4"/>
                <Setter Property="CornerRadius" Value="16"/>
                <Setter Property="Background" Value="{ThemeResource SearchRestBackground}"/>
                <Setter Property="BorderBrush" Value="{ThemeResource SearchRestBorder}"/>
            </Style>
            <Style TargetType="TextBlock">
                <Setter Property="IsHitTestVisible" Value="False"/>
            </Style>
        </ResourceDictionary>"##,
    )?
    .cast::<native::ResourceDictionary>()?;
    native::Application::Current()?
        .Resources()?
        .MergedDictionaries()?
        .Append(&dictionary)
}

struct Process {
    name: &'static str,
    publisher: &'static str,
    pid: u32,
}

const PROCESSES: &[Process] = &[
    Process {
        name: "Windows Explorer",
        publisher: "Microsoft Corporation",
        pid: 4120,
    },
    Process {
        name: "Task Manager",
        publisher: "Microsoft Corporation",
        pid: 8672,
    },
    Process {
        name: "Settings",
        publisher: "Microsoft Corporation",
        pid: 10480,
    },
    Process {
        name: "Uniproc",
        publisher: "Uniproc",
        pid: 15924,
    },
    Process {
        name: "Firefox",
        publisher: "Mozilla Corporation",
        pid: 6236,
    },
    Process {
        name: "Code",
        publisher: "Microsoft Corporation",
        pid: 18312,
    },
];

struct SearchBox {
    query: Rc<str>,
    dark: bool,
    input: ElementRef<TextBox>,
}

enum Message {
    Query(Rc<str>),
    Clear,
    Find,
    Theme,
}

impl Component for SearchBox {
    type Input = ();
    type Message = Message;

    fn create(_: &(), _: &ComponentContext<Self>) -> Self {
        configure_search_style().expect("install the native search TextBox style");
        Self {
            query: Rc::from(""),
            dark: true,
            input: ElementRef::new(),
        }
    }

    fn update(&mut self, message: Message, _: &ComponentContext<Self>) {
        match message {
            Message::Query(query) => self.query = query,
            Message::Clear => {
                self.query = Rc::from("");
                let _ = self.input.request_focus();
            }
            Message::Find => {
                let _ = self.input.request_focus();
            }
            Message::Theme => self.dark = !self.dark,
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        cx.window_visuals(
            WindowVisuals::new()
                .client_size(720.0, 520.0)
                .theme(if self.dark {
                    WindowTheme::Dark
                } else {
                    WindowTheme::Light
                }),
        );
        let sender = cx.sender();
        let has_query = !self.query.is_empty();
        let keys = RoutedCallback::new(move |event: KeyEventInfo| {
            if event.key == VirtualKey::F && event.modifiers.contains(InputModifiers::CONTROL) {
                sender.send(Message::Find)
            } else if event.key == VirtualKey::ESCAPE && has_query {
                sender.send(Message::Clear)
            } else {
                false
            }
        });
        let search = Grid::new()
            .automation_id("search-box")
            .width(374.0)
            .height(32.0)
            .horizontal_alignment(HorizontalAlignment::Left)
            .children((
                TextBox::new()
                    .automation_id("search-input")
                    .automation_name("Search processes")
                    .element_ref(&self.input)
                    .text(&self.query)
                    .placeholder_text("Type a name, publisher, or PID to search")
                    .on_text_changed(cx.callback(Message::Query)),
                TextBlock::new()
                    .width(40.0)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .vertical_alignment(VerticalAlignment::Center)
                    .text_alignment(TextAlignment::Center)
                    .font_family("Segoe Fluent Icons")
                    .text("\u{e721}")
                    .foreground(ThemeBrush::PrimaryText),
            ));
        let query = self.query.trim().to_lowercase();
        let matches: Vec<_> = PROCESSES
            .iter()
            .filter(|process| {
                query.is_empty()
                    || process.name.to_lowercase().contains(&query)
                    || process.publisher.to_lowercase().contains(&query)
                    || process.pid.to_string().contains(&query)
            })
            .collect();
        let mut rows: Vec<View> = matches
            .iter()
            .map(|process| {
                Grid::new()
                    .columns([
                        GridLength::Star(1.0),
                        GridLength::Star(1.3),
                        GridLength::Pixel(64.0),
                    ])
                    .children((
                        TextBlock::new().text(process.name),
                        TextBlock::new().grid_column(1).text(process.publisher),
                        TextBlock::new()
                            .grid_column(2)
                            .text(process.pid.to_string()),
                    ))
                    .into()
            })
            .collect();
        if rows.is_empty() {
            rows.push(TextBlock::new().text("No matching processes").into());
        }
        let content = Border::new()
            .background(ThemeBrush::SolidBackground)
            .padding(32.0)
            .on_preview_key_down(keys)
            .content(
                StackPanel::new().spacing(20.0).children((
                    search,
                    TextBlock::new().text("Ctrl+F: focus search · Esc: clear · Tab: leave search"),
                    Button::new()
                        .automation_id("theme-toggle")
                        .content("Switch light / dark")
                        .on_click(cx.callback(|_| Message::Theme)),
                    TextBlock::new().text(format!(
                        "{} of {} processes (sample data)",
                        matches.len(),
                        PROCESSES.len()
                    )),
                    StackPanel::new().spacing(16.0).children(rows),
                )),
            );
        cx.window_frame("Windows search · windows-reactor scratchpad", content)
    }
}

fn main() {
    App::run_component::<SearchBox>(()).unwrap();
}
