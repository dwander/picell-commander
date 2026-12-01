# PicellCommander 검증 드라이버 (Windows) — 앱 창에 마우스·키 메시지를 직접 보내고(PostMessage) 화면을 찍는다.
# 진짜 커서를 움직이지 않아 사용자가 다른 창에서 일하는 중에도 돌릴 수 있다.
#
#   drive.ps1 list                                  앱 창 목록(핸들·내용 원점·크기·클로킹·항상 위)
#   drive.ps1 shot  <out.png> [x y w h]             화면 영역 캡처(기본 = 앱 창들을 덮는 영역) — 위에 다른 창이 있으면 그 창이 찍힌다
#   drive.ps1 pshot <hwnd> <out.png> [x y w h]      창 하나를 PrintWindow 로 캡처 — 가려져 있어도 된다
#   drive.ps1 down|up <hwnd> <cx> <cy>              왼쪽 단추 누름/뗌 (창 내용 좌표)
#   drive.ps1 move  <hwnd> <x1> <y1> <x2> <y2> [단계] [ms]   누른 채 이동 (창 내용 좌표 — 창 밖은 음수·넘는 값)
#   drive.ps1 smove <hwnd> <x1> <y1> <x2> <y2> [단계] [ms]   누른 채 이동 (화면 좌표 — 끌리는 창이 움직여도 맞다)
#   drive.ps1 sup   <hwnd> <sx> <sy>                화면 좌표에서 뗌
#   drive.ps1 esc   <hwnd>                          Esc
#   drive.ps1 click <hwnd> <cx> <cy> [middle]
#   drive.ps1 post  <hwnd> <msg> [wparam]           창 메시지 그대로 (예: 0x0006 0 = 비활성화, 0x0010 = 닫기)
#
# ⚠ 누름 메시지를 받은 창은 GPUI 가 SetCapture 로 **진짜 마우스**를 붙잡는다. 그 사이 사용자가 마우스를 움직이면 단추가
#   안 눌린 이동이 들어와 끌기가 그 자리에서 끝난다(앱의 "놓친 뗌" 처리). 끌기 시험 중에는 마우스를 건드리지 않는다.
param([Parameter(Position=0)][string]$Cmd, [Parameter(Position=1, ValueFromRemainingArguments)][string[]]$Rest)

Add-Type -AssemblyName System.Drawing
if (-not ("Drv" -as [type])) {
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class Drv {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int s);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static List<IntPtr> ForPid(uint pid) {
    var list = new List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) list.Add(h); return true; }, IntPtr.Zero);
    return list;
  }
  public static IntPtr LParam(int x, int y) { return (IntPtr)(((y & 0xFFFF) << 16) | (x & 0xFFFF)); }
}
"@
}

# 여러 개가 떠 있으면 `$env:PC_PID` 로 조작할 프로세스를 고른다.
$proc = if ($env:PC_PID) { Get-Process -Id ([int]$env:PC_PID) -ErrorAction SilentlyContinue }
        else { Get-Process PicellCommander -ErrorAction SilentlyContinue | Select-Object -First 1 }
if (-not $proc) { Write-Error "PicellCommander not running"; exit 1 }

function Get-AppWindows {
  [Drv]::ForPid([uint32]$proc.Id) | ForEach-Object {
    $r = New-Object Drv+RECT; [Drv]::GetWindowRect($_, [ref]$r) | Out-Null
    $p = New-Object Drv+POINT; [Drv]::ClientToScreen($_, [ref]$p) | Out-Null
    $c = New-Object Drv+RECT; [Drv]::GetClientRect($_, [ref]$c) | Out-Null
    $sb = New-Object System.Text.StringBuilder 256; [Drv]::GetWindowText($_, $sb, 256) | Out-Null
    $cloak = 0; [Drv]::DwmGetWindowAttribute($_, 14, [ref]$cloak, 4) | Out-Null
    $ex = [Drv]::GetWindowLong($_, -20)
    [pscustomobject]@{ Hwnd = [int64]$_; Title = $sb.ToString(); ClientX = $p.X; ClientY = $p.Y; W = $c.R; H = $c.B;
      Cloaked = $cloak; Topmost = (($ex -band 0x8) -ne 0); Tool = (($ex -band 0x80) -ne 0) }
  }
}

$WM_MOUSEMOVE = 0x0200; $WM_LBUTTONDOWN = 0x0201; $WM_LBUTTONUP = 0x0202; $WM_MBUTTONDOWN = 0x0207; $WM_MBUTTONUP = 0x0208
$MK_LBUTTON = 1; $MK_MBUTTON = 0x10

