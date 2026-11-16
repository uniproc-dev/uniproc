Add-Type @'
using System;using System.Runtime.InteropServices;using System.Collections.Generic;
public static class CornerMonitors {
 delegate bool Callback(IntPtr monitor,IntPtr dc,IntPtr rect,IntPtr data);
 [DllImport("user32.dll")]static extern bool EnumDisplayMonitors(IntPtr dc,IntPtr clip,Callback callback,IntPtr data);
 [DllImport("shcore.dll")]static extern int GetDpiForMonitor(IntPtr monitor,int kind,out uint x,out uint y);
 public static string[] Read() {var rows=new List<string>();EnumDisplayMonitors(IntPtr.Zero,IntPtr.Zero,(m,d,r,p)=>{uint x,y;var hr=GetDpiForMonitor(m,0,out x,out y);rows.Add("monitor="+m+" effectiveDpi="+x+"x"+y+" HRESULT="+hr);return true;},IntPtr.Zero);return rows.ToArray();}
}
'@
[CornerMonitors]::Read()
