# The bar and what opens beside it on a real Windows, in pictures. Runs Booki
# Dev, whose data is its own.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Program, [string]$Out = 'bar', [string]$Only = '')
. (Join-Path $PSScriptRoot 'read-config.ps1')
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
$data = Join-Path $env:APPDATA 'Booki Dev'
$version = (Get-Content (Join-Path $PSScriptRoot '../package.json') | ConvertFrom-Json).version
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Booki -Name Hand -MemberDefinition @'
[DllImport("user32.dll", EntryPoint = "SetCursorPos")] static extern bool PutPointer(int x, int y); [DllImport("user32.dll", EntryPoint = "mouse_event")] static extern void Feel(uint what, int x, int y, int data, IntPtr more);
// Windows feels the mouse too, as when a hand moves it: a pointer that is only put elsewhere is no input for it.
public static bool SetCursorPos(int x, int y) { bool put = PutPointer(x, y); Feel(1, 0, 0, 0, IntPtr.Zero); return put; }
[DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, int data, IntPtr more);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SetFlag(int action, int value, IntPtr on, int flags);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(int action, int value, string text, int flags);
'@

$screen = [System.Windows.Forms.Screen]::PrimaryScreen
$area = $screen.WorkingArea

# Something with colour behind, to see the glass, and nothing over it.
$ground = [System.Drawing.Bitmap]::new($screen.Bounds.Width, $screen.Bounds.Height)
$on = [System.Drawing.Graphics]::FromImage($ground)
$fill = [System.Drawing.Drawing2D.LinearGradientBrush]::new($screen.Bounds, [System.Drawing.Color]::FromArgb(24, 58, 92), [System.Drawing.Color]::FromArgb(214, 128, 84), 35)
$on.FillRectangle($fill, $screen.Bounds)
foreach ($spot in 0..7) {
  $brush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(70, 40 * $spot % 255, 200 - 18 * $spot, 230))
  $on.FillEllipse($brush, ($ground.Width / 8) * $spot, $ground.Height - 250 + 22 * ($spot % 4), 90 + 34 * $spot, 90 + 34 * $spot)
}
$file = Join-Path $env:TEMP 'booki-ground.bmp'
$ground.Save($file, [System.Drawing.Imaging.ImageFormat]::Bmp)
$null = [Booki.Hand]::SystemParametersInfo(20, 0, $file, 3)
# A server has Windows' animations off, and the bar follows that.
$null = [Booki.Hand]::SetFlag(0x1043, 0, [IntPtr]1, 3)
# And its transparency, which is what the glass is made of.
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' EnableTransparency 1
(New-Object -ComObject Shell.Application).MinimizeAll()