switch ($Cmd) {
  "list" { Get-AppWindows | Where-Object { $_.W -gt 0 } | Format-Table -AutoSize | Out-String -Width 200 }
  "shot" {
    $out = $Rest[0]
    if ($Rest.Count -ge 5) { $x=[int]$Rest[1]; $y=[int]$Rest[2]; $w=[int]$Rest[3]; $h=[int]$Rest[4] }
    else {
      $ws = Get-AppWindows | Where-Object { $_.Cloaked -eq 0 -and $_.W -gt 0 }
      $x = ($ws | Measure-Object ClientX -Minimum).Minimum - 20; $y = ($ws | Measure-Object ClientY -Minimum).Minimum - 20
      $r = ($ws | ForEach-Object { $_.ClientX + $_.W } | Measure-Object -Maximum).Maximum + 20
      $b = ($ws | ForEach-Object { $_.ClientY + $_.H } | Measure-Object -Maximum).Maximum + 20
      $x = [int]$x; $y = [int]$y; $w = [int]($r - $x); $h = [int]($b - $y)
    }
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
    $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
    "saved $out origin=($x,$y) size=($w x $h)"
  }
  "pshot" {
    $hw=[IntPtr][int64]$Rest[0]; $out=$Rest[1]
    $r = New-Object Drv+RECT; [Drv]::GetWindowRect($hw, [ref]$r) | Out-Null
    $bmp = New-Object System.Drawing.Bitmap ([int]($r.R-$r.L)), ([int]($r.B-$r.T))
    $g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc()
    [Drv]::PrintWindow($hw, $hdc, 2) | Out-Null; $g.ReleaseHdc($hdc)
    if ($Rest.Count -ge 6) {
      $rect = New-Object System.Drawing.Rectangle ([int]$Rest[2]), ([int]$Rest[3]), ([int]$Rest[4]), ([int]$Rest[5])
      $c = $bmp.Clone($rect, $bmp.PixelFormat); $c.Save($out, [System.Drawing.Imaging.ImageFormat]::Png); $c.Dispose()
    }
    else { $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png) }
    $g.Dispose(); $bmp.Dispose(); "saved $out"
  }
  "down" { [Drv]::PostMessage([IntPtr][int64]$Rest[0], $WM_LBUTTONDOWN, [IntPtr]$MK_LBUTTON, [Drv]::LParam([int]$Rest[1], [int]$Rest[2])) | Out-Null; "down" }
  "up"   { [Drv]::PostMessage([IntPtr][int64]$Rest[0], $WM_LBUTTONUP, [IntPtr]0, [Drv]::LParam([int]$Rest[1], [int]$Rest[2])) | Out-Null; "up" }
  "move" {
    $h=[IntPtr][int64]$Rest[0]; $x1=[int]$Rest[1]; $y1=[int]$Rest[2]; $x2=[int]$Rest[3]; $y2=[int]$Rest[4]
    $steps = if ($Rest.Count -ge 6) { [int]$Rest[5] } else { 12 }
    $delay = if ($Rest.Count -ge 7) { [int]$Rest[6] } else { 16 }
    for ($i = 1; $i -le $steps; $i++) {
      $x = [int]($x1 + ($x2 - $x1) * $i / $steps); $y = [int]($y1 + ($y2 - $y1) * $i / $steps)
      [Drv]::PostMessage($h, $WM_MOUSEMOVE, [IntPtr]$MK_LBUTTON, [Drv]::LParam($x, $y)) | Out-Null
      Start-Sleep -Milliseconds $delay
    }
    "moved to ($x2,$y2)"
  }
  "smove" {
    $h=[IntPtr][int64]$Rest[0]; $x1=[int]$Rest[1]; $y1=[int]$Rest[2]; $x2=[int]$Rest[3]; $y2=[int]$Rest[4]
    $steps = if ($Rest.Count -ge 6) { [int]$Rest[5] } else { 12 }
    $delay = if ($Rest.Count -ge 7) { [int]$Rest[6] } else { 16 }
    for ($i = 1; $i -le $steps; $i++) {
      $pt = New-Object Drv+POINT; $pt.X = [int]($x1 + ($x2 - $x1) * $i / $steps); $pt.Y = [int]($y1 + ($y2 - $y1) * $i / $steps)
      [Drv]::ScreenToClient($h, [ref]$pt) | Out-Null
      [Drv]::PostMessage($h, $WM_MOUSEMOVE, [IntPtr]$MK_LBUTTON, [Drv]::LParam($pt.X, $pt.Y)) | Out-Null
      Start-Sleep -Milliseconds $delay
    }
    "smoved to ($x2,$y2)"
  }
  "sup" {
    $h=[IntPtr][int64]$Rest[0]; $pt = New-Object Drv+POINT; $pt.X=[int]$Rest[1]; $pt.Y=[int]$Rest[2]
    [Drv]::ScreenToClient($h, [ref]$pt) | Out-Null
    [Drv]::PostMessage($h, $WM_LBUTTONUP, [IntPtr]0, [Drv]::LParam($pt.X, $pt.Y)) | Out-Null; "sup"
  }
  "esc" {
    $h=[IntPtr][int64]$Rest[0]
    [Drv]::PostMessage($h, 0x0100, [IntPtr]0x1B, [IntPtr]0x00010001) | Out-Null; Start-Sleep -Milliseconds 30
    [Drv]::PostMessage($h, 0x0101, [IntPtr]0x1B, [IntPtr]0xC0010001) | Out-Null; "esc"
  }
  "post" {
    $wp = if ($Rest.Count -ge 3) { [int64]$Rest[2] } else { 0 }
    [Drv]::PostMessage([IntPtr][int64]$Rest[0], [uint32]$Rest[1], [IntPtr]$wp, [IntPtr]0) | Out-Null; "posted"
  }
  "click" {
    $h=[IntPtr][int64]$Rest[0]; $lp=[Drv]::LParam([int]$Rest[1], [int]$Rest[2])
    if ($Rest.Count -ge 4 -and $Rest[3] -eq "middle") {
      [Drv]::PostMessage($h, $WM_MBUTTONDOWN, [IntPtr]$MK_MBUTTON, $lp) | Out-Null; Start-Sleep -Milliseconds 30
      [Drv]::PostMessage($h, $WM_MBUTTONUP, [IntPtr]0, $lp) | Out-Null
    } else {
      [Drv]::PostMessage($h, $WM_LBUTTONDOWN, [IntPtr]$MK_LBUTTON, $lp) | Out-Null; Start-Sleep -Milliseconds 30
      [Drv]::PostMessage($h, $WM_LBUTTONUP, [IntPtr]0, $lp) | Out-Null
    }
    "clicked"
  }
  default { "unknown command $Cmd" }
}
