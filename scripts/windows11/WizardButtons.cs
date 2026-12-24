// UI regression test for the packaged Inno Setup wizard in a disposable VM.
// Enumerate only the tested launcher's threads and direct child process.
// TNewButton does not consistently provide UI Automation's Invoke pattern.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Text;
using System.Runtime.InteropServices;

public static class WizardButtons {
    private delegate bool EnumCallback(IntPtr hwnd, IntPtr state);
    [DllImport("user32.dll")] private static extern bool EnumThreadWindows(int tid, EnumCallback callback, IntPtr state);
    [DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr parent, EnumCallback callback, IntPtr state);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int id);
    [DllImport("user32.dll")] private static extern bool IsWindowEnabled(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetClassName(IntPtr hwnd, StringBuilder buf, int cap);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetWindowText(IntPtr hwnd, StringBuilder buf, int cap);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, IntPtr wparam, StringBuilder buf, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] private static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr wparam, IntPtr lparam);

    private static string Caption(IntPtr hwnd, int owner) {
        int id;
        GetWindowThreadProcessId(hwnd, out id);
        if (owner != id || !IsWindowEnabled(hwnd) || !IsWindowVisible(hwnd)) return "";
        var buf = new StringBuilder(128);
        GetClassName(hwnd, buf, buf.Capacity);
        string cls = buf.ToString();
        if (cls != "TNewButton" && cls != "TButton" && cls != "Button") return "";
        IntPtr length;
        buf.Clear();
        SendMessageTimeout(hwnd, 0x000D /* WM_GETTEXT */, (IntPtr)buf.Capacity, buf, 2, 500, out length);
        return buf.ToString().Replace("&", "").Trim(' ', '<', '>', '\t', '\r', '\n');
    }

    public static Dictionary<string,IntPtr> Read(int owner) {
        var found = new Dictionary<string,IntPtr>();
        using (var proc = Process.GetProcessById(owner)) {
            foreach (ProcessThread thread in proc.Threads) {
                EnumThreadWindows(thread.Id, (dialog, ignored) => {
                    if (!IsWindowEnabled(dialog) || !IsWindowVisible(dialog)) return true;
                    var title = new StringBuilder(256);
                    GetWindowText(dialog, title, title.Capacity);
                    if (title.Length == 0) return true;
                    EnumChildWindows(dialog, (button, arg) => {
                        string name = Caption(button, owner);
                        if (name.Length > 0) found[name] = button;
                        return true;
                    }, IntPtr.Zero);
                    return true;
                }, IntPtr.Zero);
            }
        }
        return found;
    }

    public static bool Click(int owner, IntPtr button, string label) {
        return label.Length > 0 && Caption(button, owner) == label &&
            PostMessage(button, 0x00F5 /* BM_CLICK */, IntPtr.Zero, IntPtr.Zero);
    }
}
