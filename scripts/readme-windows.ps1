# The pictures of the README, taken of Booki itself on a real Windows, with
# made-up notes and tasks. Needs a debug build: only that one takes samples.
[CmdletBinding()]
# -Film: the same desktop, filmed for a video instead (needs ffmpeg).
param([Parameter(Mandatory)][string]$Program, [string]$Out = 'bar', [switch]$Film, [switch]$Flow, [switch]$Large, [switch]$Moves, [switch]$Looks, [switch]$Pace)
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Run only on an isolated GitHub-hosted Windows runner' }
$null = New-Item -ItemType Directory -Force $Out; $Out = (Resolve-Path $Out).Path
$data = Join-Path $env:APPDATA 'Booki'
$version = (Get-Content (Join-Path $PSScriptRoot '../package.json') | ConvertFrom-Json).version
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Booki -Name Desk -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct Mode {
  [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; public short Spec, Driver, Size, Extra; public int Fields, X, Y, Turned, Fixed;
  public short Colour, Duplex, YRes, Option, Collate; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form; public short LogPixels; public int Bits, Width, Height, Flags, Rate, A, B, C, D, E, F, G, H; }
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string name, int which, ref Mode mode);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettingsW(ref Mode mode, int flags);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll", EntryPoint = "SetCursorPos")] static extern bool PutPointer(int x, int y); [DllImport("user32.dll", EntryPoint = "mouse_event")] static extern void Feel(uint what, int x, int y, int data, IntPtr more);
// Windows feels the mouse too, as when a hand moves it: a pointer that is only put elsewhere is no input for it.
public static bool SetCursorPos(int x, int y) { bool put = PutPointer(x, y); Feel(1, 0, 0, 0, IntPtr.Zero); return put; }
[DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, int data, IntPtr more);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(int action, int value, string text, int flags);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SetFlag(int action, int value, IntPtr on, int flags);
[DllImport("user32.dll")] public static extern int GetSystemMetrics(int which);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string kind, string name);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr of, IntPtr after, string kind, string name);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint what, IntPtr first, IntPtr second);
[StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr window, int what, out Box box, int size);
'@
function Say([string]$What) { $What | Tee-Object -Append (Join-Path $Out 'did.txt') }
$null = [Booki.Desk]::SetProcessDPIAware()
# With Windows' animations, which a server has off.
$null = [Booki.Desk]::SetFlag(0x1043, 0, [IntPtr]1, 3)
# The biggest screen it can be, up to the usual one.
$mode = [Booki.Desk+Mode]::new(); $mode.Size = [System.Runtime.InteropServices.Marshal]::SizeOf($mode); $best = $null; $nth = 0
while ([Booki.Desk]::EnumDisplaySettingsW([NullString]::Value, $nth++, [ref]$mode)) { if ($mode.Width -le 1920 -and $mode.Height -le 1080 -and (-not $best -or $mode.Width * $mode.Height -gt $best.Width * $best.Height)) { $best = $mode } }
if ($best) { Say "screen $($best.Width)x$($best.Height): $([Booki.Desk]::ChangeDisplaySettingsW([ref]$best, 0))"; Start-Sleep -Seconds 2 }
$wide = [Booki.Desk]::GetSystemMetrics(0); $tall = [Booki.Desk]::GetSystemMetrics(1); Say "it is ${wide}x$tall"
# A notice of the machine itself is not part of this, and it can come late.
function Close-Notices {
  foreach ($title in 'System Properties', 'Performance Options') {
    $one = [Booki.Desk]::FindWindowExW([IntPtr]::Zero, [IntPtr]::Zero, [NullString]::Value, $title)
    if ($one -ne [IntPtr]::Zero) { $null = [Booki.Desk]::PostMessageW($one, 0x111, [IntPtr]1, [IntPtr]::Zero); $null = [Booki.Desk]::ShowWindow($one, 0); Start-Sleep -Milliseconds 400 }
  }
}
Close-Notices
# It is ten in the morning on her pond, whenever these are taken.
$zone = Get-TimeZone -ListAvailable | Where-Object { -not $_.SupportsDaylightSavingTime -and $_.BaseUtcOffset.Minutes -eq 0 -and ([DateTime]::UtcNow.Hour + $_.BaseUtcOffset.Hours + 24) % 24 -eq 10 } | Select-Object -First 1
if ($zone) { Set-TimeZone -Id $zone.Id; [TimeZoneInfo]::ClearCachedData(); Say "it is $((Get-Date).ToString('HH:mm')) in $($zone.Id)" } else { Say 'there is no zone where it is ten now' }
# A clean desktop: a wallpaper of Windows, no icons, the taskbar out of the way.
$wall = Get-ChildItem 'C:/Windows/Web' -Recurse -Filter *.jpg | Sort-Object Length -Descending; Say "wallpapers: $(($wall | Select-Object -First 12 | ForEach-Object { $_.FullName.Substring(15) }) -join ', ')"
function Set-Ground([string]$File) { $null = [Booki.Desk]::SystemParametersInfoW(20, 0, $File, 3); $env:BOOKI_BEHIND = $File; Start-Sleep -Seconds 1 }
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' HideIcons 1 -Type DWord; Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' IconsOnly 0 -Type DWord
Set-ItemProperty 'HKCU:\Control Panel\Desktop' PaintDesktopVersion 0 -Type DWord
Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 5
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer; Start-Sleep -Seconds 4 }
foreach ($bar in 'Shell_TrayWnd') { $null = [Booki.Desk]::ShowWindow([Booki.Desk]::FindWindowW($bar, [NullString]::Value), 0) }

