using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media.Animation;

namespace WinUIHeight;

static class Program
{
    [STAThread]
    static void Main()
    {
        File.WriteAllText(Path.Combine(AppContext.BaseDirectory, "startup.txt"), "Main\n");
        try
        {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        Application.Start(init =>
        {
            SynchronizationContext.SetSynchronizationContext(
                new Microsoft.UI.Dispatching.DispatcherQueueSynchronizationContext(
                    Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread()));
            _ = new App();
        });
        }
        catch (Exception e)
        {
            File.WriteAllText(Path.Combine(AppContext.BaseDirectory, "startup-error.txt"), e.ToString());
        }
    }
}

public sealed partial class App : Application
{
    Window? window;

    public App()
    {
        InitializeComponent();
        UnhandledException += (_, e) => File.WriteAllText(
            Path.Combine(AppContext.BaseDirectory, "error.txt"), e.Exception.ToString());
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        window = new SampleWindow();
        window.Activate();
    }
}

sealed class SampleWindow : Window
{
    readonly Border panel;
    readonly StackPanel rows;
    readonly TextBlock status;
    readonly ComboBox easing;
    readonly Slider duration;
    Storyboard? storyboard;
    int count;

    public SampleWindow()
    {
        Title = "WinUI SDK · native Height animation";
        AppWindow.Resize(new Windows.Graphics.SizeInt32(900, 700));
        var root = (Grid)XamlReader.Load("""
            <Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                  xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
                  Padding="24" RowSpacing="12" Background="{ThemeResource ApplicationPageBackgroundThemeBrush}">
                <Grid.RowDefinitions>
                    <RowDefinition Height="Auto"/>
                    <RowDefinition Height="*"/>
                    <RowDefinition Height="Auto"/>
                </Grid.RowDefinitions>
                <StackPanel Spacing="12">
                    <TextBlock Text="Native Storyboard → Height" FontSize="22"/>
                    <StackPanel Orientation="Horizontal" Spacing="8">
                        <Button x:Name="Add" Content="Add operation"/>
                        <Button x:Name="Remove" Content="Remove operation"/>
                        <Button x:Name="Clear" Content="Clear"/>
                        <ComboBox x:Name="Easing" SelectedIndex="0" Width="180">
                            <ComboBoxItem Content="Cubic · EaseOut"/>
                            <ComboBoxItem Content="Cubic · EaseInOut"/>
                            <ComboBoxItem Content="Linear"/>
                        </ComboBox>
                    </StackPanel>
                    <StackPanel Orientation="Horizontal" Spacing="12">
                        <TextBlock Text="Duration (ms)" VerticalAlignment="Center"/>
                        <Slider x:Name="Duration" Minimum="100" Maximum="1000" Value="200" Width="220"/>
                        <TextBlock x:Name="Status" VerticalAlignment="Center"/>
                    </StackPanel>
                </StackPanel>
                <ListView x:Name="List" Grid.Row="1" BorderThickness="1"
                          BorderBrush="{ThemeResource CardStrokeColorDefaultBrush}"/>
                <Border x:Name="Panel" Grid.Row="2" Height="0" CornerRadius="8"
                        Background="{ThemeResource CardBackgroundFillColorDefaultBrush}">
                    <ScrollViewer MaxHeight="132" VerticalScrollBarVisibility="Auto"
                                  HorizontalScrollBarVisibility="Disabled" Padding="12,0">
                        <StackPanel x:Name="Rows"/>
                    </ScrollViewer>
                </Border>
            </Grid>
            """);
        Content = root;
        panel = (Border)root.FindName("Panel");
        rows = (StackPanel)root.FindName("Rows");
        status = (TextBlock)root.FindName("Status");
        easing = (ComboBox)root.FindName("Easing");
        duration = (Slider)root.FindName("Duration");
        var list = (ListView)root.FindName("List");
        list.ItemsSource = Enumerable.Range(1, 100).Select(i => $"Service {i:000}").ToArray();
        ((Button)root.FindName("Add")).Click += (_, _) => Change(Math.Min(count + 1, 5));
        ((Button)root.FindName("Remove")).Click += (_, _) => Change(Math.Max(count - 1, 0));
        ((Button)root.FindName("Clear")).Click += (_, _) => Change(0);
        status.Text = "0 operations";
    }

    void Change(int next)
    {
        if (next == count) return;
        var from = panel.ActualHeight;
        storyboard?.Stop();
        panel.Height = from;
        count = next;
        rows.Children.Clear();
        for (var i = 1; i <= count; i++)
        {
            var row = new Grid { Height = 44, ColumnSpacing = 8 };
            row.ColumnDefinitions.Add(new() { Width = GridLength.Auto });
            row.ColumnDefinitions.Add(new() { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new() { Width = GridLength.Auto });
            row.Children.Add(new FontIcon { Glyph = "\uE713", FontSize = 16, VerticalAlignment = VerticalAlignment.Center });
            var label = new TextBlock { Text = $"Test service {i}", VerticalAlignment = VerticalAlignment.Center };
            Grid.SetColumn(label, 1);
            row.Children.Add(label);
            var ring = new ProgressRing { IsActive = true, Width = 18, Height = 18 };
            Grid.SetColumn(ring, 2);
            row.Children.Add(ring);
            rows.Children.Add(row);
        }
        var target = Math.Min(count, 3) * 44.0;
        var animation = new DoubleAnimation
        {
            From = from,
            To = target,
            Duration = new Duration(TimeSpan.FromMilliseconds(duration.Value)),
            EnableDependentAnimation = true,
            EasingFunction = easing.SelectedIndex switch
            {
                0 => new CubicEase { EasingMode = EasingMode.EaseOut },
                1 => new CubicEase { EasingMode = EasingMode.EaseInOut },
                _ => null
            }
        };
        Storyboard.SetTarget(animation, panel);
        Storyboard.SetTargetProperty(animation, "Height");
        var current = new Storyboard();
        current.Children.Add(animation);
        current.Completed += (_, _) =>
        {
            if (!ReferenceEquals(storyboard, current)) return;
            panel.Height = count == 0 ? 0 : double.NaN;
            current.Stop();
            storyboard = null;
        };
        storyboard = current;
        status.Text = $"{count} operations · {duration.Value:0} ms";
        current.Begin();
    }
}
