# What a program and everything it starts weigh on this PC, and a picture of
# the screen meanwhile. Memory is the private working set, the figure of Task
# Manager; adding up the plain working set would count shared pages many times.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Program,
  [Parameter(Mandatory)][string]$Name,
  [int]$Settle = 15,
  [int]$Seconds = 10,
  [string]$Out = 'measure'
)
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Booki -Name Desk -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
public static extern bool SystemParametersInfo(int action, int value, string text, int flags);
'@

# Something with colour behind, to see the glass.
function Set-Ground {
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = [System.Drawing.Bitmap]::new($area.Width, $area.Height)
  $on = [System.Drawing.Graphics]::FromImage($image)
  $colours = [System.Drawing.Color]::FromArgb(24, 58, 92), [System.Drawing.Color]::FromArgb(214, 128, 84)
  $fill = [System.Drawing.Drawing2D.LinearGradientBrush]::new($area, $colours[0], $colours[1], 35)
  $on.FillRectangle($fill, $area)
  foreach ($spot in 0..7) {
    $size = 90 + 34 * $spot
    $brush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(70, 40 * $spot % 255, 200 - 18 * $spot, 230))
    $on.FillEllipse($brush, ($area.Width / 8) * $spot, $area.Height - 250 + 22 * ($spot % 4), $size, $size)
  }
  $file = Join-Path $env:TEMP 'booki-ground.bmp'
  $image.Save($file, [System.Drawing.Imaging.ImageFormat]::Bmp)
  $on.Dispose(); $image.Dispose()
  $null = [Booki.Desk]::SystemParametersInfo(20, 0, $file, 3)
}

function Save-Picture([string]$Label) {
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = [System.Drawing.Bitmap]::new($area.Width, $area.Height)
  $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $image.Save((Join-Path $Out "$Label.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $on.Dispose(); $image.Dispose()
}

function Get-Family([int]$Root) {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
  $ids = [System.Collections.Generic.HashSet[int]]::new()
  $null = $ids.Add($Root)
  do {
    $more = $false
    foreach ($one in $all) { if ($ids.Contains([int]$one.ParentProcessId) -and $ids.Add([int]$one.ProcessId)) { $more = $true } }
  } while ($more)
  $all | Where-Object { $ids.Contains([int]$_.ProcessId) }
}

function Get-Cpu($Family) {
  ($Family | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue } | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
}

Set-Ground
$running = Start-Process -FilePath $Program -PassThru
Start-Sleep -Seconds $Settle
if ($running.HasExited) { throw "$Name closed by itself: exit code $($running.ExitCode)" }
$family = @(Get-Family $running.Id)
$before = Get-Cpu $family
$ownBefore = (Get-Process -Id $running.Id).TotalProcessorTime.TotalMilliseconds
$watch = [Diagnostics.Stopwatch]::StartNew()
$samples = foreach ($n in 1..$Seconds) {
  Start-Sleep -Seconds 1
  $rows = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $family.ProcessId -contains $_.IDProcess }
  [pscustomobject]@{ all = ($rows | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB; own = ($rows | Where-Object IDProcess -eq $running.Id).WorkingSetPrivate / 1MB }
}
$cpu = (Get-Cpu $family) - $before
$ownCpu = (Get-Process -Id $running.Id).TotalProcessorTime.TotalMilliseconds - $ownBefore
Save-Picture $Name
[pscustomobject]@{
  name = $Name
  privateWorkingSetMB = [Math]::Round(($samples | Measure-Object all -Average).Average, 1)
  # The program alone, without the browser it starts.
  ownMB = [Math]::Round(($samples | Measure-Object own -Average).Average, 1)
  processes = $family.Count
  names = ($family | Group-Object Name | ForEach-Object { "$($_.Count) $($_.Name)" }) -join ', '
  cpuMsPerSecond = [Math]::Round($cpu / $watch.Elapsed.TotalSeconds, 2)
  ownCpuMsPerSecond = [Math]::Round($ownCpu / $watch.Elapsed.TotalSeconds, 2)
  programKB = [Math]::Round((Get-Item $Program).Length / 1KB)
} | ConvertTo-Json | Tee-Object -FilePath (Join-Path $Out "$Name.json")
$family | Sort-Object ProcessId -Descending | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
