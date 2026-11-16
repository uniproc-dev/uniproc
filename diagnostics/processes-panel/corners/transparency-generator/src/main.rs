fn main() {
    let output = std::env::args().nth(1).expect("output path");
    windows_bindgen::builder()
        .input("C:/Users/ignat/.nuget/packages/microsoft.windowsappsdk.interactiveexperiences/2.1.6/metadata/10.0.18362.0")
        .input_default()
        .minimal()
        .dead_code()
        .output(output)
        .filters([
            "Microsoft.UI.Composition.ICompositionSupportsSystemBackdrop",
            "Windows.UI.Composition.Compositor::CreateColorBrush",
            "Windows.UI.Composition.CompositionColorBrush::Color",
            "Windows.System.DispatcherQueue::GetForCurrentThread",
        ])
        .write();
}
