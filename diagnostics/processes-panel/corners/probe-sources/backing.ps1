Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Backing {
 delegate IntPtr Proc(IntPtr h,uint m,IntPtr w,IntPtr l);
 static Proc callback=DefWindowProcW;
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int cbCls,cbWnd; public IntPtr instance,icon,cursor,brush; public string menu,name; }
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex,string cls,string title,uint style,int x,int y,int w,int h,IntPtr parent,IntPtr menu,IntPtr instance,IntPtr param);
 [DllImport("user32.dll")] static extern IntPtr DefWindowProcW(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("gdi32.dll")] static extern IntPtr CreateSolidBrush(uint color);
 [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
 [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")] static extern bool UpdateWindow(IntPtr h);
 [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
 public static IntPtr Create(uint color,IntPtr after,int x,int y,int w,int height) {
  var name="CornerBacking"+color; var c=new WC { proc=callback,brush=CreateSolidBrush(color),name=name }; RegisterClassW(ref c);
  var h=CreateWindowExW(0x08000020,name,"Own corner backing",0x80000000,x,y,w,height,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
  if(h==IntPtr.Zero)throw new Exception("Create backing failed"); SetWindowPos(h,after,x,y,w,height,0x10);ShowWindow(h,4);UpdateWindow(h);return h;
 }
}
'@
