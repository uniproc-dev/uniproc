Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CompactNative {
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr GetWindowLongPtr(IntPtr window, int index);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool PostMessage(IntPtr window, uint message, UIntPtr wParam, IntPtr lParam);
}
'@

function Close-CompactWindow([IntPtr]$Handle) {
    if (![CompactNative]::PostMessage($Handle, 0x10, [UIntPtr]::Zero, [IntPtr]::Zero)) {
        throw 'Could not close the test panel'
    }
}
