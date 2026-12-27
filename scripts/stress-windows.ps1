# What hardly anybody does, done on purpose: every edge, far too many things,
# the same menu a hundred times, icons dragged anywhere, and a hand that does
# whatever it likes. Booki Dev has to be there afterwards, with every pin, and
# with about as many windows and pictures as before. Runs with its own data.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Program, [string]$Out = 'bar', [int]$Wild = 0)
. (Join-Path $PSScriptRoot 'read-config.ps1')
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Out; $Out = (Resolve-Path $Out).Path
$data = Join-Path $env:APPDATA 'Booki Dev'
$version = (Get-Content (Join-Path $PSScriptRoot '../package.json') | ConvertFrom-Json).version
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Booki -Name Hand -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, int data, IntPtr more);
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

$things = Join-Path $env:TEMP 'Booki things'; $null = New-Item -ItemType Directory -Force (Join-Path $things 'Inside')
foreach ($n in 1..40) { Set-Content (Join-Path $things "File $n.txt") 'x' }
$app = { param($id, $name, $path) @{ id = $id; kind = 'app'; name = $name; path = $path } }
$pins = @(
  (& $app 'explorer' 'Explorer' 'C:/Windows/explorer.exe'), (& $app 'charmap' 'Character Map' 'C:/Windows/System32/charmap.exe'), (& $app 'gone' 'Gone' 'C:/Nowhere/gone.exe'),
  @{ id = 'tools'; kind = 'group'; name = 'Tools'; children = @((& $app 'regedit' 'Registry Editor' 'C:/Windows/regedit.exe'), (& $app 'taskmgr' 'Task Manager' 'C:/Windows/System32/Taskmgr.exe'), @{ id = 'inclock'; kind = 'widget'; widget = 'clock' }) },
  @{ id = 'folder'; kind = 'folder'; name = 'Things'; path = $things }, @{ id = 'line'; kind = 'separator' },
  @{ id = 'clock'; kind = 'widget'; widget = 'clock' }, @{ id = 'system'; kind = 'widget'; widget = 'system' }, @{ id = 'clips'; kind = 'widget'; widget = 'clipboard' }, @{ id = 'media'; kind = 'widget'; widget = 'media' })

