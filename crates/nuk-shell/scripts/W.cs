using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;

public static class W
{
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }

    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder sb, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder sb, int n);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr e);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int size);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);

    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    // keep a window above the user's own windows without taking focus (SWP_NOMOVE|NOSIZE|NOACTIVATE)
    public static void Topmost(IntPtr h) { SetWindowPos(h, new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010); SetWindowPos(h, IntPtr.Zero, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010); }

    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
    public static long Style(IntPtr h) { return GetWindowLongPtr(h, -16).ToInt64(); }
    public static long ExStyle(IntPtr h) { return GetWindowLongPtr(h, -20).ToInt64(); }

    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);

    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int size);
    public static int DwmInt(IntPtr h, int attr) { int v; int hr = DwmGetWindowAttribute(h, attr, out v, 4); return hr == 0 ? v : -9999; }

    static W() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }
    public static void Init() { }

    public static List<IntPtr> Windows(uint pid, bool onlyVisible)
    {
        var res = new List<IntPtr>();
        EnumWindows((h, l) =>
        {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == pid && (!onlyVisible || IsWindowVisible(h))) res.Add(h);
            return true;
        }, IntPtr.Zero);
        return res;
    }
    public static List<IntPtr> AllTop()
    {
        var res = new List<IntPtr>();
        EnumWindows((h, l) => { res.Add(h); return true; }, IntPtr.Zero);
        return res;
    }
    public static string Title(IntPtr h) { var sb = new StringBuilder(256); GetWindowText(h, sb, 256); return sb.ToString(); }
    public static string Class(IntPtr h) { var sb = new StringBuilder(256); GetClassName(h, sb, 256); return sb.ToString(); }
    public static uint Pid(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }

    // x, y, w, h of the visible frame (DWMWA_EXTENDED_FRAME_BOUNDS = 9), physical px
    public static int[] Frame(IntPtr h)
    {
        RECT r; DwmGetWindowAttribute(h, 9, out r, Marshal.SizeOf(typeof(RECT)));
        return new[] { r.L, r.T, r.R - r.L, r.B - r.T };
    }
    public static int[] WinRect(IntPtr h) { RECT r; GetWindowRect(h, out r); return new[] { r.L, r.T, r.R - r.L, r.B - r.T }; }
    public static int[] ClientRectScreen(IntPtr h)
    {
        RECT c; GetClientRect(h, out c); POINT p = new POINT { X = 0, Y = 0 }; ClientToScreen(h, ref p);
        return new[] { p.X, p.Y, c.R - c.L, c.B - c.T };
    }

    public static int HitTest(IntPtr h, int sx, int sy)
    {
        long lp = ((long)(uint)(sy & 0xffff) << 16) | (long)(uint)(sx & 0xffff);
        return (int)SendMessage(h, 0x84, IntPtr.Zero, new IntPtr(lp)).ToInt64();
    }

    public static Bitmap Cap(int x, int y, int w, int h)
    {
        var bmp = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp)) g.CopyFromScreen(x, y, 0, 0, new Size(w, h), CopyPixelOperation.SourceCopy);
        return bmp;
    }
    public static void Shot(string path, int x, int y, int w, int h)
    {
        using (var b = Cap(x, y, w, h)) b.Save(path, ImageFormat.Png);
    }

    // mean R,G,B,A and luminance of a bitmap region
    public static double[] Mean(Bitmap b, int x, int y, int w, int h)
    {
        double r = 0, g = 0, bl = 0; long n = 0;
        for (int j = y; j < y + h; j++) for (int i = x; i < x + w; i++) { var c = b.GetPixel(i, j); r += c.R; g += c.G; bl += c.B; n++; }
        return new[] { r / n, g / n, bl / n };
    }
    public static int[] Px(Bitmap b, int x, int y) { var c = b.GetPixel(x, y); return new[] { (int)c.R, (int)c.G, (int)c.B }; }

    public static void Click(int x, int y)
    {
        SetCursorPos(x, y); System.Threading.Thread.Sleep(60);
        mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40);
        mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    }
    public static void RightClick(int x, int y)
    {
        SetCursorPos(x, y); System.Threading.Thread.Sleep(60);
        mouse_event(8, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40);
        mouse_event(0x10, 0, 0, 0, UIntPtr.Zero);
    }
    public static void Down(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(60); mouse_event(2, 0, 0, 0, UIntPtr.Zero); }
    public static void Up() { mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
    public static void Key(byte vk, bool down) { keybd_event(vk, 0, down ? 0u : 2u, UIntPtr.Zero); }
}
