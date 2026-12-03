<#
  Screen capture for the Tinydial test session on Windows (see
  .claude/windows-test-brief.md). Captures layered windows too (CaptureBlt),
  in physical pixels (the script is per-monitor DPI aware).

  Usage (from Git Bash or PowerShell):
    powershell -NoProfile -ExecutionPolicy Bypass -File .claude/windows/capture.ps1 -Out cap.png
        the whole primary screen
    ... -Out bubble.png -Bubble
        the bottom centre of the screen that holds the mouse, 900 x 360 px:
        the bubble with its shadow, above the taskbar
    ... -Out part.png -X 100 -Y 200 -W 640 -H 360
        a given rectangle (virtual-screen coordinates)
  Prints the rectangle captured.
#>
param(
    [string]$Out = "capture.png",
    [int]$X = 0,
    [int]$Y = 0,
    [int]$W = 0,
    [int]$H = 0,
    [switch]$Bubble
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class TinydialDpi {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
}
"@
# DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, before any screen is read.
[void][TinydialDpi]::SetProcessDpiAwarenessContext([IntPtr]-4)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

if ($Bubble) {
    $screen = [System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position)
    $work = $screen.WorkingArea
    $W = [Math]::Min(900, $work.Width)
    $H = [Math]::Min(360, $work.Height)
    $X = $work.X + [int](($work.Width - $W) / 2)
    $Y = $work.Bottom - $H
} elseif ($W -le 0 -or $H -le 0) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $X = $bounds.X; $Y = $bounds.Y; $W = $bounds.Width; $H = $bounds.Height
}

$bitmap = New-Object System.Drawing.Bitmap $W, $H
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$operation = [System.Drawing.CopyPixelOperation]::SourceCopy -bor [System.Drawing.CopyPixelOperation]::CaptureBlt
$graphics.CopyFromScreen($X, $Y, 0, 0, $bitmap.Size, $operation)
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bitmap.Dispose()
Write-Output "captured $W x $H at ($X, $Y) -> $Out"
