# Presses real keys, clicks, and takes pictures of windows.
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

public struct RECT { public int Left, Top, Right, Bottom; }

public static class Input {
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, int data, UIntPtr extra);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint type);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    delegate bool EachWindow(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EachWindow each, IntPtr l);
    [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr h, out int pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Point p);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint flags);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int size);

    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);

    // The window you can see. Apps also have invisible helper windows.
    public static IntPtr WindowOf(int process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            int pid; RECT r;
            GetWindowThreadProcessId(h, out pid);
            GetWindowRect(h, out r);
            if (pid == process && IsWindowVisible(h) && r.Right - r.Left > 200) found = h;
            return true;
        }, IntPtr.Zero);
        return found;
    }
    public static bool IsDown(Keys k) { return GetAsyncKeyState((int)k) < 0; }
    public static void Key(Keys k, bool down) {
        bool extended = k == Keys.Up || k == Keys.Down || k == Keys.Left || k == Keys.Right;
        keybd_event((byte)k, (byte)MapVirtualKey((uint)k, 0), (down ? 0u : 2u) | (extended ? 1u : 0u), UIntPtr.Zero);
    }
    public static void Press(Keys k, int hold) { Key(k, true); Thread.Sleep(hold); Key(k, false); }
    public static void Mouse(uint flags, int data) { mouse_event(flags, 0, 0, data, UIntPtr.Zero); }
    public static void Click(IntPtr h, int x, int y) {
        Point p = new Point(x, y);
        ClientToScreen(h, ref p);
        SetCursorPos(p.X, p.Y);
        Thread.Sleep(80);
        Mouse(2, 0); Thread.Sleep(40); Mouse(4, 0);
        Thread.Sleep(400);
    }
    public static void Front(IntPtr h) { SetWindowPos(h, IntPtr.Zero, 60, 40, 0, 0, 0x41); SetForegroundWindow(h); }
    public static void Picture(IntPtr h, string path) {
        RECT r;
        DwmGetWindowAttribute(h, 9, out r, 16);
        using (Bitmap b = new Bitmap(r.Right - r.Left, r.Bottom - r.Top)) {
            using (Graphics g = Graphics.FromImage(b)) g.CopyFromScreen(r.Left, r.Top, 0, 0, b.Size);
            b.Save(path);
        }
    }
}

// Stands in for a game: writes down every key and click it gets.
public class Game : Form {
    List<string> log = new List<string>();
    public IntPtr Window;

    public static Game Open(string title, int x) {
        Game game = null;
        ManualResetEvent ready = new ManualResetEvent(false);
        Thread thread = new Thread(() => {
            game = new Game { Text = title, StartPosition = FormStartPosition.Manual, Location = new Point(x, 400), Size = new Size(320, 220) };
            game.Shown += (s, e) => { game.Window = game.Handle; ready.Set(); };
            Application.Run(game);
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.IsBackground = true;
        thread.Start();
        ready.WaitOne();
        return game;
    }
    public string Read() {
        Thread.Sleep(150);
        lock (log) { string all = string.Join(" ", log.ToArray()); log.Clear(); return all; }
    }
    protected override void WndProc(ref Message m) {
        string e = null;
        switch (m.Msg) {
            case 0x100: case 0x104: e = "+" + (Keys)(int)m.WParam; break;
            case 0x101: case 0x105: e = "-" + (Keys)(int)m.WParam; break;
            case 0x201: case 0x203: e = "+Left"; break;
            case 0x202: e = "-Left"; break;
            case 0x204: case 0x206: e = "+Right"; break;
            case 0x205: e = "-Right"; break;
            case 0x20A: e = "Wheel"; break;
        }
        if (e != null) { lock (log) log.Add(e); return; }
        base.WndProc(ref m);
    }
}
'@
[void][Input]::SetProcessDPIAware()

# Starts Capswap with its own copy of the settings, next to the exe.
function Start-Capswap([string]$Exe, [hashtable]$Files, [string[]]$Arguments) {
    $dir = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    [void](New-Item -ItemType Directory "$dir\profiles")
    Copy-Item $Exe "$dir\Capswap.exe"
    foreach ($name in $Files.Keys) { Set-Content -Encoding ASCII "$dir\$name" $Files[$name] }
    $process = if ($Arguments) { Start-Process "$dir\Capswap.exe" -ArgumentList $Arguments -PassThru } else { Start-Process "$dir\Capswap.exe" -PassThru }
    Start-Sleep 3
    if ($process.HasExited) { throw "Capswap closed by itself, exit code $($process.ExitCode)" }
    $process
}