(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep -Seconds 1
function Save-Picture([string]$Label) {
  $image = [System.Drawing.Bitmap]::new($wide, $tall); $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen(0, 0, 0, 0, $image.Size); $image.Save((Join-Path $Out "$Label.png"), [System.Drawing.Imaging.ImageFormat]::Png); $on.Dispose(); $image.Dispose()
}
# Pictures one after another of a part of the screen, while something is done.
function Save-Clip([string]$Label, [int[]]$Box, [int]$Frames, [scriptblock]$Do) {
  $null = New-Item -ItemType Directory -Force (Join-Path $Out $Label); $all = @(); $watch = [Diagnostics.Stopwatch]::StartNew()
  foreach ($n in 0..($Frames - 1)) {
    & $Do $n
    $image = [System.Drawing.Bitmap]::new($Box[2], $Box[3]); $on = [System.Drawing.Graphics]::FromImage($image); $on.CopyFromScreen($Box[0], $Box[1], 0, 0, $image.Size); $on.Dispose(); $all += $image
    $rest = 50 * ($n + 1) - $watch.ElapsedMilliseconds; if ($rest -gt 0) { Start-Sleep -Milliseconds $rest }
  }
  Say "$Label`: $Frames pictures in $($watch.ElapsedMilliseconds) ms"
  foreach ($n in 0..($Frames - 1)) { $all[$n].Save((Join-Path $Out ('{0}/{1:d3}.png' -f $Label, $n)), [System.Drawing.Imaging.ImageFormat]::Png); $all[$n].Dispose() }
}
# Where the window of Settings, or a panel, is without its shadow.
$script:windows = @{}
function Save-Place([string]$Label, [int]$Wider = 600) {
  $one = [IntPtr]::Zero
  do {
    $one = [Booki.Desk]::FindWindowExW([IntPtr]::Zero, $one, 'BookiPanel', [NullString]::Value)
    if ($one -ne [IntPtr]::Zero -and [Booki.Desk]::IsWindowVisible($one)) {
      $box = [Booki.Desk+Box]::new(); $null = [Booki.Desk]::DwmGetWindowAttribute($one, 9, [ref]$box, 16)
      if ($box.Right - $box.Left -gt $Wider) { $script:windows[$Label] = @($box.Left, $box.Top, ($box.Right - $box.Left), ($box.Bottom - $box.Top)); $script:windows | ConvertTo-Json | Set-Content (Join-Path $Out 'windows.json'); return $box }
    }
  } while ($one -ne [IntPtr]::Zero)
}
function Push-Button([uint32]$Down = 2, [uint32]$Up = 4) { [Booki.Desk]::mouse_event($Down, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 50; [Booki.Desk]::mouse_event($Up, 0, 0, 0, [IntPtr]::Zero) }
function Move-Hand([int]$X, [int]$Y) { foreach ($step in 0..6) { $null = [Booki.Desk]::SetCursorPos($X - 30 + 5 * $step, $Y); Start-Sleep -Milliseconds 20 } }
function Send-Keys([string[]]$Keys) { foreach ($key in $Keys) { [System.Windows.Forms.SendKeys]::SendWait($key); Start-Sleep -Milliseconds 160 } }
# Where something of the bar is, as a screen reader finds it.
function Find-Tile([string]$Like) {
  $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiHands')
  foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $is)) {
    foreach ($one in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) {
      if ($one.Current.Name -like $Like) { $box = $one.Current.BoundingRectangle; return @([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2)) }
    }
  }
  $null = Say "nothing is called $Like"; @(2, 2)
}
function Open-Tile([string]$Like, [int]$Wait = 1600) { $at = Find-Tile $Like; Move-Hand $at[0] $at[1]; Push-Button; Start-Sleep -Milliseconds $Wait; $null = [Booki.Desk]::SetCursorPos(4, 4); Start-Sleep -Milliseconds 700 }

# What is on the dock: programs this machine has, with their own icons.
$apps = [ordered]@{ Chrome = 'C:/Program Files/Google/Chrome/Application/chrome.exe'; Edge = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'; Firefox = 'C:/Program Files/Mozilla Firefox/firefox.exe'
  Explorer = 'C:/Windows/explorer.exe'; Notepad = 'C:/Windows/System32/notepad.exe'; Paint = 'C:/Windows/System32/mspaint.exe'; Android = 'C:/Program Files/Android/Android Studio/bin/studio64.exe'
  'Visual Studio' = (Get-ChildItem 'C:/Program Files/Microsoft Visual Studio/*/*/Common7/IDE/devenv.exe' -ErrorAction SilentlyContinue | Select-Object -First 1).FullName; Docker = 'C:/Program Files/Docker/Docker/Docker Desktop.exe'
  'Registry Editor' = 'C:/Windows/regedit.exe'; 'Task Manager' = 'C:/Windows/System32/Taskmgr.exe'; 'Character Map' = 'C:/Windows/System32/charmap.exe'; Calculator = 'C:/Windows/System32/calc.exe'; PowerShell = 'C:/Program Files/PowerShell/7/pwsh.exe'; 'Remote Desktop' = 'C:/Windows/System32/mstsc.exe' }
$there = @($apps.Keys | Where-Object { $apps[$_] -and (Test-Path $apps[$_]) }); Say "programs: $($there -join ', ')"
function New-App([string]$Name) { @{ id = "a-$Name"; kind = 'app'; name = $Name; path = $apps[$Name] } }
$photos = Join-Path $env:USERPROFILE 'Pictures/Holidays'; $null = New-Item -ItemType Directory -Force $photos
$nth = 0; foreach ($one in $wall | Where-Object { $_.Length -gt 200KB } | Select-Object -First 10) { $nth++; Copy-Item $one.FullName (Join-Path $photos "Holiday $nth.jpg") }
$group = @('Notepad', 'Paint', 'Calculator', 'Character Map', 'PowerShell', 'Task Manager', 'Registry Editor', 'Remote Desktop') | Where-Object { $_ -in $there } | ForEach-Object { New-App $_ }
$pins = @('Chrome', 'Edge', 'Firefox', 'Explorer', 'Visual Studio') | Where-Object { $_ -in $there } | ForEach-Object { New-App $_ }
$widget = { param($kind, $style) @{ id = "w-$kind"; kind = 'widget'; widget = $kind; style = $style } }
$soon = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() + 1080000
$pins = @($pins) + @(@{ id = 'work'; kind = 'group'; name = 'Tools'; style = @{ color = '#6b69d6'; glyph = 'zap' }; children = @($group) }, @{ id = 'holidays'; kind = 'folder'; name = 'Holidays'; path = $photos }, @{ id = 'line'; kind = 'separator' },
  (& $widget 'clock' @{}), (& $widget 'weather' @{ city = 'Lisbon'; latitude = 38.72; longitude = -9.14 }), (& $widget 'system' @{ metrics = @('cpu', 'ram', 'disk', 'net') }), (& $widget 'media' @{}), (& $widget 'devices' @{}),
  (& $widget 'notes' @{ note = "Trip to Lisbon`nTickets, charger, umbrella`nAsk Ana about the hotel"; notes = @(@{ id = 'main'; text = "Trip to Lisbon`nTickets, charger, umbrella`nAsk Ana about the hotel"; at = 2 }, @{ id = 'b'; text = 'Ideas for the garden'; at = 1 }); activeNote = 'main' }),
  (& $widget 'focus' @{ minutes = 25; endsAt = $soon; tasks = @(@{ id = 'a'; text = 'Call Ana'; remind = @{ at = '17:30'; days = @(); date = (Get-Date).AddDays(1).ToString('yyyy-MM-dd') } }, @{ id = 'b'; text = 'Buy bread'; done = $true }) }))
$today = (Get-Date).Date; $hour = $today.AddHours((Get-Date).Hour); $hours = 0..7 | ForEach-Object { $hour.AddHours($_).ToString('yyyy-MM-ddTHH:mm') }
$weather = @{ current = @{ time = $hours[0]; temperature_2m = 19.4; weather_code = 1; is_day = 1 }
  hourly = @{ time = $hours; temperature_2m = @(19, 20, 21, 21, 20, 18, 17, 16); weather_code = @(1, 1, 0, 2, 2, 3, 61, 61); precipitation_probability = @(0, 0, 0, 5, 10, 25, 60, 55); is_day = @(1, 1, 1, 1, 1, 1, 0, 0) }
  daily = @{ time = @(0..3 | ForEach-Object { $today.AddDays($_).ToString('yyyy-MM-dd') }); weather_code = @(1, 61, 2, 0); temperature_2m_max = @(21, 18, 20, 23); temperature_2m_min = @(13, 12, 11, 13); precipitation_probability_max = @(10, 70, 15, 0) } }