function Save-Picture([string]$Label, [int]$Height = 330) {
  $size = [System.Drawing.Size]::new($screen.Bounds.Width, [Math]::Min($Height, $screen.Bounds.Height))
  $image = [System.Drawing.Bitmap]::new($size.Width, $size.Height)
  $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen([System.Drawing.Point]::new(0, $screen.Bounds.Height - $size.Height), [System.Drawing.Point]::Empty, $size)
  $image.Save((Join-Path $Out "$Label.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $on.Dispose(); $image.Dispose()
}
function Move-Hand([int]$X, [int]$Y) {
  # In small steps, as a hand does: a window hears of a pointer that moves.
  foreach ($step in 0..6) { $null = [Booki.Hand]::SetCursorPos($X - 30 + 5 * $step, $Y); Start-Sleep -Milliseconds 25 }
}
function Push-Button([uint32]$Down, [uint32]$Up) {
  [Booki.Hand]::mouse_event($Down, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60
  [Booki.Hand]::mouse_event($Up, 0, 0, 0, [IntPtr]::Zero)
}

$app = { param($id, $name, $path) @{ id = $id; kind = 'app'; name = $name; path = "C:/Windows/$path" } }
$pins = @(
  (& $app 'explorer' 'Explorer' 'explorer.exe'), (& $app 'notepad' 'Notepad' 'System32/notepad.exe'), (& $app 'paint' 'Paint' 'System32/mspaint.exe'),
  @{ id = 'tools'; kind = 'group'; name = 'Tools'; children = @((& $app 'regedit' 'Registry Editor' 'regedit.exe'), (& $app 'taskmgr' 'Task Manager' 'System32/Taskmgr.exe'), (& $app 'charmap' 'Character Map' 'System32/charmap.exe'), (& $app 'nothing' 'Gone' 'gone.exe')) },
  @{ id = 'folder'; kind = 'folder'; name = 'Windows'; path = 'C:/Windows' }, @{ id = 'bin'; kind = 'trash' }, @{ id = 'line'; kind = 'separator' },
  @{ id = 'clock'; kind = 'widget'; widget = 'clock' }, @{ id = 'system'; kind = 'widget'; widget = 'system' },
  @{ id = 'clips'; kind = 'widget'; widget = 'clipboard' }, @{ id = 'media'; kind = 'widget'; widget = 'media' })

function Use-Booki([string]$Label, [hashtable]$Look, [scriptblock]$Then) {
  $null = New-Item -ItemType Directory -Force $data
  Get-ChildItem $data -File | Remove-Item -Force
  $config = @{ pinned = $pins; theme = 'dark'; autoHideMode = 'off'; captureVisible = $true; onboarded = $true; seenVersion = $version; settingsRev = 12; language = 'en'; iconSize = 48; spacing = 6; edgeGap = 12 }
  foreach ($key in $Look.Keys) { $config[$key] = $Look[$key] }
  $config | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $data 'config.json') -Encoding utf8NoBOM
  if ($script:tray) { ConvertTo-Json @($script:tray) | Set-Content (Join-Path $data 'file-tray.json') -Encoding utf8NoBOM }
  Move-Hand 300 60
  $script:running = Start-Process -FilePath $Program -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out "$Label.log")
  Start-Sleep -Seconds 6
  if ($running.HasExited) { "$Label closed by itself: exit code $($running.ExitCode)" | Tee-Object -Append (Join-Path $Out 'trouble.txt') }
  Save-Picture $Label
  if ($Then) { & $Then }
  Move-Hand 300 60
  Stop-Process -Id $running.Id -Force -ErrorAction SilentlyContinue
  Get-ChildItem $data -Recurse -File -Filter *.log | ForEach-Object { Copy-Item $_.FullName (Join-Path $Out "$Label-$($_.Name)") }
  Start-Sleep -Seconds 2
}

# Where the n-th icon is: the bar's measures are known (src/bar/layout.rs).
$long = 910
$first = [int](($area.Width - $long) / 2) + 11 + 24
$row = $area.Bottom - 12 - 33
function Say([string]$What) { $What | Tee-Object -Append (Join-Path $Out 'did.txt') }
function Read-Pins { (Read-Sealed (Join-Path $data 'config.json') | ConvertFrom-Json).pinned }
function Send-Keys([string[]]$Keys) { foreach ($key in $Keys) { [System.Windows.Forms.SendKeys]::SendWait($key); Start-Sleep -Milliseconds 160 } }
function Open-Menu([int]$X, [string]$Label) { Move-Hand $X $row; Push-Button 8 16; Start-Sleep -Milliseconds 900; if ($Label) { Save-Picture $Label 720 } }

function Read-Weight([int]$Of) {
  $all = Get-CimInstance Win32_Process; $mine = @($Of); $more = $true
  while ($more) { $next = @($all | Where-Object { $_.ParentProcessId -in $mine -and $_.ProcessId -notin $mine } | ForEach-Object ProcessId); $mine += $next; $more = $next.Count -gt 0 }
  $sum = 0; foreach ($id in $mine) { $sum += (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$id").WorkingSetPrivate }
  $web = @($all | Where-Object { $_.ProcessId -in $mine -and $_.Name -match 'webview|edge' }).Count
  '{0:n1} MB in {1} processes, {2} of the web' -f ($sum / 1MB), $mine.Count, $web
}
# What opens beside the bar.
if ($Only -eq 'panels') {
  $paint = $first + 108; $end = $first - 32
  $first3 = $first + 162; $half = [int]($area.Width / 2)
  $photos = Join-Path $env:TEMP 'Booki photos'; $null = New-Item -ItemType Directory -Force (Join-Path $photos 'Trips')
  foreach ($n in 1..9) {
    $image = [System.Drawing.Bitmap]::new(640, 420); $on = [System.Drawing.Graphics]::FromImage($image)
    $on.Clear([System.Drawing.Color]::FromArgb(255, 30 + 22 * $n, 180 - 14 * $n, 90 + 15 * $n)); $on.FillEllipse([System.Drawing.Brushes]::Khaki, 40 * $n, 60, 160, 160)
    $image.Save((Join-Path $photos "Holiday $n.jpg"), [System.Drawing.Imaging.ImageFormat]::Jpeg); $on.Dispose(); $image.Dispose()
  }
  Set-Content (Join-Path $photos 'Notes of the trip.txt') 'x'
  $withPhotos = $pins + @{ id = 'photos'; kind = 'folder'; name = 'Photos'; path = $photos }
  ($withPhotos | Where-Object id -eq 'tools').children += @{ id = 'inclock'; kind = 'widget'; widget = 'clock' }, @{ id = 'insystem'; kind = 'widget'; widget = 'system' }
  # What the server of the weather says to this PC: a shared one may be told to wait.
  foreach ($n in 1..2) { Say "the weather, asked by Windows: $(curl.exe -s -o NUL -m 12 -w '%{http_code} in %{time_total} s' 'https://api.open-meteo.com/v1/forecast?latitude=40.4165&longitude=-3.70256&hourly=temperature_2m&forecast_hours=8')" }
  # The first start of all is slow on a new PC, and is not what is looked at.
  Use-Booki 'warms' @{} { Start-Sleep -Seconds 10 }
  # What a screen reader hears of the bar and of what opens beside it.
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
  $everything = [System.Windows.Automation.Condition]::TrueCondition
  function Read-Aloud([string]$Class, [string]$What) {
    $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, $Class)
    foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $is)) {
      $all = @($window.FindAll('Children', $everything) | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName -replace 'ControlType\.')=$($_.Current.Name)" })
      if ($all.Count) { Say "$What ($($window.Current.ControlType.ProgrammaticName), $($window.Current.Name)): $($all -join ' | ')" }
    }
  }
  function Press-Aloud([string]$Name) {
    $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    foreach ($class in 'BookiPanel', 'BookiHands') {
      $own = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, $class)
      foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $own)) {
        $found = $window.FindFirst('Children', $is)
        if ($found) { $found.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return }
      }
    }
    Say "nothing is called $Name"
  }
  Use-Booki 'aloud' @{} {
    try {
      Read-Aloud 'BookiHands' 'the bar says'; Press-Aloud 'Tools'; Start-Sleep -Milliseconds 1200; Read-Aloud 'BookiPanel' 'a group says'; Save-Picture 'aloud-group' 720
      Send-Keys '{ESC}'; Open-Menu $paint; Read-Aloud 'BookiPanel' 'a menu says'; Press-Aloud 'Move, icon, remove…'; Start-Sleep -Milliseconds 700; Read-Aloud 'BookiPanel' 'what is done to it says'; Press-Aloud 'Remove from dock'; Start-Sleep -Milliseconds 700; Read-Aloud 'BookiPanel' 'a notice says'; Press-Aloud 'Undo'; Start-Sleep -Milliseconds 700
      Say "after its undo by voice: $((Read-Pins | ForEach-Object id) -join ' ')"
    } catch { "aloud: $_" | Tee-Object -Append (Join-Path $Out 'trouble.txt') }
  }
  # The panels of the widgets.
  $widgets = @(foreach ($kind in 'clock', 'system', 'volume', 'media', 'clipboard', 'devices') { @{ id = "w$kind"; kind = 'widget'; widget = $kind; style = @{ metrics = @('cpu', 'ram', 'disk', 'net') } } })
  $widgets[0].style.tasks = @(@{ id = 't'; text = 'Call Ana'; remind = @{ at = '23:30'; days = @(1, 4); date = '2026-01-01' } })
  # This machine has no sound, no battery and nothing playing: a test build is told some.
  $env:BOOKI_SAMPLE = @{
    media = @{ title = 'A song with a rather long name that needs two lines'; artist = 'Some Band'; playing = $true; position_ms = 83000; duration_ms = 214000; can_seek = $true }
    volume = @(62, $false); battery = @(18, $false)
    devices = @(@{ name = 'Wireless Headphones'; level = 72; kind = 'headset'; source = 'bluetooth'; parts = @(70, 60, 40) }, @{ name = 'Mouse'; level = 34; kind = 'mouse'; source = 'hidpp' }, @{ name = 'Keyboard'; level = 12; kind = 'keyboard'; source = 'bluetooth' })
    sounds = @(@{ name = 'Notepad'; path = 'C:\Windows\notepad.exe'; percent = 80 }, @{ name = 'Paint'; path = 'C:\Windows\explorer.exe'; percent = 35; muted = $true }, @{ name = 'System sounds'; path = ''; percent = 100 })
  } | ConvertTo-Json -Depth 5 -Compress
  $where = [ordered]@{ clock = -350; system = -160; volume = 0; media = 80; clipboard = 240; devices = 377 }
  foreach ($who in 'rust') {
    foreach ($tone in 'dark', 'light') {
      Use-Booki "gauges-$tone-$who" @{ theme = $tone; pinned = $widgets; iconSize = 48 } {
        foreach ($text in 'A short text', 'https://example.com/a/rather/long/address?with=things', "Several lines`nof a longer text that was copied from a document and does not fit in one line, nor in two of them, so it is cut short at the end of the third one") { Set-Clipboard $text; Start-Sleep -Milliseconds 1500 }
        $copy = [System.Drawing.Bitmap]::new((Convert-Path (Join-Path $Out "gauges-$tone-$who.png"))); [System.Windows.Forms.Clipboard]::SetImage($copy); $copy.Dispose(); Start-Sleep -Seconds 2
        foreach ($name in $where.Keys) {
          Move-Hand ($half + $where[$name]) $row; Push-Button 2 4; Start-Sleep -Milliseconds 2600; Save-Picture "gauge-$name-$tone-$who" 720
          if ($name -eq 'clipboard') {
            Send-Keys '{DOWN}'; [System.Windows.Forms.SendKeys]::SendWait('+{F10}'); Start-Sleep -Milliseconds 700; Save-Picture "gauge-clip-menu-$tone" 720; Send-Keys '{ESC}'
            Send-Keys 'example'; Start-Sleep -Milliseconds 500; Save-Picture "gauge-clip-search-$tone" 720
          }
          Send-Keys '{ESC}'; Start-Sleep -Milliseconds 500
        }
      }
    }
  }
  # What the PC is connected to, the weather, updates and focus.
  $more = @(foreach ($kind in 'focus', 'weather', 'wifi', 'bluetooth', 'updates', 'winsettings', 'lighting', 'notes', 'ai', 'collector') { @{ id = "m$kind"; kind = 'widget'; widget = $kind; style = @{} } })
  $more[0].style = @{ minutes = 25; remaining = 840; tasks = @(@{ id = 'a'; text = 'Call Ana'; remind = @{ at = '23:30'; days = @(1, 4); date = '2026-01-01' } }, @{ id = 'b'; text = 'Buy bread'; done = $true }, @{ id = 'c'; text = 'A task with a rather long text that does not fit in its line' }) }
  $more[7].style = @{ note = "Shopping`nBread, milk and coffee"; notes = @(@{ id = 'main'; text = "Shopping`nBread, milk and coffee"; at = 2 }, @{ id = 'b'; text = 'Ideas for the trip'; at = 1 }); activeNote = 'main' }
  $more[8].style = @{ aiView = 'both' }
  $more[1].style = @{ city = 'Madrid'; latitude = 40.4165; longitude = -3.70256 }
  $sample = $env:BOOKI_SAMPLE | ConvertFrom-Json -AsHashtable
  $sample.networks = @(@('Home', '88'), @('Cafe with a very long name to be cut', '52'), @('Guests', '31'))
  $sample.audio = @(@('Wireless Headphones', 'a', $true), @('Speaker', 'b', $false))
  $sample.plans = @{ here = $true; key = $true; last = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 840; windows = @(@{ label = '5h'; percent = 38; resets_at = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + 5400 }, @{ label = 'week'; percent = 61; resets_at = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + 260000 }, @{ label = 'month'; percent = 86; resets_at = 0 })
    days = @(@(12, 410000, 2100), @(31, 1260000, 9400), @(0, 0, 0), @(22, 830000, 5200), @(44, 2140000, 15800), @(9, 260000, 1700), @(18, 940000, 6300) | ForEach-Object { @{ answers = $_[0]; tokens = $_[1]; cost = $_[2] } }) }
  $sample.minds = @('one'); $sample.agents = @(@{ provider = 'opencode'; state = 'working'; since = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - 200000 })
  $sample.lights = @(@('Calm', ''), @('Games', ''))
  $sample.updates = @(@('Notepad++', '8.6 8.7', $false), @('A program with a long name', '1.0.2 1.1.0', $false), @('Paint.NET', '5.0 5.1', $false), @('Visual C++ Runtime', '14.1 14.4', $true))
  $env:BOOKI_SAMPLE = $sample | ConvertTo-Json -Depth 5 -Compress
  # Where each one is, as a screen reader finds it.
  $places = @{}
  $titles = [ordered]@{ focus = 'Focus'; weather = 'Weather'; wifi = 'Wi'; bluetooth = 'Bluetooth'; updates = 'Updates'; winsettings = 'Settings'; lighting = 'Lighting'; notes = 'Notes'; ai = 'AI'; collector = 'Collector' }
  function Find-Widgets {
    $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiHands')
    foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $is)) {
      foreach ($one in $window.FindAll('Children', $everything)) {
        $box = $one.Current.BoundingRectangle
        foreach ($kind in $titles.Keys) { if ($one.Current.Name -like "$($titles[$kind])*") { $places[$kind] = [int]($box.X + $box.Width / 2) } }
      }
    }
    # One is called as what it holds: then it is where it was put among them.
    if ($places.Count -lt $more.Count) {
      foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $is)) {
        $all = @($window.FindAll('Children', $everything) | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button } | Sort-Object { $_.Current.BoundingRectangle.X })
        if ($all.Count -eq $more.Count) { foreach ($nth in 0..($all.Count - 1)) { $box = $all[$nth].Current.BoundingRectangle; $places[$more[$nth].widget] = [int]($box.X + $box.Width / 2) } }
        elseif ($all.Count) { Say "the bar has: $(($all | ForEach-Object { $_.Current.Name }) -join ' | ')" }
      }
    }
    Say "widgets are at: $(($places.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' ')"
  }
  foreach ($who in 'rust') {
    foreach ($tone in 'dark', 'light') {
      # In the dark ones, two of the updates are on their way.
      $sample.updating = @(if ($tone -eq 'dark') { 'A program with a long name', 'Paint.NET' }); $env:BOOKI_SAMPLE = $sample | ConvertTo-Json -Depth 5 -Compress
      Use-Booki "more-$tone-$who" @{ theme = $tone; pinned = $more; iconSize = 48 } {
        if (-not $places.Count) { Find-Widgets }
        foreach ($one in $more) {
          $at = $places[$one.widget]
          if (-not $at) { Say "no place for $($one.widget)"; continue }
          Move-Hand $at $row; Push-Button 2 4; Start-Sleep -Milliseconds 3200; Save-Picture "more-$($one.widget)-$tone-$who" 900
          if ($one.widget -eq 'weather') { Start-Sleep -Seconds 5; Save-Picture "more-weather2-$tone-$who" 900 }
          if ($one.widget -eq 'collector') {
            Send-Keys 'not a link', '^{ENTER}'; Start-Sleep -Milliseconds 400; Save-Picture "more-collector-wrong-$tone" 900
            Send-Keys '^a', 'http://127.0.0.1:9/a.zip', '^{ENTER}'; Start-Sleep -Seconds 3; Save-Picture "more-collector-failed-$tone" 900
          }
          if ($one.widget -eq 'notes') {
            Send-Keys '^{END}', '{ENTER}', 'third line', '+{HOME}'; Start-Sleep -Milliseconds 400; Save-Picture "more-notes-written-$tone" 900
            Send-Keys '{UP}', '^z', '^z'; Send-Keys '^{END}', '{ENTER}', 'kept'; Start-Sleep -Milliseconds 300; Save-Picture "more-notes-undone-$tone" 900
          }
          Send-Keys '{ESC}'; Start-Sleep -Milliseconds 500
          if ($one.widget -eq 'notes') {
            $kept = ((Read-Sealed (Join-Path $data 'config.json') | ConvertFrom-Json).pinned | Where-Object widget -eq 'notes').style.note
            Say "note after writing ($who): $($kept -replace "`n", ' / ')"
          }
        }
      }
    }
  }
  # The agents at work, in the card of the notch, dark and light.
  foreach ($tone in 'dark', 'light') {
    Use-Booki "agents-$tone" @{ theme = $tone; autoHideMode = 'edge'; notchMode = 'floating'; notchAgents = $true; pinned = $more } {
      Start-Sleep -Seconds 4; Move-Hand $half ($area.Bottom - 14); Start-Sleep -Milliseconds 2600; Save-Picture "agents-card-$tone" 420
    }
  }
  $env:BOOKI_SAMPLE = $null
  # A graphics card that brings Booki down each time: it draws without it.
  $null = New-Item -ItemType Directory -Force $data; Get-ChildItem $data -File | Remove-Item -Force
  @{ pinned = $pins; autoHideMode = 'off'; captureVisible = $true; onboarded = $true; seenVersion = $version; settingsRev = 12; language = 'en' } | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $data 'config.json') -Encoding utf8NoBOM
  $env:BOOKI_BREAK = '1'
  $ends = foreach ($n in 1..4) {
    $one = Start-Process -FilePath $Program -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out "breaks-$n.log"); $null = $one.WaitForExit(9000)
    if ($one.HasExited) { 'closed' } else { 'stays'; Save-Picture 'breaks-stays'; Stop-Process -Id $one.Id -Force }
  }
  $env:BOOKI_BREAK = $null
  Say "a graphics card that breaks: $($ends -join ', ') (closed, closed, closed, stays is right)"
  # What each thing takes while it is open.
  Use-Booki 'weighs' @{ pinned = $withPhotos } {
    Start-Sleep -Seconds 30
    Say "weight, nothing open: $(Read-Weight $running.Id)"
    Move-Hand ($first3 - 27) $row; Push-Button 2 4; Start-Sleep -Seconds 2; Say "weight, a group open: $(Read-Weight $running.Id)"; Send-Keys '{ESC}'
    Move-Hand ($first + 189) $row; Push-Button 2 4; Start-Sleep -Seconds 3; Say "weight, a folder open: $(Read-Weight $running.Id)"; Send-Keys '{ESC}'
    Open-Menu ($first - 59); Say "weight, a menu open: $(Read-Weight $running.Id)"; Send-Keys '{DOWN}', '{DOWN}', '{ENTER}'; Start-Sleep -Seconds 3
    Say "weight, the launcher open: $(Read-Weight $running.Id)"; Send-Keys '{ESC}'
    $since = Get-Date; Move-Hand ($first + 353) $row; Push-Button 2 4; Start-Sleep -Seconds 5; Save-Picture 'weighs-widget' 720; Say "weight, a widget's panel open: $(Read-Weight $running.Id)"; Send-Keys '{ESC}'
    Open-Menu ($first - 59); Send-Keys '{UP}', '{ENTER}'; Start-Sleep -Seconds 8; Save-Picture 'weighs-settings' 1080; Say "weight, Settings open: $(Read-Weight $running.Id)"
  }
  foreach ($who in 'rust') {
    foreach ($tone in 'dark', 'light') {
      Use-Booki "open-$tone-$who" @{ theme = $tone; pinned = $withPhotos } {
        $bar = $first - 32; Open-Menu $paint "menu-app-$tone-$who"; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 500
        Open-Menu $bar "menu-dock-$tone-$who"; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 500
        Move-Hand ($first3 - 27) $row; Push-Button 2 4; Start-Sleep -Milliseconds 1600; Move-Hand ($first3 - 60) ($row - 150); Start-Sleep -Milliseconds 300; Save-Picture "group-$tone-$who" 720
        Send-Keys '{ESC}'; Start-Sleep -Milliseconds 700
        Move-Hand ($first + 189) $row; Push-Button 2 4; Start-Sleep -Milliseconds 2200; Save-Picture "folder-$tone-$who" 720; Send-Keys '{ESC}'
      }
    }
  }
  Use-Booki 'menus' @{} {
    Open-Menu $end; Send-Keys '{UP}', '{UP}', '{UP}'; Save-Picture 'menu-keys' 720
    Send-Keys '{RIGHT}'; Start-Sleep -Milliseconds 600; Save-Picture 'menu-second' 720
    Send-Keys '{LEFT}', '{ESC}'
    Open-Menu ($first + 162) 'menu-group'
    Move-Hand 300 60; Push-Button 2 4; Start-Sleep -Milliseconds 700; Save-Picture 'menu-left' 720
  }
  Use-Booki 'inside' @{ pinned = $withPhotos } {
    $tools = $first3 - 27; $folder = $first3 + 27
    Move-Hand $tools $row; Push-Button 2 4; Start-Sleep -Milliseconds 1200; Send-Keys 'char'; Start-Sleep -Milliseconds 500; Save-Picture 'group-search' 720
    Send-Keys '{ESC}', '{ESC}'; Start-Sleep -Milliseconds 400; Save-Picture 'group-closed' 720
    Open-Menu $tools; Send-Keys '{DOWN}', '{DOWN}', '{DOWN}', '{DOWN}', '{DOWN}', '{ENTER}'; Start-Sleep -Milliseconds 900; Save-Picture 'group-look' 720; Send-Keys '{ESC}', '{ESC}'
    # A member taken out of it, onto the desktop.
    Move-Hand $tools $row; Push-Button 2 4; Start-Sleep -Milliseconds 1200
    [System.Windows.Forms.SendKeys]::SendWait('+{F10}'); Start-Sleep -Milliseconds 600; Save-Picture 'group-menu' 720; Send-Keys '{ESC}', '{ESC}'
    # The name of a button that is only a glyph.
    Move-Hand $tools $row; Push-Button 2 4; Start-Sleep -Milliseconds 1200; Move-Hand 300 294; Start-Sleep -Milliseconds 900; Save-Picture 'group-name' 720; Send-Keys '{ESC}', '{ESC}'
    Move-Hand $folder $row; Push-Button 2 4; Start-Sleep -Milliseconds 1500; [System.Windows.Forms.SendKeys]::SendWait('system'); Start-Sleep -Milliseconds 900; Save-Picture 'folder-search' 720; Send-Keys '{ESC}', '{ESC}'
  }
  # The notch's card: a glance first, all of it for who stays.
  $soon = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() + 1500000
  $timer = @(@{ id = 'focus'; kind = 'widget'; widget = 'focus'; style = @{ endsAt = $soon; minutes = 25 } })
  $script:tray = @(1..4 | ForEach-Object { Join-Path $photos "Holiday $_.jpg" }) + (Join-Path $photos 'Trips')
  foreach ($who in 'rust') {
    Use-Booki "card-$who" @{ autoHideMode = 'edge'; notchMode = 'floating'; notchLive = @{ hoverPreview = $true }; pinned = $pins + $timer } {
      Move-Hand $half ($area.Bottom - 14); foreach ($n in 1..5) { Start-Sleep -Milliseconds 350; Save-Picture "card-$who-$n" 200 }
      Move-Hand 300 60; Start-Sleep -Seconds 1; Save-Picture "card-$who-gone" 200
    }
  }
  $script:tray = $null
  Use-Booki 'hunts' @{} {
    Open-Menu $end; Send-Keys '{DOWN}', '{DOWN}', '{ENTER}'; Start-Sleep -Milliseconds 1800; Save-Picture 'hunt-empty' 720
    Send-Keys 'note'; Start-Sleep -Milliseconds 900; Save-Picture 'hunt-note' 720
    Send-Keys '^a', '15{%} of 80'; Start-Sleep -Milliseconds 500; Save-Picture 'hunt-sum' 720
    Send-Keys '^a', 'paint', '{ENTER}'; Start-Sleep -Seconds 3; Say "paint open from the launcher: $([bool](Get-Process mspaint -ErrorAction SilentlyContinue))"; Get-Process mspaint -ErrorAction SilentlyContinue | Stop-Process -Force
  }
  Use-Booki 'notes' @{} {
    Open-Menu $paint 'menu-app'; Send-Keys '{UP}', '{RIGHT}'; Start-Sleep -Milliseconds 500; Save-Picture 'menu-app-more' 720; Send-Keys '{END}', '{UP}', '{UP}', '{ENTER}'; Start-Sleep -Milliseconds 700; Save-Picture 'note-undo'
    Say "after removing paint: $((Read-Pins | ForEach-Object id) -join ' ')"
    $half = [int]($area.Width / 2); Move-Hand ($half + 90) ($area.Bottom - 12 - 66 - 32); Save-Picture 'note-over'; Push-Button 2 4; Start-Sleep -Milliseconds 900
    Say "after its undo: $((Read-Pins | ForEach-Object id) -join ' ')"; Save-Picture 'note-undone'
    Open-Menu $paint; Send-Keys '{UP}', '{RIGHT}'; Start-Sleep -Milliseconds 500; Send-Keys '{END}', '{UP}', '{UP}', '{UP}', '{UP}', '{RIGHT}'; Start-Sleep -Milliseconds 500; Save-Picture 'menu-customize' 720
    Send-Keys '{DOWN}', '{ENTER}'; Start-Sleep -Milliseconds 700; Save-Picture 'note-name'
    Send-Keys 'My paint', '{ENTER}'; Start-Sleep -Milliseconds 700; Say "after writing its name: $((Read-Pins | ForEach-Object name) -join ', ')"
    Open-Menu ($first + 270); Send-Keys '{DOWN}', '{DOWN}', '{ENTER}'; Start-Sleep -Milliseconds 700; Save-Picture 'note-question'
    Send-Keys '{ESC}'; Start-Sleep -Milliseconds 400; Save-Picture 'note-answered'
  }
  return
}
foreach ($who in 'rust') { Use-Booki "glass-$who" @{ surfaceStyle = 'glass' } $null; Use-Booki "glass-light-$who" @{ surfaceStyle = 'glass'; theme = 'light' } $null }
Use-Booki 'dark' @{} {
  Move-Hand ($first + 108) $row; Start-Sleep -Milliseconds 900; Save-Picture 'dark-over'
  Move-Hand ($first + 162) $row; Push-Button 2 4; Start-Sleep -Milliseconds 1200; Save-Picture 'dark-group' 560
  [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 500
  Move-Hand ($first + 54) $row; Push-Button 8 16; Start-Sleep -Milliseconds 900; Save-Picture 'dark-menu' 560
  [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 400
}
$grows = @{ magnification = $true; zoom = 1.5; magnifyStyle = 'smooth' }
$light = @{ theme = 'light'; surfaceColor = 'accent'; colorSource = 'custom'; accent = '#2f8f83' }
foreach ($who in 'rust') {
  Use-Booki "light-$who" ($light + @{ }) $null
  Use-Booki "grows-$who" ($grows + @{ }) { Move-Hand ($first + 60) $row; Start-Sleep -Milliseconds 900; Save-Picture "grows-over-$who" }
  Use-Booki "left-$who" @{ edge = 'left' } { Move-Hand 45 210; Start-Sleep -Milliseconds 900; Save-Picture "left-$who" $screen.Bounds.Height }
}
# What it does, not only how it looks.
function Move-Slowly([int]$X, [int]$Y, [int]$ToX, [int]$ToY) {
  foreach ($step in 1..14) { $null = [Booki.Hand]::SetCursorPos($X + ($ToX - $X) * $step / 14, $Y + ($ToY - $Y) * $step / 14); Start-Sleep -Milliseconds 30 }
}
function Read-Order { ((Read-Sealed (Join-Path $data 'config.json') | ConvertFrom-Json).pinned | ForEach-Object id) -join ' ' }
Use-Booki 'acts' @{} {
  # The third goes before the first.
  Move-Hand ($first + 108) $row; [Booki.Hand]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Move-Slowly ($first + 108) $row ($first - 18) $row
  Start-Sleep -Milliseconds 300; Save-Picture 'acts-moving'; [Booki.Hand]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Seconds 1
  Say "after moving paint first: $(Read-Order)"
  # The second over the first makes a group.
  Move-Hand ($first + 54) $row; [Booki.Hand]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Move-Slowly ($first + 54) $row $first $row
  Start-Sleep -Milliseconds 500; Save-Picture 'acts-grouping'; [Booki.Hand]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Seconds 2
  Say "after grouping two: $(Read-Order)"; Move-Hand 300 60; Start-Sleep -Milliseconds 600; Save-Picture 'acts-grouped'
  # Taken out of the bar and left on the target. The bar is shorter now, and in the middle.
  $two = $first + 54 + 27
  Move-Hand $two $row; [Booki.Hand]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Move-Slowly $two $row $two ($row - 120)
  Start-Sleep -Milliseconds 300; Save-Picture 'acts-removing'; [Booki.Hand]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500
  Say "after removing one: $(Read-Order)"; Save-Picture 'acts-removed'
}
Use-Booki 'opens' @{} {
  Move-Hand ($first + 54) $row; Push-Button 2 4; Start-Sleep -Seconds 4
  Say "notepad open after a click: $([bool](Get-Process notepad -ErrorAction SilentlyContinue))"; Move-Hand 300 60; Start-Sleep -Seconds 1; Save-Picture 'opens-notepad' 500
  Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
  Move-Hand ($first + 380) $row; Push-Button 2 4; Start-Sleep -Milliseconds 1500; Save-Picture 'opens-clock' 560
}
Use-Booki 'tucks' @{ autoHideMode = 'edge' } {
  Save-Picture 'tucks-tucked'; $half = [int]($area.Width / 2)
  Move-Hand $half ($area.Bottom - 21); Push-Button 2 4; Start-Sleep -Milliseconds 1200; Save-Picture 'tucks-called'
  Move-Hand $half $row; Start-Sleep -Milliseconds 1500; Save-Picture 'tucks-stays'; Move-Hand 300 60; Start-Sleep -Milliseconds 1800; Save-Picture 'tucks-again'
}
$many = 1..26 | ForEach-Object { & $app "many$_" "Item $_" 'explorer.exe' }
Use-Booki 'full' @{ pinned = $many; overflowMode = 'scroll' } { Move-Hand 500 $row; [Booki.Hand]::mouse_event(0x800, 0, 0, -360, [IntPtr]::Zero); Start-Sleep -Milliseconds 900; Save-Picture 'full-scrolled' }
# The keyboard: a second start calls the dock, and the arrows go along it.
Use-Booki 'keys' @{ autoHideMode = 'edge' } {
  $again = Start-Process -FilePath $Program -PassThru -NoNewWindow; Start-Sleep -Milliseconds 1500
  foreach ($key in '{RIGHT}', '{RIGHT}', '{RIGHT}') { [System.Windows.Forms.SendKeys]::SendWait($key); Start-Sleep -Milliseconds 200 }
  Save-Picture 'keys-fourth'; [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep -Milliseconds 1500; Save-Picture 'keys-opened' 420
  if (-not $again.HasExited) { Stop-Process -Id $again.Id -Force }
}
# The bar taken by its end goes to another edge.
Use-Booki 'edge' @{} {
  $end = $first - 32; Move-Hand $end $row; [Booki.Hand]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Move-Slowly $end $row 200 300; Start-Sleep -Milliseconds 700; Move-Slowly 200 300 30 330
  Start-Sleep -Milliseconds 400; Save-Picture 'edge-moving' $screen.Bounds.Height; [Booki.Hand]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Seconds 3
  Say "after taking it to the left: $((Read-Sealed (Join-Path $data 'config.json') | ConvertFrom-Json).edge)"; Save-Picture 'edge-moved' $screen.Bounds.Height
}
# Held down, as a finger does: the menu of what is under it.
Use-Booki 'held' @{} {
  Move-Hand ($first + 54) $row; [Booki.Hand]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1100; [Booki.Hand]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 900; Save-Picture 'held-menu' 560; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 500
}
# The notch at rest, in each of its shapes, with a timer going.
$soon = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() + 1500000
$timer = @(@{ id = 'focus'; kind = 'widget'; widget = 'focus'; style = @{ endsAt = $soon; minutes = 25 } })
foreach ($who in 'rust') {
  foreach ($shape in 'attached', 'floating', 'smart') {
    Use-Booki "notch-$shape-$who" @{ autoHideMode = 'edge'; notchMode = $shape } $null
  }
  Use-Booki "notch-timer-$who" @{ autoHideMode = 'edge'; notchMode = 'floating'; pinned = $pins + $timer } $null
}
# What it takes once nobody uses it, and how long the first panel is.
Use-Booki 'rests' @{} {
  Say "just started: $(Read-Weight $running.Id)"
  Start-Sleep -Seconds 40
  Say "nobody uses it: $(Read-Weight $running.Id)"
  Move-Hand ($first + 162) $row; $since = Get-Date; Push-Button 2 4
  foreach ($look in 1..8) { Start-Sleep -Milliseconds 350; Save-Picture "rests-opening-$look" 420 }
  Say "with a panel open: $(Read-Weight $running.Id)"
}
Get-ChildItem $Out | Format-Table Name, Length
