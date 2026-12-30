# Window observer for bench-explorer.mjs: reads line-delimited JSON commands, writes JSON lines.
# Both apps are measured the same way: capture continuously, then find when the list matches the
# final frame.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Console]::InputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Text; using System.Threading; using System.Runtime.InteropServices;
public static class Win {
  public delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, Each e, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Box r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint flags);
  [DllImport("kernel32.dll")] static extern void GetSystemTimePreciseAsFileTime(out long t);
  public struct Box { public int L, T, R, B; }
  /// Unix time in ms, on the same epoch as Date.now() in Node.
  public static double Now() { long t; GetSystemTimePreciseAsFileTime(out t); return t / 10000.0 - 11644473600000.0; }
  static string Class(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  public static List<IntPtr> Tops() { var l = new List<IntPtr>(); EnumWindows((h, x) => { if (IsWindowVisible(h)) l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static bool Is(IntPtr h, string name) { return Class(h) == name; }
  /// File Explorer's list area, relative to the window corner.
  public static int[] List(IntPtr top) {
    int[] found = null; Box w; GetWindowRect(top, out w);
    EnumChildWindows(top, (h, x) => { Box r; if (Class(h) == "SHELLDLL_DefView" && IsWindowVisible(h)) { GetWindowRect(h, out r); if (found == null || r.R - r.L > found[2]) found = new[] { r.L - w.L, r.T - w.T, r.R - r.L, r.B - r.T }; } return true; }, IntPtr.Zero);
    return found;
  }
}
/// Captures a window on its own thread until the image has been still long enough.
public class Watcher {
  class Shot { public double At; public int W, H; public byte[] Gray; }
  readonly List<Shot> shots = new List<Shot>(); readonly Thread thread; volatile bool stop; IntPtr window;
  public Watcher(IntPtr h) { window = h; thread = new Thread(Run) { IsBackground = true }; thread.Start(); }
  public int Count { get { lock (shots) return shots.Count; } }
  void Run() {
    Bitmap b = null; Graphics g = null;
    while (!stop) {
      Win.Box r; Win.GetWindowRect(window, out r); int w = r.R - r.L, h = r.B - r.T;
      if (w < 200 || h < 200) { Thread.Sleep(1); continue; }
      if (b == null || b.Width != w || b.Height != h) { b = new Bitmap(w, h, PixelFormat.Format32bppRgb); g = Graphics.FromImage(b); }
      var dc = g.GetHdc(); Win.PrintWindow(window, dc, 2); g.ReleaseHdc(dc);
      double at = Win.Now(); // taken after the capture: never reports earlier than reality
      var d = b.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
      var line = new byte[d.Stride]; var gray = new byte[(w / 2) * (h / 2)];
      for (int y = 0; y < h / 2; y++) { Marshal.Copy(d.Scan0 + y * 2 * d.Stride, line, 0, line.Length); for (int x = 0; x < w / 2; x++) gray[y * (w / 2) + x] = (byte)((line[x * 8] + line[x * 8 + 1] * 2 + line[x * 8 + 2]) / 4); }
      b.UnlockBits(d);
      lock (shots) shots.Add(new Shot { At = at, W = w / 2, H = h / 2, Gray = gray });
    }
  }
  /// Final image, to see why a measurement failed. List area only.
  void Dump(int[] r) {
    if (shots.Count == 0) return; var s = shots[shots.Count - 1]; int w = Math.Min(r[2] / 2, s.W - r[0] / 2), h = Math.Min(r[3] / 2, s.H - r[1] / 2); if (w < 1 || h < 1) return;
    using (var b = new Bitmap(w, h)) { for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) { int v = s.Gray[(y + r[1] / 2) * s.W + x + r[0] / 2]; b.SetPixel(x, y, Color.FromArgb(v, v, v)); } b.Save(System.IO.Path.Combine(System.IO.Path.GetTempPath(), "sfe-bench-loi.png")); }
  }
  static double Same(Shot a, Shot end, List<int> ink) { if (a.W != end.W || a.H != end.H) return 0; int n = 0; foreach (int i in ink) if (Math.Abs(a.Gray[i] - end.Gray[i]) <= 24) n++; return ink.Count == 0 ? 0 : (double)n / ink.Count; }
  static List<int> Ink(Shot s, int[] r) {
    var count = new int[256]; var all = new List<int>();
    for (int y = r[1] / 2; y < Math.Min(s.H, (r[1] + r[3]) / 2); y++) for (int x = r[0] / 2; x < Math.Min(s.W, (r[0] + r[2]) / 2); x++) { int i = y * s.W + x; all.Add(i); count[s.Gray[i]]++; }
    int back = 0; for (int i = 1; i < 256; i++) if (count[i] > count[back]) back = i;
    return all.FindAll(i => Math.Abs(s.Gray[i] - back) > 40);
  }
  /// Pixels that changed between the first and final images.
  static List<int> Changed(Shot a, Shot b, int[] r) {
    var all = new List<int>(); if (a.W != b.W || a.H != b.H) return all;
    for (int y = r[1] / 2; y < Math.Min(b.H, (r[1] + r[3]) / 2); y++) for (int x = r[0] / 2; x < Math.Min(b.W, (r[0] + r[2]) / 2); x++) { int i = y * b.W + x; if (Math.Abs(a.Gray[i] - b.Gray[i]) > 40) all.Add(i); }
    return all;
  }
  /// Waits until area `r` is still for `quiet` ms with at least `ink` text pixels, then returns when it reached 95% of the final image.
  /// For an already open window (`changed`), the changed pixels must also reach 95%, and some must have changed.
  public string Finish(int[] r, double quiet, double most, int ink, bool changed) {
    double from = Win.Now(); double at = -1; int n = 0; List<int> marks = null, diff = null;
    while (Win.Now() - from < most) {
      Thread.Sleep(100); List<Shot> now; lock (shots) now = new List<Shot>(shots); if (now.Count < 3) continue;
      var end = now[now.Count - 1]; marks = Ink(end, r); if (marks.Count < ink) continue;
      if (changed) { diff = Changed(now[0], end, r); if (diff.Count < 60) continue; }
      int i = now.Count - 1; while (i > 0 && Same(now[i - 1], end, marks) >= 0.95 && (diff == null || Same(now[i - 1], end, diff) >= 0.95)) i--;
      at = now[i].At; n = now.Count; if (end.At - Math.Max(at, from) >= quiet) break; at = -1;
    }
    stop = true; thread.Join();
    if (at < 0) Dump(r);
    double gap = shots.Count > 1 ? (shots[shots.Count - 1].At - shots[0].At) / (shots.Count - 1) : 0;
    return string.Format(System.Globalization.CultureInfo.InvariantCulture, "{{\"at\":{0:F1},\"shots\":{1},\"gapMs\":{2:F1},\"ink\":{3},\"region\":[{4}]}}", at, n, gap, marks == null ? 0 : marks.Count, string.Join(",", r));
  }
}
'@
[void][Win]::SetProcessDPIAware()
$shell = New-Object -ComObject Shell.Application
$watch = $null
$opened = @{}
function Get-Folder($hwnd) {
    # A freshly closed window may still appear in the list and error when queried.
    foreach ($w in @($shell.Windows())) { try { if ($w.HWND -eq $hwnd) { return $w } } catch { } }
}
# On a freshly opened window, the list area may not be created or laid out yet.
function Get-List($hwnd) {
    for ($i = 0; $i -lt 100; $i++) {
        $was = "$r"; $r = [Win]::List([IntPtr]$hwnd)
        if ($r -and $r[2] -gt 300 -and $r[3] -gt 300 -and "$r" -eq $was) { return $r }
        Start-Sleep -Milliseconds 100
    }
    throw 'Không thấy vùng danh sách'
}
function Send-Reply($value) { [Console]::Out.WriteLine((ConvertTo-Json -Compress $value)); [Console]::Out.Flush() }

while ($line = [Console]::In.ReadLine()) {
    $c = $line | ConvertFrom-Json
    try {
        switch ($c.do) {
            'open' {
                $before = [Win]::Tops()
                $info = New-Object Diagnostics.ProcessStartInfo $c.exe, $c.args
                $info.UseShellExecute = $false
                $from = [Win]::Now()
                $process = [Diagnostics.Process]::Start($info)
                $hwnd = $null
                while (-not $hwnd -and [Win]::Now() - $from -lt 20000) {
                    foreach ($h in [Win]::Tops()) {
                        if ($before.Contains($h)) { continue }
                        $box = New-Object Win+Box; [void][Win]::GetWindowRect($h, [ref]$box)
                        if ($box.R - $box.L -lt 200 -or $box.B - $box.T -lt 200) { continue }
                        $owner = 0; [void][Win]::GetWindowThreadProcessId($h, [ref]$owner)
                        if (($c.class -and [Win]::Is($h, $c.class)) -or (-not $c.class -and $owner -eq $process.Id)) { $hwnd = $h; break }
                    }
                }
                $script:watch = New-Object Watcher $hwnd
                $seen = [Win]::Now()
                $owner = 0; [void][Win]::GetWindowThreadProcessId($hwnd, [ref]$owner)
                $opened[[int64]$hwnd] = $true
                Send-Reply @{ hwnd = [int64]$hwnd; pid = $owner; from = $from; windowMs = $seen - $from }
            }
            'size' { [void][Win]::SetWindowPos([IntPtr]$c.hwnd, [IntPtr]::Zero, $c.x, $c.y, $c.w, $c.h, 0x14); Send-Reply @{ ok = $true } }
            'rect' { $r = New-Object Win+Box; [void][Win]::GetWindowRect([IntPtr]$c.hwnd, [ref]$r); Send-Reply @{ x = $r.L; y = $r.T; w = $r.R - $r.L; h = $r.B - $r.T; list = [Win]::List([IntPtr]$c.hwnd) } }
            'watch' { $script:watch = New-Object Watcher ([IntPtr]$c.hwnd); while ($watch.Count -lt 2) { Start-Sleep -Milliseconds 5 }; Send-Reply @{ ok = $true } }
            'go' { $folder = Get-Folder $c.hwnd; $from = [Win]::Now(); $folder.Navigate2($c.to); Send-Reply @{ from = $from } }
            'sort' { $view = (Get-Folder $c.hwnd).Document; $from = [Win]::Now(); $view.SortColumns = $c.by; Send-Reply @{ from = $from } }
            # Same as typing into the window's search box. PrintWindow cannot capture the search results pane,
            # so query UI Automation until a row named `name` appears.
            'find' {
                $all = [Windows.Automation.AutomationElement]
                $row = New-Object Windows.Automation.AndCondition (New-Object Windows.Automation.PropertyCondition $all::ControlTypeProperty, ([Windows.Automation.ControlType]::ListItem)), (New-Object Windows.Automation.PropertyCondition $all::NameProperty, $c.name)
                $class = New-Object Windows.Automation.PropertyCondition $all::ClassNameProperty, 'UIItemsView'
                $window = $all::FromHandle([IntPtr]$c.hwnd)
                $folder = Get-Folder $c.hwnd
                $from = [Win]::Now(); $folder.Document.FilterView($c.text)
                $at = -1
                while ($at -lt 0 -and [Win]::Now() - $from -lt 40000) {
                    try { $list = $window.FindFirst('Descendants', $class); if ($folder.LocationName -eq $c.text -and $list -and $list.FindFirst('Children', $row)) { $at = [Win]::Now() } } catch { }
                    if ($at -lt 0) { Start-Sleep -Milliseconds 30 }
                }
                Send-Reply @{ from = $from; at = $at }
            }
            'finish' { $r = if ($c.region) { [int[]]$c.region } else { Get-List $c.hwnd }; $r[2] = [Math]::Min($r[2], $c.w); $r[3] = [Math]::Min($r[3], $c.h); [Console]::Out.WriteLine($watch.Finish($r, $c.quiet, $c.most, $c.ink, [bool]$c.changed)) ; [Console]::Out.Flush() }
            # Leave no stray windows behind even if a run fails midway.
            'end' { foreach ($hwnd in @($opened.Keys)) { $left = Get-Folder $hwnd; if ($left) { $left.Quit() } }; Send-Reply @{ ok = $true } }
            # Only close windows opened by this script.
            'close' { if ($opened[[int64]$c.hwnd]) { (Get-Folder $c.hwnd).Quit() }; Send-Reply @{ ok = $true } }
        }
    } catch { Send-Reply @{ error = "$_ $($_.ScriptStackTrace)" } }
}
