using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

// Win32 reads of the gallery checks. Deliberately tiny: it can find the windows of a process, read a title, a
// rectangle, a style and a DWM attribute, and ask who the foreground window is. It cannot change anything: no input
// injection, no cursor movement, no focus or foreground calls, no screen capture, and no UI Automation. The gallery is
// driven through its own `--control stdin` channel (gallery/src/control.rs) and takes its own window pictures.
public static class G
{
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    public delegate bool EnumProc(IntPtr h, IntPtr l);

    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder sb, int n);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int size);

    static G() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }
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
    public static string Title(IntPtr h) { var sb = new StringBuilder(256); GetWindowText(h, sb, 256); return sb.ToString(); }
    public static int[] Rect(IntPtr h) { RECT r; GetWindowRect(h, out r); return new[] { r.L, r.T, r.R - r.L, r.B - r.T }; }
    public static long ExStyle(IntPtr h) { return GetWindowLongPtr(h, -20).ToInt64(); }
    public static bool HasNoActivate(IntPtr h) { return (ExStyle(h) & 0x08000000L) != 0; }   // WS_EX_NOACTIVATE
    // Is this window the foreground window? A read, never a change.
    public static bool IsForeground(IntPtr h) { return GetForegroundWindow() == h; }
    public static int DwmInt(IntPtr h, int attr) { int v; int hr = DwmGetWindowAttribute(h, attr, out v, 4); return hr == 0 ? v : -9999; }
}
