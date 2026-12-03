using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

// FOCUS-TAKING half of `W`: it moves the cursor, presses keys and mouse buttons, sets the foreground window, sends
// messages to windows and reads the screen. Only the nuk-shell manual-check scripts load it, and they refuse to run
// without -AllowFocus. NEVER load this file from a script that must stay quiet (the gallery scripts do not; they get
// the read-only half, W.Read.cs, alone). Do not run these scripts while the owner may be in a fullscreen game.
public static partial class W
{
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr e);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);

    // keep a window above the user's own windows without taking focus (SWP_NOMOVE|NOSIZE|NOACTIVATE)
    public static void Topmost(IntPtr h) { SetWindowPos(h, new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010); SetWindowPos(h, IntPtr.Zero, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010); }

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

    // mean R,G,B of a bitmap region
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
