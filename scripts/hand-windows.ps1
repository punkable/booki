# A hand on the screen, and Booki Dev started with what a test wants: shared by
# the tests that press things. Dot-sourced, with $Program, $Out and $pins there.
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Out; $Out = (Resolve-Path $Out).Path
$data = Join-Path $env:APPDATA 'Booki Dev'
$version = (Get-Content (Join-Path $PSScriptRoot '../package.json') | ConvertFrom-Json).version
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Booki -Name Hand -MemberDefinition @'
[DllImport("user32.dll", EntryPoint = "SetCursorPos")] static extern bool PutPointer(int x, int y); [DllImport("user32.dll", EntryPoint = "mouse_event")] static extern void Feel(uint what, int x, int y, int data, IntPtr more);
// Windows feels the mouse too, as when a hand moves it: a pointer that is only put elsewhere is no input for it.
public static bool SetCursorPos(int x, int y) { bool put = PutPointer(x, y); Feel(1, 0, 0, 0, IntPtr.Zero); return put; }
[DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, int data, IntPtr more);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint what, IntPtr more);
[DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr process, int kind);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SetFlag(int action, int value, IntPtr on, int flags);
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct Mode {
  [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string name; public short spec, driver, size, extra; public int fields, x, y, turn, fixedOut;
  public short color, duplex, yres, tt, collate; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string form;
  public short log; public int bits, width, height, flags, hertz, a, b, c, d, e, f, g, h; }
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string device, int which, ref Mode mode);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettingsW(ref Mode mode, int flags);
'@
$null = [Booki.Hand]::SetFlag(0x1043, 0, [IntPtr]1, 3)
# A notice of the machine itself is not part of this.
Get-Process | Where-Object { $_.MainWindowTitle -in 'System Properties', 'Performance Options' } | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll()
$null = Get-Random -SetSeed 20261224
$none = [IntPtr]::Zero
$Auto = [System.Windows.Automation.AutomationElement]
$everything = [System.Windows.Automation.Condition]::TrueCondition

