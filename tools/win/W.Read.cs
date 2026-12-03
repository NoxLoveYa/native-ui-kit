using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

// Win32 READS shared by the gallery checks and the nuk-shell checks: find the windows of a process, read a title, a class,
// a rectangle, a style, a DWM attribute, and ask who the foreground window is. This half of `W` cannot change anything:
// no input injection, no cursor movement, no focus or foreground calls, no screen capture, no messages sent to a window.
//
// The other half (W.Input.cs) can do all of that. The gallery scripts (gallery/scripts, quiet and focus-free) load THIS FILE
// ONLY, so they cannot take the focus even by mistake. The nuk-shell scripts (crates/nuk-shell/scripts, which move the
// cursor and press keys) load both and refuse to run without -AllowFocus. tools/win/common.ps1 does the loading.
public static partial class W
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
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int size);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int size);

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

    // x, y, w, h of the window rectangle, physical px
    public static int[] WinRect(IntPtr h) { RECT r; GetWindowRect(h, out r); return new[] { r.L, r.T, r.R - r.L, r.B - r.T }; }
    public static int[] Rect(IntPtr h) { return WinRect(h); }
    // x, y, w, h of the visible frame (DWMWA_EXTENDED_FRAME_BOUNDS = 9), physical px
    public static int[] Frame(IntPtr h)
    {
        RECT r; DwmGetWindowAttribute(h, 9, out r, Marshal.SizeOf(typeof(RECT)));
        return new[] { r.L, r.T, r.R - r.L, r.B - r.T };
    }
    // x, y (screen) and w, h of the client area, physical px
    public static int[] ClientRectScreen(IntPtr h)
    {
        RECT c; GetClientRect(h, out c); POINT p = new POINT { X = 0, Y = 0 }; ClientToScreen(h, ref p);
        return new[] { p.X, p.Y, c.R - c.L, c.B - c.T };
    }

    public static long Style(IntPtr h) { return GetWindowLongPtr(h, -16).ToInt64(); }
    public static long ExStyle(IntPtr h) { return GetWindowLongPtr(h, -20).ToInt64(); }
    public static bool HasNoActivate(IntPtr h) { return (ExStyle(h) & 0x08000000L) != 0; }   // WS_EX_NOACTIVATE
    // Is this window the foreground window? A read, never a change.
    public static bool IsForeground(IntPtr h) { return GetForegroundWindow() == h; }
    public static int DwmInt(IntPtr h, int attr) { int v; int hr = DwmGetWindowAttribute(h, attr, out v, 4); return hr == 0 ? v : -9999; }
}