if (-not $Wild) {
# Every edge, with each thing that opens there.
foreach ($edge in 'bottom', 'top', 'left', 'right') {
  Use-Booki "edge-$edge" @{ edge = $edge } {
    $tile = Get-Tile 'Character'; Point-At $tile.X $tile.Y 10; Start-Sleep -Milliseconds 900; Save-Picture "edge-$edge"
    foreach ($name in 'Tools', 'Things', 'Clock', 'System', 'Clipboard') {
      $tile = Get-Tile $name; if (-not $tile) { Trouble "${edge}: no tile called $name"; continue }
      Point-At $tile.X $tile.Y; Click; Start-Sleep -Milliseconds 1500; Assert-Inside "$edge, $name"
      foreach ($try in 1..4) { $there = Get-Windows 'BookiPanel'; if ($there) { break }; Start-Sleep -Milliseconds 500 }
      if (-not $there) { Trouble "${edge}: $name did not open" }
      Save-Picture "edge-$edge-$name"; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 350
    }
    $tile = Get-Tile 'Tools'; Point-At $tile.X $tile.Y; Click-Right; Start-Sleep -Milliseconds 700; Assert-Inside "$edge, menu"; Save-Picture "edge-$edge-menu"; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 400
    if (Get-Windows 'BookiPanel') { Trouble "${edge}: Escape did not close the menu" }
    $tile = Get-Tile 'Explorer'; Point-At $tile.X $tile.Y 10; Start-Sleep -Milliseconds 900; Save-Picture "edge-$edge-name"
  }
}
# Taken from edge to edge by hand, one after another.
Use-Booki 'goes-around' @{ iconSize = 40 } {
  foreach ($to in @('left', 6, 400), @('top', 600, 6), @('right', 1018, 400), @('bottom', 500, 762), @('top', 500, 6), @('bottom', 500, 762)) {
    $all = (Get-Windows 'BookiHands' | Sort-Object { $_.Current.BoundingRectangle.Width * $_.Current.BoundingRectangle.Height })[-1].Current.BoundingRectangle
    $edge = (Read-Config).edge
    if ($edge -in 'left', 'right') { $x = [int]($all.X + $all.Width / 2); $y = [int]$all.Y + 4 } else { $x = [int]$all.X + 4; $y = [int]($all.Y + $all.Height / 2) }
    Point-At $x $y; Do-Mouse 2; Point-At 512 380 12; Start-Sleep -Milliseconds 900; Point-At $to[1] $to[2] 14; Start-Sleep -Milliseconds 500; Do-Mouse 4; Start-Sleep -Seconds 2
    $now = (Read-Config).edge; Say "taken to $($to[0]): $now"; if ($now -ne $to[0]) { Trouble "it was taken to $($to[0]) and is at $now"; Save-Picture "goes-around-$($to[0])" }
    Assert-Inside "taken to $($to[0])"
  }
}
}
# Far too many things.
$long = 'A name that nobody would ever give to anything because it goes on and on and does not end'
$many = 1..70 | ForEach-Object { & $app "many$_" $(if ($_ % 7) { "Item $_" } else { "$long $_" }) 'C:/Windows/explorer.exe' }
$full = @{ id = 'full'; kind = 'group'; name = $long; children = $many[0..64] }
$widgets = @(foreach ($kind in 'clock', 'calendar', 'weather', 'focus', 'notes', 'clipboard', 'media', 'volume', 'system', 'battery', 'devices', 'wifi', 'bluetooth', 'updates', 'ai', 'collector', 'assistant') { @{ id = "w$kind"; kind = 'widget'; widget = $kind } })
if (-not $Wild) {
foreach ($edge in 'bottom', 'left') {
  foreach ($mode in 'shrink', 'scroll') {
    Use-Booki "many-$edge-$mode" @{ edge = $edge; overflowMode = $mode; pinned = @($full) + $many[0..40] + $widgets } {
      Save-Picture "many-$edge-$mode"; Assert-Inside "many, $edge, $mode"
      $all = @(Get-Tiles); Say "many, ${edge}, ${mode}: $($all.Count) tiles"
      Point-At $all[4].X $all[4].Y; foreach ($n in 1..25) { Do-Mouse 0x800 -240; Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 700; Save-Picture "many-$edge-$mode-end"
      foreach ($n in 1..60) { Do-Mouse 0x800 240; Start-Sleep -Milliseconds 12 }; Start-Sleep -Milliseconds 700
      $tile = Get-Tile 'A name'; Point-At $tile.X $tile.Y 8; Start-Sleep -Milliseconds 800; Save-Picture "many-$edge-$mode-name"
      Click; Start-Sleep -Milliseconds 1500; Save-Picture "many-$edge-$mode-group"; Assert-Inside "many, group"
      foreach ($n in 1..30) { Do-Mouse 0x800 -240; Start-Sleep -Milliseconds 30 }; Start-Sleep -Milliseconds 700; Save-Picture "many-$edge-$mode-group-end"
    }
  }
}
Use-Booki 'odd' @{ pinned = @((& $app 'e1' '' 'C:/Windows/explorer.exe'), (& $app 'e2' ([char]::ConvertFromUtf32(0x1F984) + ' unicorn') ''), (& $app 'e3' "$([char]0x0645)$([char]0x0631)$([char]0x062D)$([char]0x0628)$([char]0x0627)" 'Z:/no/such.lnk'), (& $app 'e4' '<b>&amp;"\n' 'https://example.com'), @{ id = 'e5'; kind = 'group'; name = ''; children = @() }, @{ id = 'e6'; kind = 'folder'; name = 'No folder'; path = 'C:/No/Folder' }, @{ id = 'e7'; kind = 'widget'; widget = 'nothing-like-it' }, @{ id = 'e8'; kind = 'widget'; widget = 'clock'; style = @{ span = 99; accent = 'not a colour' } }, @{ id = 'e9'; kind = 'something' }); iconSize = 96; zoom = 3; spacing = 40 } {
  Save-Picture 'odd'; foreach ($tile in @(Get-Tiles)) { Point-At $tile.X $tile.Y; Click-Right; Start-Sleep -Milliseconds 350; Send-Keys '{ESC}' }
  foreach ($name in 'No folder', 'Group') { $tile = Get-Tile $name; if ($tile) { Point-At $tile.X $tile.Y; Click; Start-Sleep -Seconds 1; Save-Picture "odd-$name"; Send-Keys '{ESC}' } }
}
Use-Booki 'tiny' @{ iconSize = 20; spacing = 0; edgeGap = 0 } { Save-Picture 'tiny'; $tile = Get-Tile 'Tools'; Point-At $tile.X $tile.Y; Click; Start-Sleep -Seconds 1; Save-Picture 'tiny-group' }
# What an update leaves in the temporary folder goes; what is newer, or somebody else's, stays.
$old = Join-Path $env:TEMP 'Booki Dev-1.5.0-updater-old'; $new = Join-Path $env:TEMP 'Booki Dev-1.5.0-updater-new'; $other = Join-Path $env:TEMP 'Booki-photos'
foreach ($folder in $old, $new, $other) { $null = New-Item -ItemType Directory -Force $folder; Set-Content (Join-Path $folder 'installer.exe') 'x' }
foreach ($folder in $old, $other) { (Get-Item $folder).LastWriteTime = (Get-Date).AddDays(-2) }
Use-Booki 'leftovers' @{} {
  $left = (Test-Path $old), (Test-Path $new), (Test-Path $other); Say "leftovers: the old one is there: $($left[0]), the new one: $($left[1]), another folder: $($left[2])"
  if ($left[0] -or -not $left[1] -or -not $left[2]) { Trouble 'leftovers: not what was expected' }
}
# In from the desktop, on top of another icon; and out, as far as one likes.
$desktop = Join-Path $env:TEMP 'Booki hands'; $null = New-Item -ItemType Directory -Force (Join-Path $desktop 'A folder of mine')
$link = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $desktop 'A program of mine.lnk')); $link.TargetPath = 'C:\Windows\System32\write.exe'; $link.Save()
Set-Content (Join-Path $desktop 'A text of mine.txt') 'x'
$shell = New-Object -ComObject Shell.Application
# A window of Explorer over the dock, and a thing in it by its name.
function Open-Explorer([string]$Where) {
  Start-Process explorer $Where; Start-Sleep -Seconds 4
  foreach ($one in @($shell.Windows())) { $one.Left = 120; $one.Top = 40; $one.Width = 780; $one.Height = 480 }
  Start-Sleep -Seconds 1
}
function Close-Explorer { foreach ($one in @($shell.Windows())) { $one.Quit() }; Start-Sleep -Milliseconds 500 }
function Get-InExplorer([string[]]$Names) {
  foreach ($window in Get-Windows 'CabinetWClass') { foreach ($name in $Names) { foreach ($end in '', '.txt', '.lnk') {
    $one = $window.FindFirst('Descendants', [System.Windows.Automation.AndCondition]::new([System.Windows.Automation.PropertyCondition]::new($Auto::NameProperty, "$name$end"), [System.Windows.Automation.PropertyCondition]::new($Auto::ControlTypeProperty, [System.Windows.Automation.ControlType]::ListItem)))
    if ($one -and -not $one.Current.IsOffscreen) { $at = $one.Current.BoundingRectangle; if ($at.Bottom -gt $window.Current.BoundingRectangle.Bottom - 50) { continue }; return [pscustomobject]@{ Name = $name; X = [int]($at.X + 18); Y = [int]($at.Y + $at.Height / 2) } }
  } } }
}
Use-Booki 'hands' @{} {
  Open-Explorer $desktop
  # Take a thing to a point of a tile: 0 is its middle, -0.5 its near end.
  function Bring([string]$Label, $From, [string]$To, [double]$Part = 0) {
    $tile = Get-Tile $To; $x = [int]($tile.X + $Part * $tile.At.Width)
    Point-At $From.X $From.Y; Start-Sleep -Milliseconds 200; Do-Mouse 2; Start-Sleep -Milliseconds 400
    # The list of apps takes its time to see that something is being dragged.
    foreach ($n in 1..10) { Point-At ($From.X + 3 * $n) ($From.Y + $n); Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 500; Point-At $x $tile.Y 25; Point-At ($x + 1) $tile.Y; Start-Sleep -Milliseconds 700
    Save-Picture "hands-$Label"; Do-Mouse 4; Start-Sleep -Seconds 2; Save-Picture "hands-$Label-after"
    $all = (Read-Config).pinned; $row = $all | ForEach-Object { $name = if ($_.name) { $_.name } else { $_.kind }; if ($_.children) { "$name($(($_.children | ForEach-Object name) -join '+'))" } else { $name } }
    Say "hands, ${Label}: $($row -join ', ')"; "$($row -join ', ')"
  }
  function Expect([string]$What, [string]$Row, [string]$Like) { if ($Row -notlike $Like) { Trouble "hands: $What" } }
  $prog = Get-InExplorer 'A program of mine'; $folder = Get-InExplorer 'A folder of mine'; $text = Get-InExplorer 'A text of mine'
  if (-not $prog -or -not $folder -or -not $text) { Trouble 'hands: not in Explorer'; Save-Picture 'hands-none'; return }
  Expect 'a program on an app did not make a group' (Bring 'program-on-app' $prog 'Character')[-1] '*(Character Map+A program of mine)*'
  Click-Named 'Undo'; Start-Sleep -Seconds 1; if (-not (Get-Tile 'Character')) { Trouble 'hands: the group was not undone' }
  Expect 'a folder between two was not put there' (Bring 'folder-between' $folder 'Gone' -0.47)[-1] '*Character Map, A folder of mine, Gone*'
  Expect 'a program did not go into the group' (Bring 'program-in-group' $prog 'Tools')[-1] '*Tools(*A program of mine)*'
  Expect 'a text on an app was pinned' (Bring 'text-on-app' $text 'Character')[-1] '*Explorer, Character Map, A folder*'
  Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force
  # From the list of apps of Windows, and from the Start menu.
  Close-Explorer; Open-Explorer 'shell:AppsFolder'; $app = Get-InExplorer 'Application Verifier (X64)', '7-Zip File Manager', 'Paint', 'Calculator', 'Notepad', 'Terminal', 'Settings', 'Character Map', 'File Explorer', 'Google Chrome', 'Firefox', 'Microsoft Edge'
  if ($app) { Expect "$($app.Name), of the list of apps, was not pinned" (Bring 'from-apps' $app 'Gone' -0.47)[-1] "*$($app.Name), Gone*" } else { Trouble 'hands: no app in the list of apps'; Save-Picture 'hands-no-apps' }
  Close-Explorer
  Send-Keys '^{ESC}'; Start-Sleep -Seconds 2; Save-Picture 'hands-start'
  $app = $Auto::RootElement.FindAll('Children', $everything) | Where-Object { $_.Current.Name -eq 'Start' } | ForEach-Object { $_.FindAll('Descendants', $everything) } | Where-Object { $_.Current.Name -like '*Edge*' -or $_.Current.Name -like '*Settings*' -or $_.Current.Name -like '*Explorer*' } | Where-Object { $_.Current.BoundingRectangle.Width -gt 20 } | Select-Object -First 1
  if ($app) { $at = $app.Current.BoundingRectangle; $null = Bring 'from-start' ([pscustomobject]@{ X = [int]($at.X + $at.Width / 2); Y = [int]($at.Y + $at.Height / 3) }) 'Gone' -0.47 } else { Say 'hands: nothing was found in the Start menu' }
  Send-Keys '{ESC}'; Start-Sleep -Milliseconds 600
  # The right button beside an icon is for the dock, and on it for the app.
  function Read-Menu { @(Get-Windows 'BookiPanel' | ForEach-Object { $_.FindAll('Children', $everything) } | ForEach-Object { $_.Current.Name }) }
  $a = Get-Tile 'Gone'; $line = Get-Tiles | Where-Object { $_.X -gt $a.X } | Select-Object -First 1
  foreach ($spot in @('on', $a.X, $a.Y), @('between', [int]($a.At.Right + 3), $a.Y), @('over', $a.X, [int]($a.At.Top + 3)), @('under', $a.X, [int]($a.At.Bottom - 3))) {
    Point-At $spot[1] $spot[2]; Start-Sleep -Milliseconds 300; Click-Right; Start-Sleep -Milliseconds 700; $menu = Read-Menu; Save-Picture "hands-right-$($spot[0])"
    $dock = $menu -contains 'Dock style'; Say "hands, right button $($spot[0]): $(if ($dock) { 'the dock' } else { 'the app' })"
    if ($dock -ne ($spot[0] -ne 'on')) { Trouble "hands: right button $($spot[0]) an icon: $($menu -join ', ')" }
    Send-Keys '{ESC}'; Point-At 640 300; Click; Start-Sleep -Milliseconds 500
  }
  # "Add to Booki" of Explorer's menu, twice.
  $count = @(Read-Ids).Count; $mine = Join-Path $desktop 'A text of mine.txt'
  foreach ($n in 1, 2) { Start-Process -FilePath $Program -ArgumentList '--pin', "`"$mine`""; Start-Sleep -Seconds 3; if ($n -eq 1) { Save-Picture 'hands-menu' } }
  if (@(Read-Ids).Count -ne $count + 1) { Trouble "hands: added from the menu twice, there are $(@(Read-Ids).Count - $count) more" }
  Point-At 640 300; Start-Sleep -Milliseconds 400
  $tile = Get-Tile 'Character'; Point-At $tile.X $tile.Y; Do-Mouse 2; Point-At ($tile.X + 260) ($tile.Y - 380) 20; Start-Sleep -Milliseconds 400; Save-Picture 'hands-out'
  Do-Mouse 4; Start-Sleep -Milliseconds 900; Save-Picture 'hands-out-after'
  if (Get-Tile 'Character') { Trouble 'hands: let go far away, it is still there' }
  Click-Named 'Undo'; Start-Sleep -Milliseconds 900; if (-not (Get-Tile 'Character')) { Trouble 'hands: Undo did not bring it back' }
  # Out of a group, and let go on the desktop.
  $tile = Get-Tile 'Tools'; Point-At $tile.X $tile.Y; Click; Start-Sleep -Milliseconds 900
  $one = Get-Windows 'BookiPanel' | ForEach-Object { $_.FindAll('Descendants', $everything) } | Where-Object { $_.Current.Name -like 'Registry*' } | Select-Object -First 1
  if (-not $one) { Trouble 'hands: nothing in the group'; return }
  $at = $one.Current.BoundingRectangle; Point-At ($at.X + $at.Width / 2) ($at.Y + $at.Height / 2); Do-Mouse 2; Point-At 800 200 20; Start-Sleep -Milliseconds 400; Save-Picture 'hands-group'
  Do-Mouse 4; $let = Get-Date; do { Start-Sleep -Milliseconds 400; $free = Get-Tile 'Registry' } until ($free -or ((Get-Date) - $let).TotalSeconds -gt 6)
  Save-Picture 'hands-group-after'; Say "hands, out of its group: $([int]((Get-Date) - $let).TotalMilliseconds) ms, $((Read-Ids) -join ', ')"
  if (-not $free) { Trouble 'hands: it did not come out of its group' }
}
Remove-Item $desktop -Recurse -Force -ErrorAction SilentlyContinue
# What it is made of, each over the same page.
foreach ($stuff in 'ink', 'glass', 'solid', 'none') {
  foreach ($theme in 'dark', 'light') {
    Use-Booki "material-$stuff-$theme" @{ surfaceStyle = $stuff; theme = $theme } {
      Start-Process powershell -ArgumentList '-NoProfile', '-Command', "Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form -Property @{ Text = 'A page'; StartPosition = 'Manual'; Left = 420; Top = 380; Width = 420; Height = 360; BackColor = 'White' }; `$t = New-Object Windows.Forms.Label -Property @{ Dock = 'Fill'; Font = 'Segoe UI,13'; Text = ('Words behind the dock, to see what it does. ' * 40) }; `$f.Controls.Add(`$t); `$f.ShowDialog()"
      Start-Sleep -Seconds 4; Save-Picture "material-$stuff-$theme"
      Get-Process powershell -ErrorAction SilentlyContinue | Where-Object Id -ne $PID | Stop-Process -Force
    }
  }
}
# What it had learned before it had one memory is taken in, offered, and judged by what is opened then.
$now = Get-Date; $weekend = $now.DayOfWeek -in 'Saturday', 'Sunday'; $days = [ordered]@{}
foreach ($n in 1..26) { $day = $now.Date.AddDays(-$n); if (($day.DayOfWeek -in 'Saturday', 'Sunday') -eq $weekend) { $days["$([int]($day - [datetime]'1970-01-01').TotalDays)"] = (1 -shl $now.Hour) -bor (1 -shl (($now.Hour + 1) % 24)) } }
$fox = 'C:\Program Files\Mozilla Firefox\firefox.exe'
Use-Booki 'brain' @{} {
  Stop-Process -Id $running.Id -Force; Start-Sleep -Seconds 1; Get-ChildItem $data -File -Filter 'brain*' | Remove-Item -Force
  @{ used = @{ $fox.ToLower() = $days }; after = @{}; never = @() } | ConvertTo-Json -Depth 6 -Compress | Set-Content (Join-Path $data 'foresight.json') -Encoding utf8NoBOM
  $script:running = Start-Process -FilePath $Program -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out 'brain-again.log'); Start-Sleep -Seconds 9
  Start-Process charmap; $since = Get-Date; do { Start-Sleep -Milliseconds 700; $offered = Get-Tile 'Firefox' } until ($offered -or ((Get-Date) - $since).TotalSeconds -gt 40)
  Save-Picture 'brain-offers'; Say "brain, offers Firefox: $([bool]$offered), after $([int]((Get-Date) - $since).TotalSeconds) s"
  if (-not $offered) { Trouble 'brain: the habit of these days is not offered' }
  Start-Process $fox -ArgumentList 'about:blank'; $since = Get-Date; do { Start-Sleep -Seconds 1; $gone = -not (Get-Tile 'Firefox') } until ($gone -or ((Get-Date) - $since).TotalSeconds -gt 40)
  Start-Sleep -Seconds 5; Save-Picture 'brain-opened'; if (-not $gone) { Trouble 'brain: it is open and still offered' }
  $kept = Join-Path $data 'brain.json'; if (-not (Test-Path $kept)) { Trouble 'brain: nothing was kept'; return }
  if (-not (Test-Sealed $kept)) { Trouble 'brain: it is there to be read' }
  if (Test-Path (Join-Path $data 'foresight.json')) { Trouble 'brain: the old file is still there' }
  $all = Read-Sealed $kept | ConvertFrom-Json; Say "brain, judged: $($all.next.judged -join ', '); tried: $($all.next.tried | ConvertTo-Json -Compress)"
  if (-not ($all.next.judged -contains $true)) { Trouble 'brain: it was right and did not note it' }
  Get-Process firefox -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
# Hex says what it is at. Not Hex itself: a small program in its place that answers as it documents.
$hex = Join-Path $env:APPDATA 'hex'
if (Test-Path $hex) { Say 'hex: it is on this PC, so nothing is put in its place' } else {
  $bin = Join-Path $hex 'bin'; $null = New-Item -ItemType Directory -Force $bin
  $code = Join-Path $env:TEMP 'hex.cs'; @'
using System; using System.IO;
class Hex { static int Main(string[] a) {
  string f = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "state.txt"), s = File.Exists(f) ? File.ReadAllText(f) : "idle";
  if (s == "transcribing" && DateTime.Now - File.GetLastWriteTime(f) > TimeSpan.FromSeconds(4)) { s = "idle"; File.WriteAllText(f, s); }
  if (a.Length > 1 && a[0] == "dictation") { s = s == "idle" ? "recording" : "transcribing"; File.WriteAllText(f, s); Console.WriteLine("{\"version\":6,\"status\":\"ok\"}"); return 0; }
  Console.WriteLine("{\"version\":6,\"status\":\"status\",\"capture\":{\"state\":\"" + s + "\",\"recording\":" + (s == "recording" ? "\"dictation\"" : "null") + ",\"pending_jobs\":0}}"); return 0;
} }
'@ | Set-Content $code
  & "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo "/out:$bin\hex.com" $code | Out-Null
  Use-Booki 'hex' @{ pinned = @(@{ id = 'mic'; kind = 'action'; action = 'dictate'; name = '' }) + $pins } {
    $tile = Get-Tile 'Dictate'; if (-not $tile) { Trouble 'hex: there is no microphone'; return }
    # What a screen reader is told of it.
    function Read-Mic { ($Auto::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new($Auto::ClassNameProperty, 'BookiHands')) | ForEach-Object { $_.FindAll('Children', $everything) } | Where-Object { $_.Current.Name -like 'Dictate*' } | Select-Object -First 1).Current.HelpText }
    Save-Picture 'hex-idle'; $idle = Read-Mic
    Point-At $tile.X $tile.Y; Click; Start-Sleep -Seconds 2; Save-Picture 'hex-listens'; $listens = Read-Mic
    Click; Start-Sleep -Milliseconds 1500; Save-Picture 'hex-writes'; $writes = Read-Mic
    Start-Sleep -Seconds 6; Save-Picture 'hex-done'; $done = Read-Mic
    Say "hex: '$idle', '$listens', '$writes', '$done'"
    if (($idle, $listens, $writes | Sort-Object -Unique).Count -ne 3 -or $done -ne $idle) { Trouble "hex: it says '$idle', '$listens', '$writes', '$done'" }
  }
  Remove-Item $hex -Recurse -Force
}
Use-Booki 'empty' @{ pinned = @() } { Save-Picture 'empty'; $tile = @(Get-Tiles)[0]; if ($tile) { Point-At $tile.X $tile.Y; Click-Right; Start-Sleep -Milliseconds 700; Save-Picture 'empty-menu' } }

# From what is open to the next thing, with one click and not two.
$env:BOOKI_TELLS = '1'
Use-Booki 'onward' @{} {
  $names = 'Tools', 'Things', 'Clock', 'Tools', 'System', 'Things'; $wrong = 0
  foreach ($held in 15, 90, 300) {
    foreach ($name in $names) {
      $tile = Get-Tile $name; Point-At $tile.X $tile.Y; Do-Mouse 2; Start-Sleep -Milliseconds $held; Do-Mouse 4; Start-Sleep -Milliseconds 900
      # A slow PC tells what is there a moment after it is seen.
      $says = @(); for ($wait = 0; $wait -lt 7 -and $says.Count -eq 0; $wait++) { if ($wait) { Start-Sleep -Milliseconds 300 }; $says = @(Get-Windows 'BookiPanel' | Where-Object { -not $_.Current.IsOffscreen } | ForEach-Object { $_.FindAll('Descendants', $everything) } | ForEach-Object { $_.Current.Name }) }
      if ($says.Count -eq 0) { $wrong++; Save-Picture "onward-$held-$name"; Trouble "onward: a click of $held ms on $name, with another thing open, opened nothing" }
    }
    Point-At 640 200; Click; Start-Sleep -Milliseconds 600
  }
  Say "onward: $($names.Count * 3) clicks from one thing to the next, $wrong lost"
  # The way there and the click at once, as they come to a PC that is busy: it is for what is under it now.
  $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $late = 0
  foreach ($n in 1..12) {
    foreach ($name in $names) {
      $tile = Get-Tile $name; [Booki.Hand]::mouse_event(0x8001, [int](($tile.X + 0.5) * 65536 / $all.Width), [int](($tile.Y + 0.5) * 65536 / $all.Height), 0, $none); Do-Mouse 2; Do-Mouse 4; Start-Sleep -Milliseconds (Get-Random 300, 450, 700)
      $there = @(); for ($wait = 0; $wait -lt 7 -and $there.Count -eq 0; $wait++) { if ($wait) { Start-Sleep -Milliseconds 300 }; $there = @(Get-Windows 'BookiPanel' | Where-Object { -not $_.Current.IsOffscreen -and $_.Current.Name }) }
      if ($there.Count -eq 0) { $late++; Save-Picture "onward-once-$name"; Trouble "onward: a click on $name that came with its way there opened nothing, at $([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() % 100000)" }
    }
  }
  Say "onward: $($names.Count * 12) clicks that came with their way there, $late lost"; Point-At 640 200; Click; Start-Sleep -Milliseconds 600
  # And with the pointer at the end of the screen, under the tile: it is the same one.
  $low = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom - 1; $missed = 0
  foreach ($name in $names) {
    $tile = Get-Tile $name; Point-At $tile.X $low; Start-Sleep -Milliseconds 120; Click; Start-Sleep -Milliseconds 900
    if (@(Get-Windows 'BookiPanel' | Where-Object { -not $_.Current.IsOffscreen }).Count -eq 0) { $missed++; Save-Picture "edge-$name"; Trouble "onward: a click at the edge of the screen, under $name, opened nothing" }
    Send-Keys '{ESC}'; Start-Sleep -Milliseconds 400
  }
  Say "onward: $($names.Count) clicks at the edge of the screen, $missed lost"
}
Remove-Item Env:BOOKI_TELLS
# The same, over and over: nothing may pile up.
Use-Booki 'again' @{} {
  $tiles = @(Get-Tiles); $tools = Get-Tile 'Tools'; $folder = Get-Tile 'Things'; $clock = Get-Tile 'Clock'; $system = Get-Tile 'System'
  $round = {
    foreach ($n in 1..60) { $tile = $tiles[$n % $tiles.Count]; $null = [Booki.Hand]::SetCursorPos($tile.X, $tile.Y); Start-Sleep -Milliseconds 20; Click-Right; Start-Sleep -Milliseconds 25 }
    Send-Keys '{ESC}'
    foreach ($n in 1..50) { foreach ($tile in $tools, $folder, $clock, $system) { $null = [Booki.Hand]::SetCursorPos($tile.X, $tile.Y); Start-Sleep -Milliseconds 20; Click; Start-Sleep -Milliseconds 30 } }
    Send-Keys '{ESC}'; Start-Sleep -Seconds 4
  }
  & $round; $before = Read-Health; Say "after one round: $(Show $before)"
  foreach ($n in 1..4) { & $round; $now = Read-Health; if (-not $now) { return }; Say "after round $($n + 1): $(Show $now)" }
  if ($now.Gdi - $before.Gdi -gt 40 -or $now.User - $before.User -gt 20 -or $now.Handles - $before.Handles -gt 250 -or $now.MB - $before.MB -gt 40) { Trouble "something piles up: $(Show $before) -> $(Show $now)" }
  Save-Picture 'again'
}
# Icons dragged to every place there is.
Use-Booki 'drags' @{} {
  $was = Read-Ids
  foreach ($n in 1..40) {
    # While what was dropped is put in its place there is a moment without them.
    foreach ($wait in 1..10) { $all = @(Get-Tiles); if ($all.Count -ge 2) { break }; Start-Sleep -Milliseconds 300 }
    if ($all.Count -lt 2) { Save-Picture "drags-none"; Say "drags: at $n the dock is $((Read-Config).edge), with $(@((Read-Config).pinned).Count) things"; Trouble "drags: $($all.Count) tiles at $n, 3 s long"; break }
    $a = $all | Get-Random; $b = $all | Get-Random; Point-At $a.X $a.Y 2; Do-Mouse 2; Point-At ($b.X + (Get-Random -Minimum -30 -Maximum 30)) $b.Y 10; Start-Sleep -Milliseconds (Get-Random -Minimum 20 -Maximum 260)
    switch ($n % 4) { 0 { Send-Keys '{ESC}'; Do-Mouse 4 } 1 { Click-Right; Do-Mouse 4 } default { Do-Mouse 4 } }
    Start-Sleep -Milliseconds 350; if ($n % 10 -eq 0) { Save-Picture "drags-$n" }
    # A menu that a right button opened is not what is looked at.
    Send-Keys '{ESC}'
  }
  Start-Sleep -Seconds 1; $now = Read-Ids | Where-Object { $_ -in $was }
  $lost = $was | Where-Object { $_ -notin $now }; if ($lost) { Trouble "drags lost: $($lost -join ' ')" }
  $twice = (Read-Ids | Group-Object | Where-Object Count -gt 1).Name; if ($twice) { Trouble "drags doubled: $twice" }
  Say "after 40 drags: $((Read-Config).pinned.id -join ' ')"
}
Use-Booki 'takes-off' @{} {
  # Up from a group is the way to its list, and not out of the dock.
  foreach ($n in 1..6) {
    $was = (Read-Ids) -join ' '; $tile = @(Get-Tiles) | Where-Object Name -ne 'Tools' | Get-Random; Point-At $tile.X $tile.Y 2; Do-Mouse 2; Point-At $tile.X ($tile.Y - 115) 12; Start-Sleep -Milliseconds 250; Do-Mouse 4; Start-Sleep -Milliseconds 900
    $less = (Read-Ids) -join ' '; if ($less -eq $was) { Trouble "takes-off: $($tile.Name) stayed"; Save-Picture "takes-off-$n"; continue }
    $panel = @(Get-Windows 'BookiPanel')[0]; $undo = if ($panel) { $panel.FindAll('Children', $everything) | Where-Object { $_.Current.Name -eq 'Undo' } | Select-Object -First 1 }
    if (-not $undo) { Trouble "takes-off: no undo for $($tile.Name)"; continue }
    $at = $undo.Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Click; Start-Sleep -Milliseconds 700
    if (((Read-Ids) -join ' ') -ne $was) { Trouble "takes-off: $($tile.Name) did not come back" }
  }
  # All of it at once, as it comes to a PC that was busy: it is taken off too.
  foreach ($n in 1..3) {
    $was = (Read-Ids) -join ' '; $tile = Get-Tile 'Character'; Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 300
    # Its way goes in the same queue as its buttons, as a hand's does: put there at once it could come before them.
    $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; Do-Mouse 2; [Booki.Hand]::mouse_event(0x8001, [int](($tile.X + 0.5) * 65536 / $all.Width), [int](($tile.Y - 139.5) * 65536 / $all.Height), 0, $none); Do-Mouse 4; Start-Sleep -Milliseconds 1500
    if (((Read-Ids) -join ' ') -eq $was) { Trouble 'takes-off: a gesture that came at once was lost' } else { Click-Named 'Undo'; Start-Sleep -Milliseconds 900; if (((Read-Ids) -join ' ') -ne $was) { Trouble 'takes-off: and it did not come back' } }
  }
  Point-At 5 5; Say "taken off and put back: $((Read-Config).pinned.id -join ' ')"
}
# A film plays, and the click that was for the notch comes when its card has opened under the hand.
$env:BOOKI_TELLS = '1'; $env:BOOKI_SAMPLE = @{ media = @{ title = 'A film of two hours'; artist = 'Some Player'; playing = $true; position_ms = 1200000; duration_ms = 7200000; can_seek = $true } } | ConvertTo-Json -Depth 5
foreach ($keys in 'keys', 'see', 'all') {
  Use-Booki "film-$keys" @{ autoHideMode = 'edge'; notchMode = 'floating'; notchLive = @{ hoverPreview = $true; film = $keys } } {
    $told = { @(Get-Content (Join-Path $Out "film-$keys.log") | Where-Object { $_ -match 'what plays is taken' }).Count }
    $find = { Get-Windows 'BookiHands' | Where-Object { $_.Current.BoundingRectangle.Width -lt 400 -and -not $_.Current.IsOffscreen } | Select-Object -First 1 }
    # Whenever it comes: before the card is there, as it opens, as it grows and once it is whole.
    foreach ($wait in 60, 250, 450, 700, 900, 1100, 1600, 2400, 3400) {
      Point-At 512 200; Start-Sleep -Milliseconds 2200; $pill = & $find; if (-not $pill) { Trouble "film, ${keys}: there is no notch"; Save-Picture "film-$keys-none"; return }
      $at = $pill.Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Start-Sleep -Milliseconds $wait
      if ($wait -eq 1600) { Save-Picture "film-$keys" }
      Click; Start-Sleep -Milliseconds 900; if ($wait -eq 1600) { Save-Picture "film-$keys-after" }
      if (-not (Get-Tile 'Character')) { Trouble "film, ${keys}: a click after $wait ms did not open the dock"; Save-Picture "film-$keys-$wait" }
    }
    $moved = & $told; Say "film, ${keys}: 9 clicks, the film was moved $moved times"; if ($moved) { Trouble "film, ${keys}: a click moved the film" }
    # Dragged on purpose, it goes only where somebody has asked for that.
    Point-At 512 200; Start-Sleep -Milliseconds 2200; $at = (& $find).Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Start-Sleep -Milliseconds 1700
    $bar = Get-Windows 'BookiPanel' | ForEach-Object { $_.FindAll('Descendants', $everything) } | Where-Object { $_.Current.Name -eq 'Position in the song' } | Select-Object -First 1
    if ($bar) { $at = $bar.Current.BoundingRectangle; $y = [int]($at.Y + $at.Height / 2); Point-At ([int]($at.X + 20)) $y 6; Do-Mouse 2; Point-At ([int]($at.X + $at.Width - 20)) $y 12; Start-Sleep -Milliseconds 200; Do-Mouse 4; Start-Sleep -Milliseconds 700 }
    elseif ($keys -eq 'all') { Trouble 'film, all: its bar is not there'; Save-Picture 'film-all-nobar' }
    $moved = & $told; Say "film, ${keys}: dragged, it was moved $moved times"; if (($moved -gt 0) -ne ($keys -eq 'all')) { Trouble "film, ${keys}: dragged, it was moved $moved times" }
  }
}
$env:BOOKI_SAMPLE = $null; Remove-Item Env:BOOKI_TELLS
# What somebody wants on the notch while nothing happens: a line of their own, and what comes next.
$soon = (Get-Date).AddMinutes(50); if ($soon.Date -ne (Get-Date).Date) { $soon = (Get-Date).Date.AddMinutes(1439) }
$task = @{ id = 'call'; text = 'Call Ana'; done = $false; remind = @{ at = $soon.ToString('HH:mm'); date = $soon.ToString('yyyy-MM-dd') } }
$plans = @($pins) + @(@{ id = 'focus'; kind = 'widget'; widget = 'focus'; style = @{ tasks = @($task) } })
foreach ($rest in 'none', 'text', 'next') {
  Use-Booki "rest-$rest" @{ autoHideMode = 'edge'; notchMode = 'floating'; pinned = $plans; notchLive = @{ hoverPreview = $true; rest = $rest; restText = 'One thing at a time' } } {
    Point-At 512 200; Start-Sleep -Milliseconds 2500; Save-Picture "rest-$rest"
    $pill = Get-Windows 'BookiHands' | Where-Object { $_.Current.BoundingRectangle.Width -lt 500 -and -not $_.Current.IsOffscreen } | Select-Object -First 1
    if (-not $pill) { Trouble "rest, ${rest}: there is no notch"; return }
    $at = $pill.Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Start-Sleep -Milliseconds 1700; Save-Picture "rest-$rest-card"
  }
}
# Pressed twice, out of habit: the second one neither opens what came under the hand nor undoes the first.
$charmaps = 1..9 | ForEach-Object { & $app "map$_" "Map $_" 'C:/Windows/System32/charmap.exe' }
function Click-Twice { Click; Start-Sleep -Milliseconds 90; Click }
Use-Booki 'twice' @{ autoHideMode = 'edge'; notchMode = 'floating'; pinned = $charmaps } {
  $many = { @(Get-Process charmap -ErrorAction SilentlyContinue).Count }
  foreach ($n in 1..3) {
    Point-At 512 200; Start-Sleep -Milliseconds 2200; $pill = Get-Windows 'BookiHands' | Where-Object { $_.Current.BoundingRectangle.Width -lt 400 -and -not $_.Current.IsOffscreen } | Select-Object -First 1
    if (-not $pill) { Trouble 'twice: there is no notch'; Save-Picture 'twice-none'; break }
    $at = $pill.Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Start-Sleep -Milliseconds 300; Click-Twice; Start-Sleep -Milliseconds 1800
    if (-not (Get-Tile 'Map')) { Trouble 'twice: the notch did not bring the dock'; Save-Picture "twice-dock-$n" }
    if (& $many) { Trouble "twice: the notch opened $(& $many) programs"; Get-Process charmap | Stop-Process -Force }
  }
  $tile = Get-Tile 'Map 3'; Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 700; Click-Twice; Start-Sleep -Seconds 4
  $now = & $many; Say "twice: a program that was shut was opened $now times"; if ($now -ne 1) { Trouble "twice: it was opened $now times" }
  # Behind another one, and pressed twice, it is in front and stays there.
  Start-Process notepad; Start-Sleep -Seconds 3; Point-At $tile.X ($tile.Y + 40); $tile = Get-Tile 'Map 3'
  if (-not $tile) { $at = (Get-Windows 'BookiHands' | Select-Object -First 1).Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Click; Start-Sleep -Milliseconds 1200; $tile = Get-Tile 'Map 3' }
  Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 700; Click-Twice; Start-Sleep -Seconds 2
  $one = Get-Process charmap -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1
  $state = if ($one) { $Auto::FromHandle($one.MainWindowHandle).GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Current.WindowVisualState } else { 'gone' }
  Say "twice: one that was open is $state"; if ("$state" -ne 'Normal') { Trouble "twice: one that was open is $state"; Save-Picture 'twice-open' }
}
Use-Booki 'twice-folder' @{} {
  foreach ($name in 'Things', 'Tools', 'Clock') {
    $tile = Get-Tile $name; Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 700; Click-Twice; Start-Sleep -Milliseconds 1500
    $there = [bool](Get-Windows 'BookiPanel'); Say "twice: ${name} is open: $there"; if (-not $there) { Trouble "twice: $name opened and shut"; Save-Picture "twice-$name" }
    # And once more, by itself, shuts it.
    Click; Start-Sleep -Milliseconds 900; if (Get-Windows 'BookiPanel') { Trouble "twice: $name does not shut"; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 500 }
  }
}
# What somebody turned off does not happen, however one insists.
$off = @{}; foreach ($one in 'wheelVolume', 'wheelLook', 'middle', 'doubleEmpty', 'dragOut', 'dragBar') { $off[$one] = $false }
Use-Booki 'gestures-off' @{ gestures = $off } {
  $was = (Read-Ids) -join ' '; $edge = (Read-Config).edge; $tile = Get-Tile 'Character'
  Point-At $tile.X $tile.Y 2; Do-Mouse 2; Point-At $tile.X ($tile.Y - 180) 12; Start-Sleep -Milliseconds 400; Do-Mouse 4; Start-Sleep -Milliseconds 1200
  if (((Read-Ids) -join ' ') -ne $was) { Trouble 'gestures: an icon was taken off' }
  $all = (Get-Windows 'BookiHands' | Sort-Object { $_.Current.BoundingRectangle.Width })[-1].Current.BoundingRectangle; $x = [int]$all.X + 4; $y = [int]($all.Y + $all.Height / 2)
  Point-At $x $y; Do-Mouse 2; Point-At 512 380 12; Start-Sleep -Milliseconds 500; Point-At 6 400 12; Start-Sleep -Milliseconds 400; Do-Mouse 4; Start-Sleep -Seconds 1
  if ((Read-Config).edge -ne $edge) { Trouble "gestures: the dock went to $((Read-Config).edge)" }
  Point-At $x $y; Click; Start-Sleep -Milliseconds 90; Click; Start-Sleep -Seconds 2
  $open = @(Get-Windows 'BookiPanel').Count; if ($open) { Trouble 'gestures: two clicks on a gap opened something' }; Say "gestures off: the same icons, at $((Read-Config).edge), $open windows"; Save-Picture 'gestures-off'
}
# The screen changes under it, and Windows' own shell starts again.
Use-Booki 'screen' @{} {
  $mode = [Booki.Hand+Mode]::new(); $mode.size = [System.Runtime.InteropServices.Marshal]::SizeOf($mode); $null = [Booki.Hand]::EnumDisplaySettingsW($null, -1, [ref]$mode); 
  foreach ($size in @(800, 600), @(1280, 1024), @(1024, 768)) {
    $mode.width = $size[0]; $mode.height = $size[1]; $mode.fields = 0x180000; $done = [Booki.Hand]::ChangeDisplaySettingsW([ref]$mode, 0); Start-Sleep -Seconds 3
    $real = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $bar = Get-Windows 'BookiHands' | Select-Object -First 1
    Say "screen $($size -join 'x') ($done): now $($real.Width)x$($real.Height), the bar at $($bar.Current.BoundingRectangle)"; Save-Picture "screen-$($size[0])"
  }
  Stop-Process -Name explorer -Force; Start-Sleep -Seconds 6; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer; Start-Sleep -Seconds 5 }
  Save-Picture 'screen-explorer-again'; $tile = Get-Tile 'Tools'; if ($tile) { Point-At $tile.X $tile.Y; Click; Start-Sleep -Seconds 1; Save-Picture 'screen-explorer-group' }
}
}
# What each thing leaves in memory once it is closed.
if ($Wild) {
  Use-Booki 'leaves' @{ pinned = $pins + $widgets } {
    function Open-Menu([string]$Of) { $tile = Get-Tile $Of; Point-At $tile.X $tile.Y; Click-Right; Start-Sleep -Milliseconds 450 }
    function Open-Tile([string]$Of) { $tile = Get-Tile $Of; Point-At $tile.X $tile.Y; Click; Start-Sleep -Milliseconds 1200 }
    function Close-Folders { foreach ($window in @((New-Object -ComObject Shell.Application).Windows())) { try { $window.Quit() } catch { } }; foreach ($n in 1..15) { if (-not @(Get-Windows 'CabinetWClass').Count) { break }; Start-Sleep -Milliseconds 200 }
      # Windows chooses another window when one is shut, and what is open of the dock goes with that, as it should: until it has.
      $was = [IntPtr]::Zero; $still = 0; foreach ($n in 1..25) { $now = [Booki.Hand]::GetForegroundWindow(); if ($now -eq $was) { $still++ } else { $still = 0 }; if ($still -ge 5) { break }; $was = $now; Start-Sleep -Milliseconds 100 } }
    $bar = Get-Windows 'BookiHands' | Select-Object -First 1; $end = $bar.Current.BoundingRectangle
    $dock = { Point-At ([int]$end.X + 4) ([int]($end.Y + $end.Height / 2)); Click-Right; Start-Sleep -Milliseconds 450 }
    $things = [ordered]@{
      'nothing' = { Start-Sleep -Milliseconds 500 }
      'show in Explorer' = { Open-Menu 'Character'; Click-Named 'Move, icon, remove…'; Start-Sleep -Milliseconds 400; Click-Named 'Show in Explorer'; Start-Sleep -Milliseconds 1500; Close-Folders }
      'a folder in Explorer' = { Open-Tile 'Things'; Click-Named '*Explorer*'; Start-Sleep -Milliseconds 1500; Close-Folders }
      'recent files' = { Open-Menu 'Character'; Start-Sleep -Milliseconds 900 }
      'the launcher' = { & $dock; Click-Named 'Search apps'; Start-Sleep -Milliseconds 900; Send-Keys 'ch'; Start-Sleep -Milliseconds 900 }
      'the bin' = { Start-Process explorer 'shell:RecycleBinFolder'; Start-Sleep -Milliseconds 900; Close-Folders }
      'a folder' = { Open-Tile 'Things' }
      'add apps' = { & $dock; Click-Named 'Add apps*'; Start-Sleep -Milliseconds 2500 }
      'app updates' = { Open-Tile 'App updates' }
      'settings' = { & $dock; Click-Named 'Settings*'; Start-Sleep -Milliseconds 3500; Send-Keys '%{F4}' }
    }
    Say "leaves, at first: $(Show (Read-Health))"
    foreach ($name in $things.Keys) {
      foreach ($n in 1..6) { & $things[$name]; Send-Keys '{ESC}'; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 300 }
      Start-Sleep -Seconds 5; Save-Picture "leaves-$($name -replace ' ', '-')"; Say "leaves, after ${name}: $(Show (Read-Health))"
    }
    Start-Sleep -Seconds 90; Say "leaves, a while later: $(Show (Read-Health))"
  }
}
# A hand that does whatever it likes, a minute and a half each time.
$edges = if ($Wild) { 1..$Wild | ForEach-Object { ('bottom', 'right', 'top', 'left')[$_ % 4] + "-$_" } } else { 'bottom', 'right' }
$null = Get-Random -SetSeed (20261224 + $Wild)
foreach ($round in $edges) {
  $edge = ($round -split '-')[0]
  Use-Booki "wild-$round" @{ edge = $edge; pinned = @($pins | Where-Object { $_.id -notin 'explorer', 'charmap' }) + $widgets } {
    $until = (Get-Date).AddSeconds(90); $did = 0; $start = Read-Health
    while ((Get-Date) -lt $until) {
      if ($did % 10 -eq 0) { $places = @(Get-Tiles) + @(Get-Windows 'BookiPanel' | ForEach-Object { $at = $_.Current.BoundingRectangle; foreach ($k in 1..6) { [pscustomobject]@{ X = [int]($at.X + (Get-Random -Maximum 100) / 100 * $at.Width); Y = [int]($at.Y + (Get-Random -Maximum 100) / 100 * $at.Height) } } }); $running.Refresh(); if ($running.HasExited) {
          # The hand may well press Quit in Settings: then it ends as it should.
          # Its last words reach the file a moment after it is gone.
          $running.WaitForExit(); Start-Sleep -Seconds 1
          $asked = Select-String -Path (Join-Path $Out "wild-$round.log") -SimpleMatch 'Booki was closed from its Settings' -Quiet
          if ($asked) { Say "wild, ${round}: after $did things the hand pressed Quit" } else { Trouble "wild, ${round}: closed after $did things; the last ones: $($last -join ' ')"; Save-Picture "wild-$round-closed" }
          break
        } }
      if (-not $places.Count) { $did++; continue }
      $to = $places | Get-Random; $what = Get-Random -Maximum 12; $last = @($last) + "$what@$($to.X),$($to.Y)" | Select-Object -Last 30; $null = [Booki.Hand]::SetCursorPos($to.X, $to.Y); $did++
      switch ($what) { { $_ -le 3 } { Click } { $_ -in 4, 5 } { Click-Right } 6 { Do-Mouse 0x800 (Get-Random -InputObject 120, -120, 600, -600) } 7 { Send-Keys '{ESC}' } 8 { Do-Mouse 2; $on = $places | Get-Random; Point-At $on.X $on.Y 5; Do-Mouse 4 } 9 { Send-Keys (Get-Random -InputObject '{DOWN}', '{UP}', '{TAB}', '{RIGHT}', 'a', '{BACKSPACE}') } 10 { Click; Click } 11 { Do-Mouse 0x20; Do-Mouse 0x40 } }
      Start-Sleep -Milliseconds (Get-Random -Minimum 5 -Maximum 90)
    }
    Do-Mouse 4; Send-Keys '{ESC}'; Send-Keys '{ESC}'; Start-Sleep -Seconds 3; Save-Picture "wild-$round"; $end = Read-Health
    if ($end) { Say "wild, ${round}: $did things done, $(Show $start) -> $(Show $end)" }
    if ($end.MB -gt 90) { Start-Sleep -Seconds 60; $later = Read-Health; Say "wild, ${round}: a minute later, $(Show $later)"; 
      # The hand may have left Settings open, with all it shows: what counts is what stays once it is shut.
      $open = @(Get-Windows 'BookiPanel' | Where-Object { $_.Current.BoundingRectangle.Width -gt 600 }) | Select-Object -First 1; $most = 110
      if ($open) { $shut = $null; if ($open.TryGetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern, [ref]$shut)) { $shut.Close() } else { $open.SetFocus(); Start-Sleep -Milliseconds 400; Send-Keys '%{F4}' }; Start-Sleep -Seconds 20; $later = Read-Health; $most = 80; $left = @(Get-Windows 'BookiPanel' | Where-Object { $_.Current.BoundingRectangle.Width -gt 600 }).Count; Say "wild, ${round}: Settings was open ($left still is); without it, $(Show $later)" }
      if ($later.MB -gt $most) { Trouble "wild, ${round}: it keeps $($later.MB) MB" } }
  }
}
Get-ChildItem $Out -Filter *.log | ForEach-Object { Select-String -Path $_ -Pattern 'panicked|ERROR' | Select-Object -First 5 | ForEach-Object { Trouble $_.Line } }
Say 'the end'
