using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;

// Win32 helpers of the gallery checks. Deliberately small: it can look at a window (find it by process, read its
// title and style, ask it to paint into a bitmap with PrintWindow, ask it to close) and nothing else. It has no
// input injection, no cursor movement, no focus or foreground calls, and never captures the screen, so a check can
// run while the owner uses something else (a fullscreen game).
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
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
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
    // Is this window (of this process) the foreground window? A read, never a change.
    public static bool IsForeground(IntPtr h) { return GetForegroundWindow() == h; }
    public static int DwmInt(IntPtr h, int attr) { int v; int hr = DwmGetWindowAttribute(h, attr, out v, 4); return hr == 0 ? v : -9999; }

    // WM_CLOSE: the same request as the close button.
    public static void Close(IntPtr h) { PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero); }

    // PW_RENDERFULLCONTENT (2): also windows drawn through DirectComposition. The window paints itself into the
    // bitmap; nothing of the screen is read.
    public static Bitmap Print(IntPtr h)
    {
        RECT r; GetWindowRect(h, out r);
        int w = r.R - r.L, ht = r.B - r.T;
        var bmp = new Bitmap(w, ht, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            IntPtr hdc = g.GetHdc();
            try { PrintWindow(h, hdc, 2); } finally { g.ReleaseHdc(hdc); }
        }
        return bmp;
    }

    public static void Save(IntPtr h, string path)
    {
        using (var b = Print(h)) b.Save(path, ImageFormat.Png);
    }

    // mean R, G, B over a region of a window picture
    public static int[] Mean(Bitmap b, int x, int y, int w, int h)
    {
        long r = 0, g = 0, bl = 0, n = 0;
        for (int j = y; j < y + h && j < b.Height; j++)
            for (int i = x; i < x + w && i < b.Width; i++) { var c = b.GetPixel(i, j); r += c.R; g += c.G; bl += c.B; n++; }
        return n == 0 ? new[] { 0, 0, 0 } : new[] { (int)(r / n), (int)(g / n), (int)(bl / n) };
    }

    public static int[] Px(Bitmap b, int x, int y) { var c = b.GetPixel(x, y); return new[] { (int)c.R, (int)c.G, (int)c.B, (int)c.A }; }
}
