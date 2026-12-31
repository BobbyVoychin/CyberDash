// What checks/after-change.ps1 and checks/trial.ps1 need of Windows. In the C# of Windows PowerShell 5.1.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Net;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Trial
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Start { public int cb; public string a, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, r; public IntPtr r2, i, o, e; }
    [StructLayout(LayoutKind.Sequential)]
    struct Started { public IntPtr process, thread; public int id, thread_id; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktopW(string name, IntPtr a, IntPtr b, int flags, uint access, IntPtr c);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string app, StringBuilder line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr env, string folder, ref Start s, out Started p);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out int code);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h, uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

    [StructLayout(LayoutKind.Sequential)]
    struct Limits { public long a, b; public uint flags; public UIntPtr c, d; public uint e; public UIntPtr f; public uint g, h; public ulong i, j, k, l, m, n; public UIntPtr o, p, q, r; }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateJobObjectW(IntPtr a, string name);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr job, int kind, ref Limits limits, int size);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
    [DllImport("kernel32.dll")] static extern uint ResumeThread(IntPtr thread);

    /// Runs a program on a desktop of its own that nobody sees, so it opens no window over the
    /// user's work and takes no typing away. Ends it when it takes too long, and in any case ends
    /// all that it started.
    public static int RunUnseen(string line, string folder, uint seconds)
    {
        string name = "CyberDashTrial" + System.Diagnostics.Process.GetCurrentProcess().Id;
        IntPtr desktop = CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
        if (desktop == IntPtr.Zero) throw new Win32Exception();
        IntPtr job = CreateJobObjectW(IntPtr.Zero, null);
        try
        {
            Limits limits = new Limits(); limits.flags = 0x2000;
            if (!SetInformationJobObject(job, 9, ref limits, Marshal.SizeOf(limits))) throw new Win32Exception();
            Start s = new Start(); Started p;
            s.cb = Marshal.SizeOf(s); s.desktop = "WinSta0\\" + name;
            if (!CreateProcessW(null, new StringBuilder(line), IntPtr.Zero, IntPtr.Zero, false, 0x08000004, IntPtr.Zero, folder, ref s, out p)) throw new Win32Exception();
            int code = -1;
            if (!AssignProcessToJobObject(job, p.process)) { int why = Marshal.GetLastWin32Error(); TerminateProcess(p.process, 1); throw new Win32Exception(why); }
            ResumeThread(p.thread);
            if (WaitForSingleObject(p.process, seconds * 1000) == 0) GetExitCodeProcess(p.process, out code); else TerminateProcess(p.process, 1);
            CloseHandle(p.thread); CloseHandle(p.process);
            return code;
        }
        finally { CloseHandle(job); CloseDesktop(desktop); }
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string kind, string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int id);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr answer);
    [DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr process, int kind);

    public static IntPtr Window(int id, string title)
    {
        IntPtr h = IntPtr.Zero;
        while ((h = FindWindowExW(IntPtr.Zero, h, "CyberDash", title)) != IntPtr.Zero)
        {
            int owner; GetWindowThreadProcessId(h, out owner);
            if (owner == id) return h;
        }
        return IntPtr.Zero;
    }

    /// False when the program does not answer, or not in time.
    public static bool Answers(IntPtr h, uint ms) { IntPtr a; return SendMessageTimeoutW(h, 0, IntPtr.Zero, IntPtr.Zero, 0, ms, out a) != IntPtr.Zero; }

    [DllImport("iphlpapi.dll")] static extern int GetExtendedTcpTable(IntPtr table, ref int size, bool order, int family, int kind, int zero);
    [DllImport("iphlpapi.dll")] static extern int GetExtendedUdpTable(IntPtr table, ref int size, bool order, int family, int kind, int zero);
    delegate int Table(IntPtr table, ref int size, bool order, int family, int kind, int zero);

    /// The connections and open ports of these programs now, as "id kind address port".
    /// False when Windows did not say.
    static bool Look(HashSet<int> ids, HashSet<string> found)
    {
        bool all = true;
        for (int which = 0; which < 4; which++)
        {
            bool tcp = which < 2, six = which % 2 == 1;
            Table ask = tcp ? (Table)GetExtendedTcpTable : GetExtendedUdpTable;
            int size = 0, family = six ? 23 : 2, kind = tcp ? 5 : 1;
            ask(IntPtr.Zero, ref size, false, family, kind, 0);
            size += 8192;
            IntPtr m = Marshal.AllocHGlobal(size);
            try
            {
                if (ask(m, ref size, false, family, kind, 0) != 0) { all = false; continue; }
                int n = Marshal.ReadInt32(m), row = tcp ? (six ? 56 : 24) : (six ? 28 : 12), owner = tcp ? (six ? 52 : 20) : (six ? 24 : 8);
                for (int i = 0; i < n; i++)
                {
                    IntPtr r = new IntPtr(m.ToInt64() + 4 + i * row);
                    int id = Marshal.ReadInt32(r, owner);
                    if (!ids.Contains(id)) continue;
                    if (!tcp) { found.Add(id + " open UDP"); continue; }
                    bool open = Marshal.ReadInt32(r, six ? 48 : 0) == 2;
                    byte[] to = new byte[six ? 16 : 4];
                    Marshal.Copy(new IntPtr(r.ToInt64() + (six ? 24 : 12)), to, 0, to.Length);
                    int port = Marshal.ReadInt32(r, six ? 44 : 16);
                    port = (port & 0xff) << 8 | port >> 8 & 0xff;
                    found.Add(open ? id + " open TCP" : id + " to " + new IPAddress(to) + " " + port);
                }
            }
            finally { Marshal.FreeHGlobal(m); }
        }
        return all;
    }

    static readonly HashSet<int> watched = new HashSet<int>();
    static readonly HashSet<string> seen = new HashSet<string>();
    static int looks;

    /// Looks some 50 times a second, since most connections are over in a moment.
    public static void Watch()
    {
        Thread t = new Thread(delegate () { while (true) { lock (seen) { if (Look(watched, seen)) looks++; } Thread.Sleep(20); } });
        t.IsBackground = true; t.Start();
    }
    public static void Add(int id) { lock (seen) watched.Add(id); }
    public static int Looks { get { return looks; } }
    public static string[] Seen(int id) { lock (seen) { List<string> all = new List<string>(); foreach (string s in seen) if (s.StartsWith(id + " ")) all.Add(s.Substring(s.IndexOf(' ') + 1)); return all.ToArray(); } }
}
