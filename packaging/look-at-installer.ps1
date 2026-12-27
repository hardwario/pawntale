# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs the game as a person does, with a click on every page. Takes a picture of each page and makes sure that nothing to
# click is without a text. In 1.0.0, the checkbox for the icon on the desktop had none in Czech.
# Usage: packaging\look-at-installer.ps1 <setup.exe> <folder for pictures> [number of the language: 1033 English, 1029 Czech]
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Pictures, [int]$Language = 1033)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace Win -Name Api -UsingNamespace System.Collections.Generic, System.Text -MemberDefinition '
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    delegate bool Visit(IntPtr window, IntPtr nothing);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr window, Visit visit, IntPtr nothing);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint what, IntPtr size, StringBuilder text);
    [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr window, int index);
    [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint what, IntPtr a, IntPtr b);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr canvas, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    public static string Text(IntPtr window) { var s = new StringBuilder(2000); SendMessage(window, 0x0D, (IntPtr)s.Capacity, s); return s.ToString(); }
    public static IntPtr[] Buttons(IntPtr window) {
        var all = new List<IntPtr>();
        EnumChildWindows(window, (w, _) => {
            var name = new StringBuilder(100);
            GetClassName(w, name, 100);
            if (name.ToString() == "Button" && IsWindowVisible(w)) all.Add(w);
            return true;
        }, IntPtr.Zero);
        return all.ToArray();
    }'
$null = [Win.Api]::SetProcessDpiAwarenessContext([IntPtr]-4)
$command, $check = 0x111, 0xF1
$kinds = @{ 0 = "button"; 1 = "button"; 2 = "checkbox"; 3 = "checkbox"; 4 = "choice"; 7 = "frame"; 9 = "choice" }

function Save-Picture($Window, [string]$File) {
    $r = New-Object Win.Api+Rect
    $null = [Win.Api]::GetWindowRect($Window, [ref]$r)
    $picture = New-Object Drawing.Bitmap ($r.Right - $r.Left), ($r.Bottom - $r.Top)
    $canvas = [Drawing.Graphics]::FromImage($picture)
    $where = $canvas.GetHdc()
    $null = [Win.Api]::PrintWindow($Window, $where, 2)
    $canvas.ReleaseHdc($where)
    $picture.Save($File, [Drawing.Imaging.ImageFormat]::Png)
}

function Get-Buttons($Window) {
    @([Win.Api]::Buttons($Window) | ForEach-Object {
        [pscustomobject]@{ Window = $_; Id = [Win.Api]::GetDlgCtrlID($_); Kind = $kinds[[Win.Api]::GetWindowLong($_, -16) -band 15]; Text = [Win.Api]::Text($_) }
    })
}

New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
$p = Start-Process $Setup "/LANG=$Language" -PassThru
$pages = @()
$end = (Get-Date).AddMinutes(3)
while (-not $p.HasExited) {
    if ((Get-Date) -gt $end) {
        if ($p.MainWindowHandle -ne 0) { Save-Picture $p.MainWindowHandle (Join-Path $Pictures "stuck.png") }
        $p.Kill()
        throw "the installer takes too long after the pages: $($pages -join ' | ')"
    }
    Start-Sleep -Milliseconds 700
    $p.Refresh()
    if ($p.HasExited -or $p.MainWindowHandle -eq 0) { continue }
    $before = Get-Buttons $p.MainWindowHandle | Out-String
    Start-Sleep -Milliseconds 400
    if ($p.HasExited) { continue }
    $buttons = @(Get-Buttons $p.MainWindowHandle)
    if (($buttons | Out-String) -ne $before) { continue } # It is still drawing the page, and a text may come a moment later.
    $next = $buttons | Where-Object Id -eq 1 | Select-Object -First 1
    if (-not $next -or -not [Win.Api]::IsWindowEnabled($next.Window)) { continue } # It is still copying files.
    $page = "$($pages.Count + 1)-$($next.Text -replace '[^\p{L}]')"
    Save-Picture $p.MainWindowHandle (Join-Path $Pictures "$page.png")
    foreach ($b in $buttons | Where-Object Kind -ne "frame") {
        "$page  $($b.Kind)  '$($b.Text)'"
        if (-not $b.Text.Trim()) { $p.Kill(); throw "a $($b.Kind) has no text on page $page" }
    }
    # The last page has two checkboxes. The first one starts the game, and the test does that later, in its own way.
    $boxes = @($buttons | Where-Object Kind -eq "checkbox")
    if ($boxes.Count -eq 2) { $null = [Win.Api]::PostMessage($boxes[0].Window, $check, 0, 0) }
    if ($pages.Count -gt 8) { $p.Kill(); throw "it goes round in circles: $($pages -join ' | ')" }
    $pages += $page
    # What the button tells its window after a click. A simulated click gets lost if the window is not in front.
    $null = [Win.Api]::PostMessage($p.MainWindowHandle, $command, 1, $next.Window)
}
if ($pages.Count -lt 4) { throw "there were only these pages: $($pages -join ' | ')" }
if (-not (Test-Path (Join-Path ([Environment]::GetFolderPath("Desktop")) "Pawntale.lnk"))) { throw "there is no icon on the desktop" }
"Installed by hand: $($pages -join ' | ')"