function Say([string]$What) { $What | Tee-Object -Append (Join-Path $Out 'did.txt') }
function Trouble([string]$What) { "TROUBLE $What" | Tee-Object -Append (Join-Path $Out 'trouble.txt') }
function Save-Picture([string]$Label) {
  $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = [System.Drawing.Bitmap]::new($all.Width, $all.Height); $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen([System.Drawing.Point]::Empty, [System.Drawing.Point]::Empty, $all.Size)
  $image.Save((Join-Path $Out "$Label.png")); $on.Dispose(); $image.Dispose()
}
function Point-At([int]$X, [int]$Y, [int]$Steps = 4) {
  $from = [System.Windows.Forms.Cursor]::Position
  foreach ($n in 1..$Steps) { $null = [Booki.Hand]::SetCursorPos($from.X + ($X - $from.X) * $n / $Steps, $from.Y + ($Y - $from.Y) * $n / $Steps); Start-Sleep -Milliseconds 16 }
}
function Do-Mouse([uint32]$What, [int]$Data = 0) { [Booki.Hand]::mouse_event($What, 0, 0, $Data, $none) }
function Click { Do-Mouse 2; Start-Sleep -Milliseconds 30; Do-Mouse 4 }
function Click-Right { Do-Mouse 8; Start-Sleep -Milliseconds 30; Do-Mouse 16 }
function Send-Keys([string]$Keys) { try { [System.Windows.Forms.SendKeys]::SendWait($Keys) } catch { } }
function Get-Windows([string]$Class) {
  $is = [System.Windows.Automation.PropertyCondition]::new($Auto::ClassNameProperty, $Class)
  @($Auto::RootElement.FindAll('Children', $is) | Where-Object { -not $_.Current.IsOffscreen -and $_.Current.BoundingRectangle.Width -gt 4 })
}
# The icons of the bar, with the middle of each on the screen.
function Get-Tiles {
  foreach ($window in Get-Windows 'BookiHands') {
    foreach ($one in $window.FindAll('Children', $everything)) {
      $at = $one.Current.BoundingRectangle
      if ($one.Current.Name -and $at.Width -gt 0 -and -not [double]::IsInfinity($at.Width)) { [pscustomobject]@{ Name = $one.Current.Name; X = [int]($at.X + $at.Width / 2); Y = [int]($at.Y + $at.Height / 2); At = $at } }
    }
  }
}
function Get-Tile([string]$Name) { Get-Tiles | Where-Object Name -Like "$Name*" | Select-Object -First 1 }
function Click-Named([string]$Name) {
  # A busy PC may take a moment to open it.
  foreach ($try in 1..5) {
    foreach ($window in Get-Windows 'BookiPanel') { foreach ($one in $window.FindAll('Children', $everything)) { if ($one.Current.Name -like $Name) { $at = $one.Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Click; return } } }
    Start-Sleep -Milliseconds 400
  }
  Trouble "nothing is called $Name"
}
function Read-Config { Read-Sealed (Join-Path $data 'config.json') | ConvertFrom-Json }
function Read-Ids { (Read-Config).pinned | ForEach-Object { $_.id; $_.children | ForEach-Object id } | Where-Object { $_ } | Sort-Object }
function Read-Health {
  $one = Get-Process -Id $running.Id -ErrorAction SilentlyContinue
  if (-not $one) { return $null }
  [pscustomobject]@{ MB = [math]::Round($one.PrivateMemorySize64 / 1MB, 1); Gdi = [Booki.Hand]::GetGuiResources($one.Handle, 0); User = [Booki.Hand]::GetGuiResources($one.Handle, 1); Handles = $one.HandleCount; Threads = $one.Threads.Count }
}
function Show([object]$Health) { "$($Health.MB) MB, $($Health.Gdi) gdi, $($Health.User) user, $($Health.Handles) handles, $($Health.Threads) threads" }
# Alive, with its bar, and nothing written in the crash log.
function Assert-Well([string]$After) {
  $crash = Join-Path $data 'crash.log'
  if (Test-Path $crash) { Trouble "${After}: $((Get-Content $crash -Raw).Trim())"; Remove-Item $crash }
  $running.Refresh()
  if ($running.HasExited) {
    # A wild hand can press Quit in Settings too, and that is no fault.
    $asked = Get-ChildItem $Out -Filter "$After.log" | Select-String -Pattern 'Booki was closed from'
    if ($asked) { Say "${After}: $($asked.Line)" } else { Trouble "${After}: Booki closed, exit code $($running.ExitCode)" }
    return
  }
  Point-At 640 300; Start-Sleep -Milliseconds 300
  if (-not @(Get-Tiles).Count) { Start-Sleep -Seconds 2; if (-not @(Get-Tiles).Count) { Trouble "${After}: the bar is not there"; Save-Picture "gone-$($After -replace '\W', '-')" } }
}
function Assert-Inside([string]$What) {
  $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  foreach ($window in @(Get-Windows 'BookiPanel') + @(Get-Windows 'BookiHands')) {
    $at = $window.Current.BoundingRectangle
    if ($at.Left -lt -1 -or $at.Top -lt -1 -or $at.Right -gt $all.Width + 1 -or $at.Bottom -gt $all.Height + 1) { Trouble "${What}: out of the screen, $at" }
  }
}
function Use-Booki([string]$Label, [hashtable]$Look, [scriptblock]$Then) {
  $null = New-Item -ItemType Directory -Force $data; Get-ChildItem $data -File | Remove-Item -Force
  $config = @{ pinned = $pins; theme = 'dark'; autoHideMode = 'off'; captureVisible = $true; onboarded = $true; seenVersion = $version; settingsRev = 12; language = 'en'; iconSize = 48; spacing = 6; edgeGap = 12 }
  foreach ($key in $Look.Keys) { $config[$key] = $Look[$key] }
  $config | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $data 'config.json') -Encoding utf8NoBOM
  $null = [Booki.Hand]::SetCursorPos(640, 300)
  $script:running = Start-Process -FilePath $Program -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out "$Label.log")
  $until = (Get-Date).AddSeconds(25); while (-not @(Get-Tiles).Count -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 400 }
  Start-Sleep -Seconds 3
  if ($pins.Count -and $Label -ne 'empty' -and -not (Read-Config).pinned) { Trouble "${Label}: Booki did not take these settings" }
  try { & $Then } catch { Trouble "${Label}: $_ at line $($_.InvocationInfo.ScriptLineNumber)" }
  Do-Mouse 4; Send-Keys '{ESC}'; Assert-Well $Label
  Stop-Process -Id $running.Id -Force -ErrorAction SilentlyContinue
  Get-Process notepad, charmap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
}