$env:BOOKI_SAMPLE = @{
  weather = $weather
  media = @{ title = 'Sunset'; artist = 'Sample Artist'; playing = $true; position_ms = 83000; duration_ms = 214000; can_seek = $true }; volume = @(62, $false); battery = @(78, $true)
  devices = @(@{ name = 'Headphones'; level = 72; kind = 'headset'; source = 'bluetooth'; parts = @(70, 60, 40) }, @{ name = 'Mouse'; level = 34; kind = 'mouse'; source = 'hidpp' }, @{ name = 'Keyboard'; level = 88; kind = 'keyboard'; source = 'bluetooth' })
} | ConvertTo-Json -Depth 5 -Compress
function Use-Booki([string]$Label, [hashtable]$Look, [string]$Page, [scriptblock]$Then) {
  $null = New-Item -ItemType Directory -Force $data; Get-ChildItem $data -File | Where-Object Name -ne 'wallpaper.json' | Remove-Item -Force
  $config = @{ pinned = $pins; theme = 'dark'; autoHideMode = 'off'; captureVisible = $true; onboarded = $true; seenVersion = $version; settingsRev = 16; language = 'en'; iconSize = 46; spacing = 7; edgeGap = 14; magnification = $true; zoom = 1.35 }
  foreach ($key in $Look.Keys) { $config[$key] = $Look[$key] }
  $config | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $data 'config.json') -Encoding utf8NoBOM
  $env:BOOKI_PREFS = if ($Page) { $Page } else { $null }; $null = [Booki.Desk]::SetCursorPos(4, 4)
  $running = Start-Process -FilePath $Program -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out "$Label.log"); Start-Sleep -Seconds 12
  Close-Notices; Save-Picture $Label; if ($Then) { try { & $Then } catch { Say "$Label`: $_" } }
  Stop-Process -Id $running.Id -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1
}
# The pond of Booki, by day and by night, and the water alone.
$grounds = Join-Path $PSScriptRoot '../tools/presentation/grounds'
function Use-Ground([string]$Name) { Remove-Item (Join-Path $data 'wallpaper.json') -ErrorAction SilentlyContinue; Set-Ground (Resolve-Path (Join-Path $grounds "$Name.png")).Path }
function Save-Panel([string]$Like, [string]$Label, [int]$Wait = 2600) { Open-Tile $Like $Wait; Close-Notices; Save-Picture $Label; $null = Save-Place $Label 200; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 700 }
if ($Film -or $Flow -or $Large -or $Moves -or $Looks -or $Pace) {
  # Smooth, as a hand goes: from where it is to there in so many ms.
  function Slide-To([double]$X, [double]$Y, [int]$Ms = 600) {
    $from = [System.Windows.Forms.Cursor]::Position; $watch = [Diagnostics.Stopwatch]::StartNew()
    do { $u = [Math]::Min(1.0, $watch.ElapsedMilliseconds / [double]$Ms); $e = $u * $u * (3 - 2 * $u); $null = [Booki.Desk]::SetCursorPos([int]($from.X + ($X - $from.X) * $e), [int]($from.Y + ($Y - $from.Y) * $e)); Start-Sleep -Milliseconds 6 } while ($u -lt 1.0)
  }
  function Find-In([string]$Class, [string]$Like) {
    foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, $Class))) {
      foreach ($one in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) { if ($one.Current.Name -like $Like) { $box = $one.Current.BoundingRectangle; return @([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2)) } }
    }
  }
  function Film-It([string]$Label, [scriptblock]$Do) {
    $info = [Diagnostics.ProcessStartInfo]::new('ffmpeg', "-y -loglevel error -f gdigrab -framerate 60 -draw_mouse 1 -i desktop -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p `"$(Join-Path $Out "$Label.mp4")`""); $info.RedirectStandardInput = $true; $info.UseShellExecute = $false
    $camera = [Diagnostics.Process]::Start($info); Start-Sleep -Milliseconds 1500; $watch = [Diagnostics.Stopwatch]::StartNew(); $script:marks = @{}
    try { & $Do $watch } catch { Say "$Label`: $_" }
    Start-Sleep -Milliseconds 700; $camera.StandardInput.Write('q'); $null = $camera.WaitForExit(30000); Say "$Label`: $($watch.ElapsedMilliseconds) ms, $(($script:marks.GetEnumerator() | Sort-Object Value | ForEach-Object { "$($_.Key) $($_.Value)" }) -join ', ')"
  }
  function Mark([string]$What) { $script:marks[$What] = $watch.ElapsedMilliseconds }
  $half = [int]($wide / 2); $home2 = @(960, 620)
  # Apps in the colours of the pond: any app takes a picture of one's own as its icon. What tells them apart to Booki is the program, here an empty file with its name.
  $art = (Resolve-Path (Join-Path $PSScriptRoot '../tools/presentation/icons')).Path; $made = Join-Path $env:TEMP 'apps'; $null = New-Item -ItemType Directory -Force $made
  $own = [ordered]@{ Browser = 'browser firefox'; Mail = 'mail thunderbird'; Music = 'music vlc'; Photos = 'photos photos'; Code = 'code code'; Chat = 'chat telegram'; Notes = 'notes obsidian'; Calendar = 'calendar calendar'; Movies = 'video mpv'; Paint = 'paint krita'; Books = 'books kindle'; Games = 'games itch'; Camera = 'camera obs'; Maps = 'maps maps'; Store = 'store store' }
  $wears = { param($name) $icon, $file = $own[$name].Split(' '); $path = Join-Path $made "$file.exe"; if (-not (Test-Path $path)) { $null = New-Item -ItemType File $path }; @{ id = "o-$name"; kind = 'app'; name = $name; path = $path; icon = (Join-Path $art "$icon.png") } }
  $inside = { param($id, $name, $colour, $names) @{ id = $id; kind = 'group'; name = $name; style = @{ color = $colour }; children = @($names | ForEach-Object { $one = & $wears $_; $one.id = "$id-$_"; $one }) } }
  $album = @{ id = 'holidays'; kind = 'folder'; name = 'Holidays'; path = $photos; icon = (Join-Path $art 'folder.png') }
  $ink = @{ surfaceStyle = 'ink'; colorSource = 'custom'; accent = '#dfaa75'; cornerRadius = 18; iconSize = 50; spacing = 8 }
  $keepsake = "Trip to Lisbon`nTickets, charger, umbrella"
  $nice = @((& $wears 'Browser'), (& $wears 'Mail'), (& $wears 'Chat'), (& $wears 'Code'), (& $inside 'studio' 'Studio' '#e67f45' @('Paint', 'Photos', 'Camera', 'Movies', 'Music', 'Notes', 'Books', 'Maps')), (& $inside 'play' 'Play' '#3f7f78' @('Games', 'Movies', 'Music', 'Store')), $album, @{ id = 'line'; kind = 'separator' },
    (& $widget 'clock' @{}), (& $widget 'weather' @{ city = 'Lisbon'; latitude = 38.72; longitude = -9.14 }), (& $widget 'system' @{ metrics = @('cpu', 'ram', 'disk') }), (& $widget 'media' @{ color = '#7d4470' }),
    (& $widget 'notes' @{ color = '#e39a1c'; note = $keepsake; notes = @(@{ id = 'main'; text = $keepsake; at = 2 }); activeNote = 'main' }), (& $widget 'focus' @{ color = '#e67f45'; minutes = 25; endsAt = $soon; tasks = @(@{ id = 'a'; text = 'Call Ana' }) }))
  $messy = @((& $wears 'Paint'), (& $wears 'Games'), (& $widget 'clock' @{}), (& $wears 'Mail'), (& $wears 'Movies'), (& $wears 'Notes'), (& $widget 'weather' @{ city = 'Lisbon'; latitude = 38.72; longitude = -9.14 }), (& $wears 'Browser'), (& $wears 'Books'), (& $wears 'Music'), $album, (& $wears 'Chat'), (& $wears 'Camera'), (& $wears 'Code'), (& $wears 'Photos'), (& $wears 'Calendar'), @{ id = 'her'; kind = 'widget'; widget = 'assistant' })
  # Settings in a window as large as the screen, and a conversation in it.
  if ($Large) {
    Use-Ground 'day'; $env:BOOKI_ANSWERS = Join-Path $env:TEMP 'answers.txt'
    $grow = { $null = [Booki.Desk]::SetCursorPos(4, 4); Send-Keys '^{ESC}'; Start-Sleep -Milliseconds 500; Send-Keys '{ESC}' }
    $own = { param($Name) foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiPanel'))) { if ($window.Current.Name -like '*Settings*') { return $window } } }
    foreach ($page in 'home', 'apps', 'widgets', 'dock', 'notch', 'appearance', 'profiles', 'activity', 'plugins', 'system') {
      Use-Booki "wide-$page" (@{ theme = 'light'; pinned = $nice } + $ink) $page { $window = & $own; if ($window) { $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).SetWindowVisualState('Maximized') }; Start-Sleep -Milliseconds 1500; Save-Picture "wide-$page" }
    }
    '{"say": "On it. The ones you use most go first, and the rest in groups with a name. If you would rather keep something out of its group, tell me which and I leave it at hand.", "do": ["tidy"], "settings": {"theme": "dark", "iconSize": 44, "autoHideMode": "smart", "magnification": false}, "remember": ["Likes a tidy dock"], "next": ["Bring it back by day", "Make it smaller"]}' | Set-Content $env:BOOKI_ANSWERS -Encoding utf8NoBOM
    foreach ($big in $false, $true) {
      $label = if ($big) { 'chat-wide' } else { 'chat' }
      Use-Booki $label (@{ theme = 'light'; pinned = $messy } + $ink) 'assistant' {
        if ($big) { $window = & $own; if ($window) { $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).SetWindowVisualState('Maximized') }; Start-Sleep -Milliseconds 1200 }
        Save-Picture "$label-1"; Send-Keys 'Tidy up my dock, and make it dark and out of my way'; Start-Sleep -Milliseconds 300; Save-Picture "$label-2"; Send-Keys '{ENTER}'; Start-Sleep -Milliseconds 6500; Save-Picture "$label-3"
        $yes = Find-In 'BookiPanel' 'Apply'; if ($yes) { Move-Hand $yes[0] $yes[1]; Push-Button; Start-Sleep -Milliseconds 2500; Save-Picture "$label-4" } else { Say "$label`: nothing to apply is in sight" }
        $more = Find-In 'BookiPanel' 'Actions and memory'; if ($more) { Move-Hand $more[0] $more[1]; Push-Button; Start-Sleep -Milliseconds 1200; Save-Picture "$label-5" }
      }
    }
    $env:BOOKI_ANSWERS = $null; $env:BOOKI_SAMPLE = $null; $env:BOOKI_PREFS = $null; return
  }
  # Each material over what people have behind, and the page where it is chosen.
  if ($Looks) {
    $few = $nice | Select-Object -First 9; $few = @($few) + @((& $widget 'clock' @{}), (& $widget 'system' @{ metrics = @('cpu', 'ram') }))
    foreach ($ground in 'day', 'night', 'bloom') {
      if ($ground -eq 'bloom') { $null = Set-Ground 'C:/Windows/Web/Wallpaper/Windows/img0.jpg' } else { Use-Ground $ground }
      $theme = if ($ground -eq 'night') { 'dark' } else { 'light' }
      foreach ($one in @('ink', 60), @('ink', 0), @('glass', 60), @('solid', 60)) {
        $look = @{ theme = $theme; pinned = $few; surfaceStyle = $one[0]; materialStrength = $one[1]; surfaceColor = $(if ($one[0] -eq 'solid') { 'wallpaper' } else { 'auto' }); cornerRadius = 17; iconSize = 50; spacing = 8; appTiles = ($one[1] -eq 0) }
        Use-Booki "look-$ground-$($one[0])-$($one[1])" $look '' $(if ($one[0] -ne 'solid' -and $one[1] -eq 60) { { $tile = Find-Tile 'System*'; Move-Hand $tile[0] $tile[1]; Push-Button; Start-Sleep -Milliseconds 1500; Save-Picture "look-$ground-$($one[0])-system"; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 900; $tile = Find-Tile 'Studio*'; Move-Hand $tile[0] $tile[1]; Push-Button; Start-Sleep -Milliseconds 1500; Save-Picture "look-$ground-$($one[0])-group"; $app = Find-Tile 'Mail*'; Move-Hand $app[0] $app[1]; Push-Button 8 16; Start-Sleep -Milliseconds 1200; Save-Picture "look-$ground-$($one[0])-menu"; Send-Keys '{ESC}' } }) }
    }
    Use-Ground 'day'
    foreach ($theme in 'light', 'dark') { Use-Booki "page-$theme" @{ theme = $theme; pinned = $few } 'appearance' { Move-Hand 1100 620; foreach ($n in 1..3) { foreach ($k in 1..5) { [Booki.Desk]::mouse_event(0x800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep -Milliseconds 700; Save-Picture "page-$theme-$n" } } }
    $env:BOOKI_SAMPLE = $null; return
  }
  # How quick it is to the eye (scripts/pace.py). Only the part of the screen where it happens, for more pictures a second, and a lamp in its corner that turns when a button is let go.
  if ($Pace) {
    $env:BOOKI_PACE = '1'; Use-Ground 'day'; $lamp = [System.Windows.Forms.Form]@{ FormBorderStyle = 'None'; ShowInTaskbar = $false; TopMost = $true; StartPosition = 'Manual'; BackColor = 'Black' }
    $lamp.Show(); $lamp.SetBounds(360, 420, 36, 36); $lamp.Refresh(); $script:told = @()
    $turn = { param($Name) $script:told += $Name; $lamp.BackColor = if ($lamp.BackColor.Name -eq 'Black') { 'White' } else { 'Black' }; $lamp.Refresh() }
    $press = { param($Name, $What, $Wait = 900, [uint32]$Down = 2, [uint32]$Up = 4) if ($What) { Slide-To $What[0] $What[1] 150 }; Start-Sleep -Milliseconds 650; [Booki.Desk]::mouse_event($Down, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; & $turn $Name; [Booki.Desk]::mouse_event($Up, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds $Wait }
    $types = { param($Name, $Keys, $Wait = 800) & $turn $Name; [System.Windows.Forms.SendKeys]::SendWait($Keys); Start-Sleep -Milliseconds $Wait }
    $shoot = { param($Label, $Do) $script:told = @(); $file = Join-Path $Out "$Label.mp4"
      $info = [Diagnostics.ProcessStartInfo]::new('ffmpeg', "-y -loglevel error -f gdigrab -framerate 60 -draw_mouse 0 -offset_x 360 -offset_y 420 -video_size 1200x660 -i desktop -c:v libx264 -preset ultrafast -crf 14 -pix_fmt yuv420p `"$file`""); $info.RedirectStandardInput = $true; $info.UseShellExecute = $false
      $camera = [Diagnostics.Process]::Start($info); Start-Sleep -Milliseconds 1500; try { & $Do } catch { Say "$Label`: $_" }; & $turn 'end'; Start-Sleep -Milliseconds 400; $camera.StandardInput.Write('q'); $null = $camera.WaitForExit(30000); Say "$Label`: $($script:told -join ', ')" }
    $ways = if ($env:BOOKI_WAYS) { $env:BOOKI_WAYS -split ' ' } else { @('') }
    foreach ($how in $ways) {
      $look = @{ theme = 'light'; pinned = $nice; magnification = $false } + $ink; if ($how) { $look.animations = $how -ne 'none' }
      Use-Booki "pace-panels$how" $look '' { $null = [Booki.Desk]::SetCursorPos(960, 460)
        $folder = Find-Tile 'Holidays*'; $group = Find-Tile 'Studio*'; $app = Find-Tile 'Mail*'; $clock = Find-Tile 'Clock*'
        & $shoot "pace-panels$how" { foreach ($n in 1..3) { & $press 'folder' $folder; & $press 'folder shuts' $null; & $press 'group' $group; & $types 'group shuts' '{ESC}'; & $press 'menu' $app 700 8 16; & $types 'menu shuts' '{ESC}'; & $press 'clock' $clock; & $types 'clock shuts' '{ESC}'; & $types 'finds' '^% '; & $types 'finds shuts' '{ESC}' } } }
      $look.autoHideMode = 'edge'; $look.notchMode = 'floating'
      Use-Booki "pace-dock$how" $look '' { $null = [Booki.Desk]::SetCursorPos(960, 460); Start-Sleep -Milliseconds 1500
        & $shoot "pace-dock$how" { foreach ($n in 1..4) { $pill = $null; foreach ($try in 1..20) { $pill = Find-In 'BookiHands' 'Show*'; if ($pill) { break }; Start-Sleep -Milliseconds 200 }; if (-not $pill) { throw 'there is no notch' }; & $press 'dock' $pill 900; Slide-To 960 460 150; & $turn 'leaves'; Start-Sleep -Milliseconds 1700 } } }
    }
    $lamp.Close(); $env:BOOKI_SAMPLE = $null; return
  }
  # Everything that moves, one after another, to be looked at picture by picture.
  if ($Moves) {
    Use-Ground 'day'; $away = { $null = [Booki.Desk]::SetCursorPos(960, 420) }
    $press = { param($Name, $What, $Wait = 1100) Slide-To $What[0] $What[1] 200; Start-Sleep -Milliseconds 700; Mark $Name; Push-Button; Start-Sleep -Milliseconds $Wait }
    Use-Booki 'moves-panels' (@{ theme = 'light'; pinned = $nice; magnification = $false } + $ink) '' { & $away
      $folder = Find-Tile 'Holidays*'; $group = Find-Tile 'Studio*'; $app = Find-Tile 'Mail*'; $clock = Find-Tile 'Clock*'
      Film-It 'moves-panels' { param($watch)
        & $press 'folder' $folder; & $press 'folderShuts' $folder; & $press 'group' $group; Slide-To 960 420 200; Mark 'groupShuts'; Push-Button; Start-Sleep -Milliseconds 1000
        Slide-To $app[0] $app[1] 200; Start-Sleep -Milliseconds 500; Mark 'menu'; Push-Button 8 16; Start-Sleep -Milliseconds 900; Mark 'menuShuts'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 900
        & $press 'clock' $clock; Mark 'clockShuts'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 900; Slide-To 960 420 200
        Mark 'finds'; [System.Windows.Forms.SendKeys]::SendWait('^% '); Start-Sleep -Milliseconds 1100; Mark 'findsShuts'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 900; Mark 'end' } }
    # Through the pages of one thing: folders in a folder, a folder in a group, a menu, the months.
    $trips = Join-Path $env:USERPROFILE 'Documents/Trips'; $few = @(Get-ChildItem $photos -File | Select-Object -First 9)
    foreach ($one in 'Lisbon', 'Kyoto', 'Oslo', 'Lisbon/Day 1', 'Lisbon/Day 2') { $null = New-Item -ItemType Directory -Force (Join-Path $trips $one) }
    foreach ($one in 'Tickets.pdf', 'Budget.xlsx', 'Lisbon/Hotel.docx', 'Lisbon/Map.txt', 'Lisbon/Ideas.txt', 'Lisbon/Day 2/Notes.txt') { Set-Content (Join-Path $trips $one) 'x' }
    foreach ($one in $few) { Copy-Item $one.FullName (Join-Path $trips 'Lisbon/Day 1') }
    $mixed = & $inside 'plans' 'Plans' '#3f7f78' @('Mail', 'Maps', 'Notes'); $mixed.children = @($mixed.children) + @(@{ id = 'plans-trips'; kind = 'folder'; name = 'All trips'; path = $trips })
    $walks = @(@{ id = 'trips'; kind = 'folder'; name = 'Trips'; path = $trips }, $mixed) + @($nice)
    Use-Booki 'moves-walk' (@{ theme = 'light'; pinned = $walks; magnification = $false } + $ink) '' { & $away
      $folder = Find-Tile 'Trips*'; $group = Find-Tile 'Plans*'; $app = Find-Tile 'Mail*'; $clock = Find-Tile 'Clock*'
      $in = { param($Mark, $Name) $one = Find-In 'BookiPanel' $Name; if ($one) { Slide-To $one[0] $one[1] 200; Start-Sleep -Milliseconds 350; Mark $Mark; Push-Button; Start-Sleep -Milliseconds 800 } else { Say "TROUBLE walk: there is no $Name" } }
      Film-It 'moves-walk' { param($watch)
        & $press 'folder' $folder; & $in 'enters' 'Lisbon'; & $in 'deeper' 'Day 1'; & $in 'back' 'Back*'; & $in 'first' 'Trips'; Mark 'shuts'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 700
        & $press 'group' $group; & $in 'fromGroup' 'All trips'; & $in 'inGroup' 'Kyoto'; & $in 'up' 'Back*'; & $in 'toGroup' 'Back*'; Mark 'groupShuts'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 700
        Slide-To $app[0] $app[1] 200; Start-Sleep -Milliseconds 500; Mark 'menu'; Push-Button 8 16; Start-Sleep -Milliseconds 900; & $in 'more' 'Move, icon*'; & $in 'lessMenu' 'Back*'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 600
        & $press 'clock' $clock; & $in 'nextMonth' 'Next month*'; & $in 'monthBack' 'Previous month*'; Mark 'end'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}') } }
    # With the dock out of the notch, and with nothing that moves.
    foreach ($how in 'fluid', 'none') {
      Use-Booki "moves-$how" (@{ theme = 'light'; pinned = $nice; magnification = $false; animations = ($how -ne 'none'); autoHideMode = 'edge'; notchMode = 'floating' } + $ink) '' { & $away
        Film-It "moves-$how" { param($watch) $pill = Find-In 'BookiHands' 'Show*'; Slide-To $pill[0] $pill[1] 250; Mark 'dock'; Push-Button; Start-Sleep -Milliseconds 900; $folder = Find-Tile 'Holidays*'; & $press 'folder' $folder; & $press 'folderShuts' $folder; Mark 'leaves'; Slide-To 960 420 200; Start-Sleep -Milliseconds 1500; Mark 'end' } }
    }
    Use-Booki 'moves-tiles' (@{ theme = 'light'; pinned = $nice } + $ink) '' { & $away
      $mail = Find-Tile 'Mail*'; $code = Find-Tile 'Code*'; $chat = Find-Tile 'Chat*'
      Film-It 'moves-tiles' { param($watch)
        Mark 'name'; Slide-To $mail[0] $mail[1] 300; Start-Sleep -Milliseconds 1000; Mark 'nextName'; Slide-To $chat[0] $chat[1] 200; Start-Sleep -Milliseconds 700; Mark 'noName'; Slide-To 960 420 200; Start-Sleep -Milliseconds 700
        Slide-To $mail[0] $mail[1] 200; $null = [Booki.Desk]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Mark 'drags'; Slide-To ($code[0] + 14) $code[1] 700; Mark 'drops'; [Booki.Desk]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
        $chat = Find-Tile 'Chat*'; Slide-To $chat[0] $chat[1] 200; [Booki.Desk]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Slide-To $chat[0] ($chat[1] - 260) 500; Mark 'leaves'; [Booki.Desk]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1300
        $undo = Find-In 'BookiPanel' 'Undo*'; if ($undo) { Slide-To $undo[0] $undo[1] 200; Mark 'undo'; Push-Button; Start-Sleep -Milliseconds 1200 } else { Say 'moves: there is no Undo' }; Mark 'end' } }
    Use-Booki 'moves-prefs' (@{ theme = 'light'; pinned = $nice } + $ink) 'notch' { & $away
      $in = { param($Name) $one = Find-In 'BookiPanel' $Name; if ($one) { Slide-To $one[0] $one[1] 200; Start-Sleep -Milliseconds 300; Mark $Name; Push-Button; Start-Sleep -Milliseconds 700 } else { Say "moves: there is no $Name" } }
      Film-It 'moves-prefs' { param($watch) & $in 'Focus timer'; & $in 'Floating notch'; & $in 'Hide and place'; & $in 'Hide in fullscreen'; & $in 'Never'; & $in 'Appearance'; & $in 'Apps and widgets'; & $in 'Home'; & $in 'Activity*'; & $in 'Home'; Mark 'end' } }
    # Over the taskbar; and with it hidden by Windows, from the end of the screen.
    Add-Type -Namespace Booki -Name Tray -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct Data { public int size; public System.IntPtr window; public uint call; public uint edge; public int l, t, r, b; public System.IntPtr param; } [DllImport("shell32.dll")] public static extern System.IntPtr SHAppBarMessage(uint what, ref Data data);'
    $tray = [Booki.Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value); $null = [Booki.Desk]::ShowWindow($tray, 5)
    foreach ($how in 'over', 'end') {
      $said = [Booki.Tray+Data]::new(); $said.size = [Runtime.InteropServices.Marshal]::SizeOf($said); $said.window = $tray; $said.param = [IntPtr]$(if ($how -eq 'end') { 1 } else { 0 }); $null = [Booki.Tray]::SHAppBarMessage(10, [ref]$said); Start-Sleep -Milliseconds 1500
      Use-Booki "moves-$how" (@{ theme = 'light'; pinned = $nice; magnification = $false; autoHideMode = 'edge'; notchMode = 'floating' } + $ink) '' { & $away
        Film-It "moves-$how" { param($watch) foreach ($n in 1, 2) { $pill = Find-In 'BookiHands' 'Show*'; if (-not $pill) { throw 'there is no notch' }; Slide-To $pill[0] $pill[1] 250; Mark "dock$n"; Push-Button; Start-Sleep -Milliseconds 1100; Mark "leaves$n"; Slide-To 960 420 200; Start-Sleep -Milliseconds 1700 }; Mark 'end' } }
    }
    $said.param = [IntPtr]::Zero; $null = [Booki.Tray]::SHAppBarMessage(10, [ref]$said); $null = [Booki.Desk]::ShowWindow($tray, 0)
    # How things move, seen in the viewer when it is turned on.
    Use-Booki 'moves-show' (@{ theme = 'light'; pinned = $nice } + $ink) 'appearance' { Move-Hand 1100 620; foreach ($k in 1..40) { [Booki.Desk]::mouse_event(0x800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 30; if ($k % 8 -eq 0) { Start-Sleep -Milliseconds 400; $one = Find-In 'BookiPanel' 'Animations'; if ($one -and $one[1] -gt 420 -and $one[1] -lt 780) { break } } }
      Film-It 'moves-show' { param($watch) foreach ($n in 1..4) { $name = "turn$n"; $one = Find-In 'BookiPanel' 'Animations'; if ($one) { Slide-To $one[0] $one[1] 200; Start-Sleep -Milliseconds 300; Mark $name; Push-Button; Start-Sleep -Milliseconds 3900 } else { Say "moves: there is no $name" } }; Mark 'end' } }
    Get-ChildItem $Out -Filter *.mp4 | ForEach-Object { Say "$($_.Name) $([int]($_.Length / 1KB)) KB" }; $env:BOOKI_SAMPLE = $null; return
  }
  # The dock out of the notch and into it, wherever they are and whatever hides it.
  if ($Flow) {
    Use-Ground 'day'
    $round = { param($watch)
      $pill = Find-In 'BookiHands' 'Show*'; if (-not $pill) { throw 'there is no notch' }
      Slide-To $pill[0] $pill[1] 300; Mark 'press'; Push-Button; Start-Sleep -Milliseconds 1300; Mark 'leaves'; Slide-To 960 560 250; Start-Sleep -Milliseconds 1700; Mark 'end' }
    foreach ($edge in 'bottom', 'top', 'left', 'right') {
      Use-Booki "flow-$edge" (@{ theme = 'light'; pinned = @($nice | Select-Object -First 11); edge = $edge; autoHideMode = 'edge'; notchMode = 'floating' } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 560); Film-It "flow-$edge" $round }
    }
    Use-Booki 'flow-tab' (@{ theme = 'dark'; pinned = $nice; notchPosition = 'start'; autoHideMode = 'edge'; notchMode = 'attached' } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 560); Film-It 'flow-tab' $round }
    # Turned round half way, again and again.
    Use-Booki 'flow-hurry' (@{ theme = 'light'; pinned = $nice; autoHideMode = 'edge'; notchMode = 'floating' } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 560)
      Film-It 'flow-hurry' { param($watch) $pill = Find-In 'BookiHands' 'Show*'; foreach ($n in 1..4) { Slide-To $pill[0] $pill[1] 120; Mark "press$n"; Push-Button; Start-Sleep -Milliseconds (120 * $n); Slide-To 960 560 90; Start-Sleep -Milliseconds (160 + 130 * $n) }; Start-Sleep -Milliseconds 1200; Mark 'end' } }
    # A window that wants the room.
    Use-Booki 'flow-smart' (@{ theme = 'light'; pinned = $nice; autoHideMode = 'smart'; notchMode = 'floating' } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 300)
      Film-It 'flow-smart' { param($watch) $code = "Add-Type -A System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.Text = 'Work'; `$f.StartPosition = 'Manual'; `$f.Left = 460; `$f.Top = 420; `$f.Width = 1000; `$f.Height = 640; `$f.BackColor = 'White'; `$t = New-Object Windows.Forms.Timer; `$t.Interval = 3500; `$t.add_Tick({ `$f.Close() }); `$t.Start(); `$f.Show(); `$f.Hide(); [Windows.Forms.Application]::Run(`$f)"
        Mark 'opens'; Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))); Start-Sleep -Milliseconds 8000; Mark 'end' } }
    # The notch under the pointer: its line, and then all of it.
    Use-Booki 'flow-hover' (@{ theme = 'light'; pinned = $nice; autoHideMode = 'edge'; notchMode = 'floating'; notchLive = @{ hoverPreview = $true } } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 560)
      Film-It 'flow-hover' { param($watch) $pill = Find-In 'BookiHands' 'Show*'; Mark 'over'; Slide-To $pill[0] $pill[1] 300; Start-Sleep -Milliseconds 2600; Mark 'leaves'; Slide-To 960 560 250; Start-Sleep -Milliseconds 1500; Mark 'end' } }
    # The notch, open, turns into the dock; the dot, opened to be read, stays beside it.
    foreach ($kind in 'floating', 'smart') {
      Use-Booki "flow-one-$kind" (@{ theme = 'light'; pinned = $nice; autoHideMode = 'edge'; notchMode = $kind; notchLive = @{ hoverPreview = $true } } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 560)
        Film-It "flow-one-$kind" { param($watch) $pill = Find-In 'BookiHands' 'Show*'; Slide-To $pill[0] $pill[1] 250; Start-Sleep -Milliseconds 1700; Mark 'press'; Push-Button; Start-Sleep -Milliseconds 1500; Slide-To 700 985 300; Start-Sleep -Milliseconds 900; Mark 'leaves'; Slide-To 960 560 250; Start-Sleep -Milliseconds 1500; Mark 'end' } }
    }
    # A panel, a group and a menu: each opens from what it was called from, and goes back.
    Use-Booki 'flow-panels' (@{ theme = 'light'; pinned = $nice } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 560); $group = Find-Tile 'Studio*'; $clock = Find-Tile 'Clock*'; $system = Find-Tile 'System*'
      Film-It 'flow-panels' { param($watch) Slide-To $group[0] $group[1] 250; Mark 'group'; Push-Button; Start-Sleep -Milliseconds 1100; if ($clock) { Slide-To $clock[0] $clock[1] 250; Mark 'clock'; Push-Button; Start-Sleep -Milliseconds 1100 }; if ($system) { Slide-To $system[0] $system[1] 250; Mark 'system'; Push-Button; Start-Sleep -Milliseconds 1100 }; Mark 'shuts'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 900; Mark 'end' } }
    # With the animations of Windows off nothing flows: it is there, or it is not.
    Add-Type -Namespace Booki -Name Calm -MemberDefinition '[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint what, uint a, System.IntPtr b, uint keep);'
    $null = [Booki.Calm]::SystemParametersInfo(0x1043, 0, [IntPtr]::Zero, 3)
    Use-Booki 'flow-calm' (@{ theme = 'light'; pinned = $nice; autoHideMode = 'edge'; notchMode = 'floating' } + $ink) '' { $null = [Booki.Desk]::SetCursorPos(960, 560); Film-It 'flow-calm' $round }
    $null = [Booki.Calm]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 3)
    Get-ChildItem $Out -Filter *.mp4 | ForEach-Object { Say "$($_.Name) $([int]($_.Length / 1KB)) KB" }; $env:BOOKI_SAMPLE = $null; return
  }
  # She is not in her pond: in the film she is drawn over it, and moves.
  # The icons, a group and a folder of photos.
  Use-Ground 'pond-day'
  Use-Booki 'film-dock' (@{ theme = 'light'; pinned = $nice } + $ink) '' {
    $null = [Booki.Desk]::SetCursorPos($home2[0], $home2[1]); $first = Find-Tile 'Browser*'; $studio = Find-Tile 'Studio*'; $album = Find-Tile 'Holidays*'; $row = $first[1]
    Film-It 'dock' { param($watch) Slide-To ($first[0] - 10) $row 700; Mark 'sweep'; Slide-To $album[0] $row 1500; Slide-To $first[0] $row 1300; Slide-To $studio[0] $row 600; Mark 'group'; Push-Button; Start-Sleep -Milliseconds 1700
      Slide-To $album[0] $row 400; Mark 'folder'; Push-Button; Start-Sleep -Milliseconds 2600; Mark 'end' }
  }
  # The dock goes away, and the notch is what is left.
  Use-Ground 'pond-night'
  Use-Booki 'film-notch' (@{ theme = 'dark'; pinned = $nice; autoHideMode = 'edge'; notchMode = 'floating'; notchAgents = $false; notchLive = @{ hoverPreview = $true } } + $ink) '' {
    $low = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom - 24; $null = [Booki.Desk]::SetCursorPos(760, 640)
    Film-It 'notch' { param($watch) Start-Sleep -Milliseconds 500; Slide-To $half $low 800; Mark 'over'; Start-Sleep -Milliseconds 2600; Mark 'press'; Push-Button; Start-Sleep -Milliseconds 1800; Slide-To 900 600 700; Mark 'leaves'; Start-Sleep -Milliseconds 1800; Mark 'end' }
  }
  # A dock in a mess, and she puts it right.
  Use-Ground 'pond-day'
  $env:BOOKI_ANSWERS = Join-Path $env:TEMP 'answers.txt'
  '{"say": "On it. The ones you use most go first, and the rest in groups with a name.", "do": ["tidy"]}' | Set-Content $env:BOOKI_ANSWERS -Encoding utf8NoBOM
  $album = @{ id = 'holidays'; kind = 'folder'; name = 'Holidays'; path = $photos; icon = (Join-Path $art 'folder.png') }
  Use-Booki 'film-magic' (@{ theme = 'light'; pinned = $messy } + $ink) '' {
    $null = [Booki.Desk]::SetCursorPos($home2[0], $home2[1])
    Film-It 'magic' { param($watch) $her = Find-In 'BookiHands' 'Assistant*'; Slide-To $her[0] $her[1] 700; Mark 'press'; Push-Button; Start-Sleep -Milliseconds 700; Slide-To ($her[0] - 420) ($her[1] - 420) 500; Mark 'types'
      foreach ($letter in 'Tidy up my dock, please'.ToCharArray()) { [System.Windows.Forms.SendKeys]::SendWait([string]$letter); Start-Sleep -Milliseconds 45 }; Start-Sleep -Milliseconds 250; Mark 'asks'; [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
      $yes = $null; foreach ($try in 1..80) { $yes = Find-In 'BookiPanel' 'Apply'; if ($yes) { break }; Start-Sleep -Milliseconds 100 }; Mark 'proposes'; Start-Sleep -Milliseconds 500; Slide-To $yes[0] $yes[1] 700; Mark 'applies'; Push-Button; Start-Sleep -Milliseconds 600; Slide-To ($yes[0] - 380) ($yes[1] - 160) 700; Start-Sleep -Milliseconds 2200; Mark 'end' }
  }
  $env:BOOKI_ANSWERS = $null; $env:BOOKI_SAMPLE = $null; $env:BOOKI_PREFS = $null
  Get-ChildItem $Out -Filter *.mp4 | ForEach-Object { Say "$($_.Name) $([int]($_.Length / 1KB)) KB" }; return
}
foreach ($one in @(@('light', 'day'), @('dark', 'night'))) {
  $tone, $ground = $one; Use-Ground $ground
  Use-Booki "hero-$tone" @{ theme = $tone } '' { Save-Panel 'Tools*' "group-$tone"; Save-Panel 'Holidays*' "gallery-$tone" 8000 }
  Use-Booki "home-$tone" @{ theme = $tone } 'home' { $null = Save-Place "home-$tone" }
  Use-Booki "appearance-$tone" @{ theme = $tone } 'appearance' {
    $box = Save-Place "appearance-$tone"; $null = [Booki.Desk]::SetCursorPos([int](($box.Left + $box.Right) / 2 + 60), $box.Bottom - 120); Start-Sleep -Milliseconds 200
    foreach ($n in 1..5) { [Booki.Desk]::mouse_event(0x800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 40 }
    $null = [Booki.Desk]::SetCursorPos(4, 4); Start-Sleep -Milliseconds 900; Save-Picture "styles-$tone"; $null = Save-Place "styles-$tone"
  }
  Use-Ground "water-$ground"
  Use-Booki "panels-$tone" @{ theme = $tone } '' {
    foreach ($panel in @(@('Weather*', 'weather'), @('System*', 'system'), @('Devices*', 'devices'), @('Note*', 'notes'), @('Focus*', 'focus'))) { Save-Panel $panel[0] "$($panel[1])-$tone" }
    Send-Keys '^% '; Start-Sleep -Milliseconds 900; Send-Keys '15{%} of 80'; Start-Sleep -Milliseconds 700; Save-Picture "launcher-$tone"; $null = Save-Place "launcher-$tone" 200; Send-Keys '{ESC}'
  }
}
# A clean and an upgraded x64 profile. No physical camera or microphone is started.
Use-Ground 'night'
Use-Booki 'pulse-off-es' @{ language = 'es'; parts = @{ plugins = $false }; mediaTools = @{ pulso = $true; estudio = $true } } 'pulso' $null
Use-Booki 'pulse-on-es' @{ language = 'es'; mediaTools = @{ pulse = $true } } 'pulso' $null
# One dock, six styles, short enough for the largest: those of Settings, as `styles()` in prefs/look.rs has them.
Use-Ground 'day'
foreach ($look in @(@{ n = 'booki'; surfaceStyle = 'ink'; spacing = 8 }, @{ n = 'windows'; surfaceStyle = 'ink'; surfaceColor = 'accent'; colorSource = 'windows'; iconSize = 40; spacing = 4; cornerRadius = 8 }, @{ n = 'desk'; surfaceStyle = 'solid'; surfaceColor = 'wallpaper'; colorSource = 'wallpaper'; spacing = 8; cornerRadius = 18 },
    @{ n = 'air'; surfaceStyle = 'none'; iconSize = 56; spacing = 10; cornerRadius = 12 }, @{ n = 'ink'; surfaceStyle = 'solid'; accent = '#8d96a3'; theme = 'dark'; iconSize = 44; cornerRadius = 22 }, @{ n = 'candy'; surfaceStyle = 'glass'; surfaceColor = 'accent'; accent = '#e8639b'; iconSize = 52; spacing = 8; cornerRadius = 24 })) {
  $config = @{ theme = 'light'; cornerRadius = 17; pinned = @($pins | Where-Object { $_.widget -notin 'notes', 'focus' }) }; foreach ($key in $look.Keys) { if ($key -ne 'n') { $config[$key] = $look[$key] } }
  Use-Booki "look-$($look.n)" $config '' $null
}
# What moves.
$half = [int]($wide / 2)
Use-Booki 'moves' @{ surfaceStyle = 'ink'; theme = 'light' } '' {
  $from = Find-Tile 'Chrome*'; $to = Find-Tile 'Weather*'; $row = $from[1]
  # The whole of what grows, there and back: a number with a point, or it goes in two jumps.
  Save-Clip 'clip-magnify' @(([Math]::Max(0, $from[0] - 90)), ($tall - 230), 1280, 230) 110 { param($n) $part = [Math]::Sin([Math]::Min(1.0, $n / 100.0) * [Math]::PI); $null = [Booki.Desk]::SetCursorPos([int]($from[0] - 50 + ($to[0] - $from[0] - 60) * $part), $row) }
  $tools = Find-Tile 'Tools*'; $folder = Find-Tile 'Holidays*'
  Save-Clip 'clip-folders' @(($half - 640), ($tall - 720), 1280, 720) 90 { param($n)
    if ($n -lt 12) { $null = [Booki.Desk]::SetCursorPos($tools[0] - 120 + 10 * $n, $row) } elseif ($n -eq 13 -or $n -eq 52) { Push-Button }
    elseif ($n -ge 40 -and $n -lt 51) { $null = [Booki.Desk]::SetCursorPos([int]($tools[0] + ($folder[0] - $tools[0]) * ($n - 40) / 10), $row) } }
}
# The Assistant, from what is asked to what is done, with an answer written beforehand.
function Find-Named([string]$Name) {
  $as = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiPanel'); $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $Name)
  foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $as)) { $one = $window.FindFirst('Children', $is); if ($one) { $box = $one.Current.BoundingRectangle; return @([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2)) } }
}
$env:BOOKI_ANSWERS = Join-Path $env:TEMP 'answers.txt'
'{"say": "Night it is. I make it dark and a little smaller, and it goes away while a window needs the room.", "settings": {"theme": "dark", "iconSize": 40, "autoHideMode": "smart"}, "remember": ["Likes a dark, small dock"], "next": ["Bring it back by day"]}' | Set-Content $env:BOOKI_ANSWERS -Encoding utf8NoBOM
Use-Booki 'assistant' @{ theme = 'light' } 'assistant' {
  $box = Save-Place 'assistant'; $ask = Find-Named "Ask or say what you want to change$([char]0x2026)"; if (-not $ask) { throw 'there is nowhere to ask' }
  Move-Hand $ask[0] $ask[1]; Push-Button; Start-Sleep -Milliseconds 300; $null = [Booki.Desk]::SetCursorPos(4, 4)
  $says = 'Dark, smaller, and out of my way'; $script:yes = $null
  Save-Clip 'clip-assistant' @($box.Left, $box.Top, ($box.Right - $box.Left), ($box.Bottom - $box.Top)) 250 { param($n)
    if ($n -ge 14 -and $n -lt 14 + 2 * $says.Length) { if ($n % 2 -eq 0) { [System.Windows.Forms.SendKeys]::SendWait([string]$says[($n - 14) / 2]) } } elseif ($n -eq 84) { [System.Windows.Forms.SendKeys]::SendWait('{ENTER}') }
    elseif ($n -ge 190 -and -not $script:yes) { $script:yes = Find-Named 'Apply'; if ($script:yes) { Move-Hand $script:yes[0] $script:yes[1]; Push-Button } } }
  Say "assistant: it was applied: $([bool]$script:yes)"; Save-Picture 'assistant-done'
}
Remove-Item Env:BOOKI_ANSWERS
$sample = $env:BOOKI_SAMPLE | ConvertFrom-Json -AsHashtable; $sample.agents = @(@{ provider = 'opencode'; state = 'working'; since = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - 200000 }); $env:BOOKI_SAMPLE = $sample | ConvertTo-Json -Depth 5 -Compress
# Out of the way or not, the taskbar keeps its place, and the notch is above it.
$row = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom - 24
Use-Ground 'night'
Use-Booki 'notch' @{ autoHideMode = 'edge'; notchMode = 'floating'; notchAgents = $true; notchLive = @{ hoverPreview = $true } } '' {
  Save-Clip 'clip-notch' @(($half - 480), ($tall - 320), 960, 320) 90 { param($n)
    if ($n -lt 20) { $null = [Booki.Desk]::SetCursorPos($half - 300 + 15 * $n, $row) } elseif ($n -gt 74) { $null = [Booki.Desk]::SetCursorPos($half + 20 * ($n - 74), $row - 60 - 8 * ($n - 74)) } }
}
$env:BOOKI_SAMPLE = $null; $env:BOOKI_PREFS = $null
