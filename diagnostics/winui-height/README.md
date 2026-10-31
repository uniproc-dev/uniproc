# Native WinUI height animation

Standalone Windows App SDK sample, without windows-reactor or Guinea.
Adapted from Microsoft's code-created Storyboard example:
https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.media.animation.storyboard

The animation targets Height rather than a transform and enables dependent animation.
Add, remove or clear operations to resize the panel and the adjacent native ListView.
Select linear or cubic easing and change the duration. Change the count mid-animation
to retarget from the currently displayed height. Nonempty panels return to Auto after
completion; the numeric destination uses fixed 44-DIP rows and a three-row limit.

Build and run:

```powershell
dotnet build -c Release
Start-Process ./bin/Release/net10.0-windows10.0.26100.0/win-x64/WinUIHeight.exe
```
