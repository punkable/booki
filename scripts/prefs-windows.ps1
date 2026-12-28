# Settings drawn by Rust on a real Windows: a picture of each page, and its
# controls used as a hand, a keyboard and a screen reader do. Runs Booki Dev.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Program, [string]$Out = 'bar', [string]$Only = '', [string[]]$Pages = @('home', 'apps', 'widgets', 'dock', 'notch', 'appearance', 'profiles', 'mind', 'assistant', 'rules', 'activity', 'learning', 'plugins', 'updates', 'system', 'about'))
. (Join-Path $PSScriptRoot 'read-config.ps1')
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
$data = Join-Path $env:APPDATA 'Booki Dev'
$version = (Get-Content (Join-Path $PSScriptRoot '../package.json') | ConvertFrom-Json).version
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Booki -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string kind, string title);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr within, IntPtr after, string kind, string title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out System.Drawing.Rectangle place);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint how);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint kind, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr window, uint kind, IntPtr w, IntPtr l, uint how, uint ms, out IntPtr answer);
[DllImport("user32.dll", EntryPoint = "SetCursorPos")] static extern bool PutPointer(int x, int y); [DllImport("user32.dll", EntryPoint = "mouse_event")] static extern void Feel(uint what, int x, int y, int data, IntPtr more);
// Windows feels the mouse too, as when a hand moves it: a pointer that is only put elsewhere is no input for it.
public static bool SetCursorPos(int x, int y) { bool put = PutPointer(x, y); Feel(1, 0, 0, 0, IntPtr.Zero); return put; }
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
[DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, int data, IntPtr more);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SetFlag(int action, int value, IntPtr on, int flags);
'@ -ReferencedAssemblies System.Drawing.Primitives, System.Drawing.Common
$null = [Booki.Win]::SetFlag(0x1043, 0, [IntPtr]1, 3)
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' EnableTransparency 1
(New-Object -ComObject Shell.Application).MinimizeAll()

function Say([string]$What) { $What | Tee-Object -Append (Join-Path $Out 'did.txt') }
function Fail([string]$What) { $What | Tee-Object -Append (Join-Path $Out 'trouble.txt') }
function Read-Config { Read-Sealed (Join-Path $data 'config.json') | ConvertFrom-Json }
function Send-Keys([string]$Keys) { [System.Windows.Forms.SendKeys]::SendWait($Keys); Start-Sleep -Milliseconds 220 }
# The one of its panels that has a frame.
function Get-Settings {
  $all = [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiPanel'))
  $all | Where-Object { $_.Current.BoundingRectangle.Width -gt 600 } | Select-Object -First 1
}
function Save-Window([string]$Label) {
  $window = Get-Settings
  if (-not $window) { Fail "$Label`: Settings is not there"; return }
  $box = $window.Current.BoundingRectangle
  $image = [System.Drawing.Bitmap]::new([int]$box.Width, [int]$box.Height); $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen([int]$box.X, [int]$box.Y, 0, 0, $image.Size)
  $image.Save((Join-Path $Out "$Label.png"), [System.Drawing.Imaging.ImageFormat]::Png); $on.Dispose(); $image.Dispose()
}
# Windows' reader sometimes finds nothing for a moment: asked again before it is a fault.
function Find-Named([string]$Name) { foreach ($try in 1..4) { $one = Find-Once $Name; if ($one) { return $one }; Start-Sleep -Milliseconds 500 } }
function Find-Once([string]$Name) {
  $window = Get-Settings; if (-not $window) { return }
  # By its name, or by what is told of it: several buttons say "Turn on".
  foreach ($by in [System.Windows.Automation.AutomationElement]::NameProperty, [System.Windows.Automation.AutomationElement]::HelpTextProperty) {
    $found = $window.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new($by, $Name)) | Where-Object { $_.GetSupportedPatterns().Count } | Select-Object -First 1
    if ($found) { return $found }
  }
}
function Use-Named([string]$Name) {
  $one = Find-Named $Name
  if (-not $one) { Fail "nothing can be used as '$Name'"; return }
  $use = $null; if ($one.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$use)) { $use.Invoke() } else { $one.SetFocus() }; Start-Sleep -Milliseconds 600
}
# These two hang from another page.
function Open-Under([string]$Page) { switch ($Page) { 'learning' { Use-Named $titles['assistant'] } 'about' { Use-Named $titles['system'] } 'activity' { Use-Named $titles['home'] } 'widgets' { Use-Named $titles['apps']; Use-Named $text['tab.widgets'] } } }
function Start-Settings([string]$Label, [string]$Theme, [string]$Page, [bool]$Alone = $false) {
  $null = New-Item -ItemType Directory -Force $data; Get-ChildItem $data -File | Remove-Item -Force
  $app = { param($id, $name, $path) @{ id = $id; kind = 'app'; name = $name; path = "C:/Windows/$path" } }
  $pins = @((& $app 'explorer' 'Explorer' 'explorer.exe'), (& $app 'notepad' 'Notepad' 'System32/notepad.exe'), (& $app 'paint' 'Paint' 'System32/mspaint.exe'),
    @{ id = 'tools'; kind = 'group'; name = 'Tools'; children = @((& $app 'regedit' 'Registry Editor' 'regedit.exe'), (& $app 'taskmgr' 'Task Manager' 'System32/Taskmgr.exe')) },
    @{ id = 'folder'; kind = 'folder'; name = 'Windows'; path = 'C:/Windows' }, @{ id = 'clock'; kind = 'widget'; widget = 'clock' }, @{ id = 'focus'; kind = 'widget'; widget = 'focus' })
  $pins += @($script:more | Where-Object { $_ })
  @{ pinned = $pins; theme = $Theme; autoHideMode = 'edge'; captureVisible = $true; onboarded = $true; seenVersion = $version; settingsRev = 14; language = 'en' } | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $data 'config.json') -Encoding utf8NoBOM
  if ($script:keeps) { $whole = Read-Sealed (Join-Path $data 'config.json') | ConvertFrom-Json -AsHashtable; foreach ($key in $script:keeps.Keys) { $whole[$key] = $script:keeps[$key] }; $whole | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $data 'config.json') -Encoding utf8NoBOM }
  if ($script:learned) { $script:learned | ConvertTo-Json -Depth 6 -Compress | Set-Content (Join-Path $data 'foresight.json') -Encoding utf8NoBOM }
  # Empty is still there, and would open Settings: what is tested alone is tested with it shut.
  if ($Page) { $env:BOOKI_PREFS = $Page } else { Remove-Item Env:BOOKI_PREFS -ErrorAction SilentlyContinue }
  $script:running = Start-Process -FilePath $Program -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out "$Label.log")
  if ($Alone) { return }
  foreach ($try in 1..40) { Start-Sleep -Milliseconds 500; if (Get-Settings) { break } }
  Start-Sleep -Seconds 3
  # One that does not answer would stop everything here.
  $answer = [IntPtr]::Zero; $window = [IntPtr](Get-Settings).Current.NativeWindowHandle
  if ([Booki.Win]::SendMessageTimeoutW($window, 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 5000, [ref]$answer) -eq [IntPtr]::Zero) {
    $since = Get-Date; while (((Get-Date) - $since).TotalSeconds -lt 30 -and [Booki.Win]::SendMessageTimeoutW($window, 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 2000, [ref]$answer) -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 300 }
    Fail "$Label did not answer for 5 seconds, and for $([int]((Get-Date) - $since).TotalSeconds) more"
    if (((Get-Date) - $since).TotalSeconds -ge 30) { Stop-Settings $Label; exit 1 }
  }
}
# The whole window with its frame, over what is behind.
function Save-Screen([string]$Label) {
  $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height); $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen(0, 0, 0, 0, $image.Size); $image.Save((Join-Path $Out "$Label.png"), [System.Drawing.Imaging.ImageFormat]::Png); $on.Dispose(); $image.Dispose()
}
# Down the page, with the wheel over its middle.
function Turn-Wheel([int]$Notches) {
  $box = (Get-Settings).Current.BoundingRectangle; $null = [Booki.Win]::SetCursorPos([int]($box.X + $box.Width * 0.6), [int]($box.Y + 200)); Start-Sleep -Milliseconds 60
  foreach ($n in 1..[Math]::Abs($Notches)) { [Booki.Win]::mouse_event(0x800, 0, 0, $(if ($Notches -gt 0) { -120 } else { 120 }), [IntPtr]::Zero); Start-Sleep -Milliseconds 25 }
  Start-Sleep -Milliseconds 400; $null = [Booki.Win]::SetCursorPos(2, 2); Start-Sleep -Milliseconds 80
}
function Stop-Settings([string]$Label) {
  if ($running.HasExited) { Fail "$Label closed by itself: exit code $($running.ExitCode)" }
  Stop-Process -Id $running.Id -Force -ErrorAction SilentlyContinue
  # What is learned of the person is not on the disk to be read.
  foreach ($name in 'activity', 'app-usage', 'assistant-before', 'brain', 'devices', 'file-tray', 'foresight', 'habits', 'launcher-picks', 'notch-manners', 'opencode-plan', 'review', 'backup-lock') {
    $kept = Join-Path $data "$name.json"; if (Test-Path $kept) { $script:shut++; if (-not (Get-Content $kept -TotalCount 1).StartsWith('booki-dpapi')) { Fail "${Label}: $name.json is there to be read" } }
  }
  foreach ($kept in @(Get-ChildItem $data -Recurse -File -Include config*.json, *.bak) + @(Get-ChildItem (Join-Path $data 'profiles') -File -Filter *.json -ErrorAction SilentlyContinue)) { if (-not (Test-Sealed $kept.FullName)) { Fail "${Label}: $($kept.Name) is there to be read" } }
  Get-ChildItem $data -Recurse -File -Filter *.log | ForEach-Object { Copy-Item $_.FullName (Join-Path $Out "$Label-$($_.Name)") }
  Start-Sleep -Seconds 1
}

$titles = @{ home = 'Home'; apps = 'Apps & folders'; widgets = 'Widgets'; dock = 'Dock'; notch = 'Notch'; appearance = 'Appearance'; profiles = 'Profiles'; assistant = 'Assistant'; activity = 'Activity'; learning = 'Learning'; plugins = 'Plugins'; updates = 'Update Booki'; system = 'System'; about = 'About' }
$script:shut = 0
$names = Get-Content (Join-Path $PSScriptRoot '../app/src/bar/words.json') -Raw | ConvertFrom-Json -AsHashtable
$text = $names['en']['text']
$keys = @{ home = 'overhaul.home'; apps = 'overhaul.appsFolders'; widgets = 'tab.widgets'; dock = 'tab.dock'; notch = 'notch.section'; appearance = 'tab.appearance'; profiles = 'tab.profiles'; mind = 'mind.page'; assistant = 'assist.title'; rules = 'rules.title'; activity = 'activity.title'; learning = 'learn.title'; plugins = 'plugins.title'; updates = 'updates.title'; system = 'overhaul.system'; about = 'ab.title' }
foreach ($page in @($keys.Keys)) { $titles[$page] = $text[$keys[$page]] }
$titles['widgets'] = $text['strip.widgetsMore']

function Read-Board { ((Read-Config).pinned | ForEach-Object { $name = if ($_.name) { $_.name } else { $_.id }; if ($_.children) { "$name($(($_.children | ForEach-Object { if ($_.name) { $_.name } else { $_.id } }) -join '+'))" } else { $name } }) -join ', ' }
function Move-Tile([string]$What, [string]$To, [double]$Part, [string]$Label) {
  $from = Find-Named $What; $there = Find-Named $To
  if (-not $from -or -not $there) { Fail "board: no $What or no $To"; return }
  $a = $from.Current.BoundingRectangle; $b = $there.Current.BoundingRectangle
  $x = [int]($a.X + $a.Width / 2); $y = [int]($a.Y + 30); $tox = [int]($b.X + $b.Width * $Part); $toy = [int]($b.Y + 34)
  $null = [Booki.Win]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 250; [Booki.Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 120
  foreach ($n in 1..18) { $null = [Booki.Win]::SetCursorPos($x + [int](($tox - $x) * $n / 18), $y + [int](($toy - $y) * $n / 18)); Start-Sleep -Milliseconds 25 }
  Start-Sleep -Milliseconds 400; Save-Screen "board-$Label"; [Booki.Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900; $null = [Booki.Win]::SetCursorPos(2, 2)
  Say "board, ${Label}: $(Read-Board)"
}
function Expect-Board([string]$Like) { if ((Read-Board) -notlike $Like) { Fail "board: it is '$(Read-Board)' and not '$Like'" } }
# A dock as people have it: groups with a line between each, and widgets. It is one bar, what is picked opens under it, and a new app is offered its group.
function Test-Strip {
  $apart = { param($n) @{ id = "s$n"; kind = 'separator' } }
  $one = { param($id, $name, $file) @{ id = $id; kind = 'app'; name = $name; path = "C:/Windows/System32/$file.exe" } }
  $whole = @(
    @{ id = 'fun'; kind = 'group'; name = 'Ocio'; children = @((& $one 'c1' 'Spotify' 'osk'), (& $one 'c2' 'Steam' 'mstsc')) }, (& $apart 1),
    @{ id = 'web'; kind = 'group'; name = 'Trabajo y web'; children = @((& $one 'c3' 'Firefox' 'dxdiag'), (& $one 'c4' 'Chrome' 'write')) }, (& $apart 2),
    @{ id = 'make'; kind = 'group'; name = 'Design and video'; children = @((& $one 'c5' 'Paint' 'mspaint'), (& $one 'c6' 'Blender' 'charmap'), (& $one 'c7' 'OBS Studio' 'psr')) }, (& $apart 3),
    @{ id = 'ai'; kind = 'group'; name = 'IA'; children = @((& $one 'c8' 'Claude' 'msinfo32'), (& $one 'c9' 'ChatGPT' 'eventvwr')) }, (& $apart 4),
    (& $one 'talk' 'Slack' 'cmd'), (& $apart 5),
    @{ id = 'tools'; kind = 'group'; name = 'Utilidades'; children = @((& $one 'c10' 'Notepad' 'notepad'), (& $one 'c11' 'Calculator' 'calc')) }, (& $apart 6),
    @{ id = 'w1'; kind = 'widget'; widget = 'ai' }, @{ id = 'w2'; kind = 'widget'; widget = 'devices' }, @{ id = 'w3'; kind = 'widget'; widget = 'clipboard' }, @{ id = 'w4'; kind = 'widget'; widget = 'volume' }, (& $apart 7),
    @{ id = 'w5'; kind = 'widget'; widget = 'assistant' }, @{ id = 'bin'; kind = 'trash'; name = 'Recycle Bin' })
  $script:keeps = @{ pinned = $whole }
  foreach ($tone in 'dark', 'light') {
    Start-Settings "prefs-strip-$tone" $tone 'apps'; Save-Window "strip-$tone"
    Use-Named 'IA'; Save-Window "strip-$tone-group"; Use-Named 'Slack'; Save-Window "strip-$tone-app"
    if ($tone -eq 'dark') {
      $all = Read-Board; Use-Named 'IA'; Use-Named $text['strip.addHere']; Save-Window 'strip-aims'
      Use-Named $text['tab.widgets'] ; Save-Window 'strip-widgets-tab'
      Send-Keys '{ESC}'
    }
    Stop-Settings "prefs-strip-$tone"
  }
  Start-Settings 'prefs-strip-used' 'dark' 'apps'; $all = Read-Board; Use-Named $text['act.quit']; Start-Sleep -Milliseconds 500; if ($running.HasExited) { Fail 'strip: it was closed without being asked again' }; Save-Window 'strip-sure'; Start-Sleep -Seconds 5
  Move-Tile 'Slack' 'IA' 0.5 'strip-in'; Expect-Board '*IA(Claude+ChatGPT+Slack)*'
  Use-Named $text['act.undo']; Start-Sleep -Milliseconds 700; Say "strip, undone: $((Read-Board) -eq $all) (True is right)"; Expect-Board $all
  Use-Named 'IA'; Move-Tile 'Claude' 'Slack' 0.95 'strip-out'; Expect-Board '*IA(ChatGPT)*Slack, Claude*'
  $kept = Join-Path $data 'assistant.dat'; Say "strip: where things go is remembered: $(Test-Path $kept) (True is right)"
  Use-Named 'Slack'; Use-Named $text['m.remove']; Start-Sleep -Milliseconds 700; if ((Read-Board) -like '*Slack*') { Fail 'strip: it was not taken off' }
  Save-Window 'strip-end'; Use-Named $titles['assistant']; Turn-Wheel 3; Save-Window 'strip-remembers'; Stop-Settings 'prefs-strip-used'
  $script:keeps = $null
}
# The copy in a folder: one of before could be read by anybody, and with a password it is another that cannot.
function Test-Copy {
  $folder = Join-Path $env:TEMP 'a cloud'; Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue; $null = New-Item -ItemType Directory $folder
  $open = Join-Path $folder 'Booki backup.json'; $shut = Join-Path $folder 'Booki backup.booki'; '{ "pinned": [] }' | Set-Content $open
  $script:keeps = @{ backupFolder = $folder; iconSize = 52; pinned = @(@{ id = 'n'; kind = 'widget'; widget = 'notes'; style = @{ notes = @(@{ id = 'x'; text = 'A secret of mine' }) } }) }
  Start-Settings 'prefs-copy' 'light' 'profiles'; Turn-Wheel 30; Save-Window 'copy-open'
  Use-Named $text['backup.word']; Send-Keys 'short{ENTER}'; Start-Sleep -Seconds 1; if (Test-Path $shut) { Fail 'copy: a password of five letters was taken' }
  Use-Named $text['backup.word']; Send-Keys '^acorrect horse{ENTER}'; Start-Sleep -Seconds 4; Save-Window 'copy-shut'
  if (-not (Test-Path $shut)) { Fail 'copy: there is no copy'; Stop-Settings 'prefs-copy'; $script:keeps = $null; return }
  if (Test-Path $open) { Fail 'copy: the one that can be read is still there' }
  foreach ($never in 'secret', 'notes', 'correct horse') { if ((Get-Content $shut -Raw) -match $never) { Fail "copy: it can be read: $never" } }
  $was = (Get-Item $shut).LastWriteTimeUtc; Use-Named $titles['appearance']; Use-Named $text['theme.dark']; Start-Sleep -Seconds 7; if ((Get-Item $shut).LastWriteTimeUtc -le $was) { Fail 'copy: it does not follow a change' }
  Use-Named $titles['profiles']; Turn-Wheel 30; Use-Named $text['backup.restore']; Start-Sleep -Seconds 3; Save-Window 'copy-back'; if (-not (Find-Named $text['prof.apply'])) { Fail 'copy: it does not open on the PC that made it' }
  Stop-Settings 'prefs-copy'
  # Another PC, that does not have what this one keeps.
  $script:keeps.iconSize = 40; Start-Settings 'prefs-copy-there' 'light' 'profiles'; Turn-Wheel 30; Use-Named $text['backup.restore']; Start-Sleep -Seconds 3; Save-Window 'copy-asks'
  Send-Keys 'correct horse{ENTER}'; Start-Sleep -Seconds 4; Save-Window 'copy-there'; if (-not (Find-Named $text['prof.apply'])) { Fail 'copy: its password does not open it' }
  Stop-Settings 'prefs-copy-there'; $script:keeps = $null; Remove-Item $folder -Recurse -Force
}
# A way of working asked for in words: its dock is another, and the one there was is kept.
function Test-Modes {
  $answers = Join-Path $env:TEMP 'modes.txt'; $env:BOOKI_ANSWERS = $answers; $hour = (Get-Date).Hour
  $from = '{0:00}:00' -f (($hour + 23) % 24); $to = '{0:00}:59' -f (($hour + 1) % 24)
  "{`"say`": `"A dock for work.`", `"remove`": [`"p3`"], `"settings`": {`"iconSize`": 40}, `"acts`": [{`"act`": `"newProfile`", `"name`": `"Work`", `"from`": `"$from`", `"to`": `"$to`", `"days`": [0,1,2,3,4,5,6]}]}" | Set-Content $answers -Encoding utf8NoBOM
  Start-Settings 'prefs-modes' 'dark' 'assistant'; $was = Read-Board; Use-Named $text['assist.placeholder']; Send-Keys 'a work mode{ENTER}'; Start-Sleep -Seconds 5; Save-Window 'modes-asked'
  Use-Named $text['assist.accept']; Start-Sleep -Seconds 6; Save-Window 'modes-made'; $now = Read-Config
  Say "modes: $(Read-Board); in $($now.lastProfile), from $($now.profileRules.scheduleFrom) to $($now.profileRules.scheduleTo), otherwise $($now.profileRules.otherProfile)"
  if ($now.lastProfile -ne 'Work' -or $now.profileRules.scheduleProfile -ne 'Work' -or $now.profileRules.otherProfile -ne $text['prof.first']) { Fail 'modes: the profile and its hours are not there' }
  $first = Join-Path $data "profiles/$($text['prof.first']).json"; if (-not (Test-Path $first)) { Fail 'modes: the dock there was is not kept' } elseif (-not ((Read-Sealed $first | ConvertFrom-Json).pinned.id -contains 'paint')) { Fail 'modes: the dock there was lost something' }
  if ((Read-Config).pinned.id -contains 'paint' -or $now.iconSize -ne 40) { Fail 'modes: the new one is not as it was proposed' }
  Remove-Item Env:BOOKI_ANSWERS; Stop-Settings 'prefs-modes'
}
# Booki in a file, shut with a password, and open on a PC that has other programs.
function Test-Carry {
  $file = Join-Path $env:TEMP 'test.booki'; Remove-Item $file -ErrorAction SilentlyContinue; $env:BOOKI_FILE = $file
  $app = { param($id, $name, $path) @{ id = $id; kind = 'app'; name = $name; path = $path } }
  $script:keeps = @{ iconSize = 52; pinned = @(@{ id = 'g'; kind = 'group'; name = 'Mine'; children = @((& $app 'a' 'Notepad' 'C:/Somewhere/else/notepad.exe'), (& $app 'b' 'Rare thing' 'D:/Old/rare-thing.exe')) },
    @{ id = 'n'; kind = 'widget'; widget = 'notes'; style = @{ notes = @(@{ id = 'x'; text = 'A secret of mine' }) } }, @{ id = 's'; kind = 'separator' }, (& $app 'w' 'News' 'https://news.example.com/')) }
  Start-Settings 'prefs-carry-out' 'dark' 'profiles'; Turn-Wheel 9; Save-Window 'carry-out'
  Use-Named $text['carry.word']; Send-Keys 'correct horse'; Start-Sleep -Milliseconds 400; Save-Window 'carry-word'
  Use-Named $text['carry.saveDo']; Start-Sleep -Seconds 3; Save-Window 'carry-saved'
  if (-not (Test-Path $file)) { Fail 'carry: there is no file'; Stop-Settings 'prefs-carry-out'; return }
  $has = Get-Content $file -Raw; foreach ($never in 'secret', 'Notepad', 'Somewhere', 'news.example', 'correct horse') { if ($has -match $never) { Fail "carry: the file can be read: $never" } }
  $told = @((Get-Settings).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }); if ($told -match 'correct horse') { Fail 'carry: the password is told' }
  Stop-Settings 'prefs-carry-out'; $script:keeps = $null
  Start-Settings 'prefs-carry-in' 'light' 'profiles'; $was = Read-Board
  Use-Named $text['carry.open']; Start-Sleep -Seconds 3; Save-Window 'carry-asks'
  Send-Keys 'wrong{ENTER}'; Start-Sleep -Seconds 3; Save-Window 'carry-wrong'; Send-Keys 'correct horse{ENTER}'; Start-Sleep -Seconds 4; Save-Window 'carry-came'
  if ((Read-Board) -ne $was) { Fail 'carry: it was put on before it was accepted' }
  Use-Named $text['carry.do']; Start-Sleep -Seconds 3; Save-Window 'carry-done'; Say "carry: the dock is $(Read-Board), icons of $((Read-Config).iconSize)"
  Expect-Board 'Mine(Notepad), *News'; if ((Read-Config).iconSize -ne 52) { Fail 'carry: how it looks did not come' }
  if ((Read-Config).pinned[0].children[0].path -match 'Somewhere') { Fail 'carry: it opens where it was on the other PC' }
  if (-not ((Read-Config).pinned | ConvertTo-Json -Depth 9).Contains('A secret of mine')) { Fail 'carry: the note did not come' }
  Use-Named $titles['apps']; Use-Named $text['act.undo']; Start-Sleep -Seconds 1; Say "carry: and back: $((Read-Board) -eq $was) (True is right)"; Expect-Board $was
  Stop-Settings 'prefs-carry-in'; Remove-Item Env:BOOKI_FILE; Remove-Item $file -ErrorAction SilentlyContinue
}
function Find-On([string]$Class, [string]$Like) {
  foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, $Class))) {
    if ($window.Current.Name -like '*Settings*') { continue }
    foreach ($one in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) { if ($one.Current.Name -like $Like) { $box = $one.Current.BoundingRectangle; return @([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2)) } }
  }
}
function Push-At($At) { if (-not $At) { return $false }; foreach ($n in 6..0) { $null = [Booki.Win]::SetCursorPos($At[0] - 4 * $n, $At[1]); Start-Sleep -Milliseconds 20 }; [Booki.Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 50; [Booki.Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); $true }
function Set-Groups {
  $app = { param($id, $name, $path) @{ id = $id; kind = 'app'; name = $name; path = "C:/Windows/$path" } }
  $many = @((& $app 'g1' 'Paint' 'System32/mspaint.exe'), (& $app 'g2' 'Notepad' 'System32/notepad.exe'), (& $app 'g3' 'Explorer' 'explorer.exe'), (& $app 'g4' 'Task Manager' 'System32/Taskmgr.exe'), (& $app 'g5' 'Registry' 'regedit.exe'), (& $app 'g6' 'Character Map' 'System32/charmap.exe'))
  $script:more = @(@{ id = 'six'; kind = 'group'; name = 'Seis cosas'; children = $many }, @{ id = 'three'; kind = 'group'; name = 'Tres'; children = @($many[0..2] | ForEach-Object { $one = $_.Clone(); $one.id += 'b'; $one }) }, @{ id = 'drawn'; kind = 'group'; name = 'Dibujo'; style = @{ glyph = 'heart'; color = '#bb2649' }; children = @($many[3..4] | ForEach-Object { $one = $_.Clone(); $one.id += 'c'; $one }) })
}
# A group: how it is seen, its panel, its edition, a menu for each place, and one move to open an app.
function Test-Groups {
  Set-Groups
  foreach ($look in 'mosaic', 'lead') {
    $tone = $(if ($look -eq 'mosaic') { 'dark' } else { 'light' }); $script:keeps = @{ autoHideMode = 'off'; iconSize = 56; language = 'es'; groupLook = $look }
    Start-Settings "prefs-groups-$look" $tone '' $true; Start-Sleep 9; Save-Screen "groups-$look"
    if (-not (Push-At (Find-On 'BookiHands' 'Seis cosas*'))) { Fail 'groups: it is not on the dock' }; Start-Sleep -Milliseconds 900; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 400; Save-Screen "groups-$look-panel"
    if ($look -eq 'mosaic') {
      $right = { param($At) $null = [Booki.Win]::SetCursorPos($At[0], $At[1]); Start-Sleep -Milliseconds 120; [Booki.Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 800 }
      & $right (Find-On 'BookiPanel' 'Notepad'); Save-Screen 'groups-menu-app'; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 400
      $null = Push-At (Find-On 'BookiPanel' $names['es']['text']['library.more']); Start-Sleep -Milliseconds 800; Save-Screen 'groups-menu-group'
      if (-not (Push-At (Find-On 'BookiPanel' $names['es']['text']['m.editGroup']))) { Fail 'groups: nothing edits it' }; Start-Sleep -Milliseconds 800; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 300; Save-Screen 'groups-edit'
      $null = Push-At (Find-On 'BookiPanel' $names['es']['text']['group.own']); Start-Sleep -Milliseconds 700; Save-Screen 'groups-edit-own'
      $null = Push-At (Find-On 'BookiPanel' $names['es']['text']['w.done']); Start-Sleep -Milliseconds 700; Save-Screen 'groups-edited'; if (-not (Find-On 'BookiPanel' 'Task Manager')) { Fail 'groups: leaving the edition shut the group' }
      $style = ((Read-Config).pinned | Where-Object id -eq 'six').style; Say "groups: it is seen as '$($style.groupLook)' (icon is right)"
    }
    Stop-Settings "prefs-groups-$look"
  }
}
# Pressed, taken to an app and let go.
function Test-Slide {
  Set-Groups
  Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force
  $script:keeps = @{ autoHideMode = 'off'; iconSize = 56; groupLook = 'lead'; groupOpens = 'list' }; Start-Settings 'prefs-groups-list' 'dark' '' $true; Start-Sleep 9
  $at = Find-On 'BookiHands' 'Seis cosas*'; $null = [Booki.Win]::SetCursorPos($at[0], $at[1]); Start-Sleep -Milliseconds 150; [Booki.Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 600; Save-Screen 'groups-list-pressed'
  $to = Find-On 'BookiPanel' 'Character Map'; if (-not $to) { Fail 'groups: pressing it opened no list'; [Booki.Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) } else {
    foreach ($n in 1..12) { $null = [Booki.Win]::SetCursorPos([int]($at[0] + ($to[0] - $at[0]) * $n / 12), [int]($at[1] + ($to[1] - $at[1]) * $n / 12)); Start-Sleep -Milliseconds 30 }; Start-Sleep -Milliseconds 250; Save-Screen 'groups-list-over'; [Booki.Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 3; Save-Screen 'groups-list-opened'
    if (Get-Process charmap -ErrorAction SilentlyContinue) { Say 'groups: one move opened the app' } else { Fail 'groups: the app was not opened by letting go on it' }; Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force; if (Find-On 'BookiPanel' 'Character Map') { Fail 'groups: the list is still there' } }
  $null = Push-At (Find-On 'BookiHands' 'Seis cosas*'); $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 700; Save-Screen 'groups-list-click'; if (-not (Find-On 'BookiPanel' 'Character Map')) { Fail 'groups: with a plain click the list did not stay' }
  $null = Push-At (Find-On 'BookiHands' 'Seis cosas*'); Start-Sleep -Milliseconds 700; if (Find-On 'BookiPanel' 'Character Map') { Fail 'groups: another click does not shut it' }
  $script:keeps = $null; $script:more = @(); Stop-Settings 'prefs-groups-list'
}
# The timer is run from the dock itself; one that comes and clicks at once opens it, as always.
function Test-Pushes {
  $env:BOOKI_LOUD = '40'
  $script:more = @(@{ id = 'long'; kind = 'widget'; widget = 'focus'; style = @{ span = 3 } }, @{ id = 'loud'; kind = 'widget'; widget = 'volume'; style = @{ span = 3 } }); $script:keeps = @{ autoHideMode = 'off'; iconSize = 56; language = 'es' }; Start-Settings 'prefs-pushes' 'dark' '' $true; Start-Sleep 9
  $timer = Find-On 'BookiHands' 'Enfoque*'; $loud = Find-On 'BookiHands' 'Volumen*'; $style = { ((Read-Config).pinned | Where-Object id -eq 'long').style }
  $timers = foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiHands'))) { foreach ($one in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) { if ($one.Current.Name -like 'Enfoque*') { $one.Current.BoundingRectangle } } }
  $short = $timers[0]; $long = $timers[-1]; $row = [int]($long.Y + $long.Height / 2); $size = $long.Height
  $null = [Booki.Win]::SetCursorPos([int]($short.X + $short.Width / 2), $row); Start-Sleep -Milliseconds 700; Save-Screen 'pushes-short'
  $null = [Booki.Win]::SetCursorPos([int]($long.Right - $size * 0.48), $row); Start-Sleep -Milliseconds 700; Save-Screen 'pushes-timer'
  $press = { [Booki.Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900 }
  & $press; $runs = [long](& $style).endsAt; Save-Screen 'pushes-runs'; $null = [Booki.Win]::SetCursorPos([int]($long.Right - $size * 1.2), $row); Start-Sleep -Milliseconds 500; & $press; $more = [long](& $style).endsAt
  Say "pushes: it runs: $($runs -gt 0) (True is right); and $([int](($more - $runs) / 1000)) s more (300 is right)"; if ($runs -le 0 -or [Math]::Abs(($more - $runs) / 1000 - 300) -gt 3) { Fail 'pushes: the timer was not run from the dock' }
  if ($loud) { $null = [Booki.Win]::SetCursorPos($loud[0], $loud[1]); Start-Sleep -Milliseconds 700; Save-Screen 'pushes-loud' }
  $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 600; $null = [Booki.Win]::SetCursorPos([int]($long.X + $size * 0.4), $row); Start-Sleep -Milliseconds 900; & $press; Save-Screen 'pushes-opens'; if (-not (Find-On 'BookiPanel' '*')) { Fail 'pushes: what it says does not open it' }; $runs = [long](& $style).endsAt; if ($runs -ne $more) { Fail 'pushes: opening it changed the timer' }
  $script:more = @(); $script:keeps = $null; Stop-Settings 'prefs-pushes'; $env:BOOKI_LOUD = $null
}
# What is asked for in the launcher, what was copied and the day: worked out here, and with OpenCode's answers rehearsed.
function Test-Smart {
  $answers = Join-Path $env:TEMP 'smart.txt'; $env:BOOKI_ANSWERS = $answers; $env:BOOKI_DND = 'off'; $env:BOOKI_LOUD = '40'
  @('{"act": "timer", "minutes": 45}', '{"text": "Reunión el martes; llevar el informe y dos copias."}', '{"tasks": [{"title": "Dentista", "at": "10:00", "date": "2099-01-01"}, {"title": "Comprar pan"}, {"title": "Llamar a Ana"}]}') | Set-Content $answers -Encoding utf8NoBOM
  $script:more = @(@{ id = 'copied'; kind = 'widget'; widget = 'clipboard' }, @{ id = 'jot'; kind = 'widget'; widget = 'notes'; style = @{ note = 'Pan, leche y café'; notes = @(@{ id = 'main'; text = 'Pan, leche y café'; at = 2 }); activeNote = 'main' } })
  $script:keeps = @{ autoHideMode = 'off'; iconSize = 48; language = 'es' }; Start-Settings 'prefs-smart' 'dark' '' $true; Start-Sleep 9
  $asks = { param([string]$What, [string]$Label, [string]$Sees) Send-Keys '^% '; Start-Sleep -Milliseconds 1300; Send-Keys $What; Start-Sleep -Milliseconds 900; Save-Screen "smart-$Label"; if ($Sees -and -not (Find-On 'BookiPanel' $Sees)) { Fail "smart: '$What' does not show '$Sees'" } }
  $focus = { ((Read-Config).pinned | Where-Object id -eq 'focus').style }
  & $asks 'silenciar en 20 min' 'later' 'Silenciar*'; Send-Keys '{ENTER}'; Start-Sleep 1; Save-Screen 'smart-later-said'; if (-not (Find-On 'BookiPanel' 'Silenciar*')) { Fail 'smart: it was not said that it will be done' }
  & $asks '' 'planned' 'Silenciar*'; Send-Keys '{ENTER}'; Start-Sleep -Milliseconds 800; Save-Screen 'smart-planned-gone'; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 500
  & $asks 'gimnasio a las 8' 'task' 'Gimnasio*'; Send-Keys '{ENTER}'; Start-Sleep 1; Save-Screen 'smart-task-said'; $task = @((& $focus).tasks)[0]; Say "smart: the task is '$($task.text)' at $($task.remind.at)"; if ($task.text -ne 'Gimnasio' -or $task.remind.at -notin '08:00', '20:00') { Fail 'smart: the task was not kept' }
  & $asks 'tamaño iconos' 'tune' 'Tamaño de iconos'; foreach ($n in 1..2) { $null = Push-At (Find-On 'BookiPanel' 'Tamaño de iconos +'); Start-Sleep -Milliseconds 900 }; Save-Screen 'smart-tuned'; $size = (Read-Config).iconSize; Say "smart: icons of $size (56 is right)"; if ($size -ne 56) { Fail 'smart: the size was not changed there' }; if (-not (Find-On 'BookiPanel' 'Tamaño de iconos +')) { Fail 'smart: the launcher went away while it was changed' }; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 600
  & $asks 'ponme tres cuartos de hora para estudiar' 'mind' 'ponme tres*'; $null = Push-At (Find-On 'BookiPanel' 'ponme tres*'); Start-Sleep -Milliseconds 700; Save-Screen 'smart-minding'; Start-Sleep 3; Save-Screen 'smart-minded'; if (-not (Find-On 'BookiPanel' 'Temporizador de 45*')) { Fail 'smart: what OpenCode understood is not shown' }; Send-Keys '{ENTER}'; Start-Sleep 1; Save-Screen 'smart-minded-done'; if (-not [long](& $focus).endsAt) { Fail 'smart: it was not done' }
  # What was copied.
  foreach ($text in 'La reunión será el martes por la mañana en la sala grande. Hay que llevar el informe impreso y dos copias para el equipo, y llegar diez minutos antes para preparar el proyector.', 'Reunión martes 10:00', '#3A86FF', 'https://www.youtube.com/watch?v=dQw4w9WgXcQ') { Set-Clipboard $text; Start-Sleep -Milliseconds 900 }
  $null = Push-At (Find-On 'BookiHands' 'Portapapeles*'); Start-Sleep 1; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 400; Save-Screen 'smart-clips'; foreach ($name in 'Abrir', 'Usar en el dock', 'Recordármelo') { if (-not (Find-On 'BookiPanel' $name)) { Fail "smart: the clipboard does not offer '$name'" } }
  # What does not fit in a card is in its menu.
  $link = Find-On 'BookiPanel' 'https://www.youtube.com*'; if ($link) { $null = [Booki.Win]::SetCursorPos($link[0], $link[1]); Start-Sleep -Milliseconds 200; [Booki.Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700; Save-Screen 'smart-clip-link'; if (-not (Find-On 'BookiPanel' 'Descargar')) { Fail "smart: a link cannot be downloaded" }; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 500 } else { Fail 'smart: the link is not there' }
  $null = Push-At (Find-On 'BookiPanel' 'Recordármelo'); Start-Sleep 1; Save-Screen 'smart-remind'; $task = @((& $focus).tasks)[-1]; if ($task.text -ne 'Reunión' -or $task.remind.at -ne '10:00') { Fail "smart: what was copied is not a task: '$($task.text)' $($task.remind.at)" }
  $null = Push-At (Find-On 'BookiHands' 'Portapapeles*'); Start-Sleep 1; $long = Find-On 'BookiPanel' 'La reunión será*'; if ($long) { $null = [Booki.Win]::SetCursorPos($long[0], $long[1]); Start-Sleep -Milliseconds 200; [Booki.Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700; Save-Screen 'smart-clip-menu'; $null = Push-At (Find-On 'BookiPanel' 'Resumir'); Start-Sleep -Milliseconds 600; Save-Screen 'smart-clip-thinks'; Start-Sleep 3; Save-Screen 'smart-clip-short' } else { Fail 'smart: the long text is not there' }; Send-Keys '{ESC}'; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 600
  # The day.
  $null = Push-At (Find-On 'BookiHands' 'Reloj*'); Start-Sleep 1; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 400; Save-Screen 'smart-day'; if (-not (Find-On 'BookiPanel' 'Gimnasio*')) { Fail 'smart: the day has not the task' }
  $field = Find-On 'BookiPanel' 'Añade algo*'; if (-not (Push-At $field)) { Fail 'smart: the day has no line to write in' } else { Send-Keys 'dentista mañana a las 10, comprar pan y llamar a Ana'; Start-Sleep -Milliseconds 600; Save-Screen 'smart-day-written'; $many = @((& $focus).tasks).Count; $null = Push-At (Find-On 'BookiPanel' 'Varias a la vez*'); Start-Sleep 4; Save-Screen 'smart-day-apart'; $now = @((& $focus).tasks).Count; Say "smart: $many tasks, and $now after three were said at once"; if ($now -ne $many + 3) { Fail 'smart: they were not put apart' } }
  Remove-Item Env:BOOKI_ANSWERS, Env:BOOKI_DND, Env:BOOKI_LOUD; $script:more = @(); $script:keeps = $null; Stop-Settings 'prefs-smart'
}
# What is of one person: their folder put in order and as it was, a text written for them, and ideas from their own hours.
function Test-Mine {
  $t = $names['es']['text']; $answers = Join-Path $env:TEMP 'mine.txt'; $env:BOOKI_ANSWERS = $answers; $env:BOOKI_DND = 'off'
  @('{"goes": [[0, "facturas", "Luz, diciembre"], [4, "Facturas", "Agua, noviembre 2031"], [1, "Historia", "Apuntes, tema 4"], [6, "Historia", "Examen 2025"], [8, "Lisboa", "Billetes"], [9, "Lisboa", "Hotel"], [10, "Lisboa", ""], [3, "Instaladores", "setup_v8"], [40, "Nada", ""]]}',
    '{"text": "¡Hola! Sí, cuenta conmigo. ¿Te viene bien el jueves en vez del miércoles?\n\nUn saludo."}', '{"text": "Sí, pero mejor el jueves."}',
    '{"ideas": [{"do": "group", "apps": [0, 1], "name": "Trabajo", "why": "Las usas juntas casi cada mañana, de 9 a 12."}, {"do": "add", "apps": [0], "why": "Ya está en el dock."}]}') | Set-Content $answers -Encoding utf8NoBOM
  $home1 = Join-Path $env:USERPROFILE 'Descargas'; Remove-Item $home1 -Recurse -Force -ErrorAction SilentlyContinue; $null = New-Item -ItemType Directory (Join-Path $home1 'Facturas'); Set-Content (Join-Path $home1 'Facturas/Luz, diciembre.pdf') 'antes'
  $loose = 'factura_luz_dic (3).pdf', 'hist_apuntes_t4 v2.docx', 'IMG_20261201_1012.jpg', 'setup_v8 (1).exe', 'factura_agua_nov.pdf', 'captura.png', 'hist_examen_2025.pdf', 'cancion.mp3', 'viaje_lisboa_billetes.pdf', 'viaje_lisboa_hotel.pdf', 'fotos_lisboa.zip', 'notas.txt', 'raro.xyz', 'pelicula.mkv.crdownload', 'atajo.lnk'
  $n = 0; foreach ($file in $loose) { $path = Join-Path $home1 $file; Set-Content $path $file; (Get-Item $path).LastWriteTime = (Get-Date).AddDays(-$n * 9).AddMinutes(-5); $n++ }
  $tree = { (Get-ChildItem $home1 -Recurse -File | ForEach-Object { "$($_.FullName.Substring($home1.Length + 1))=$((Get-Content $_.FullName -Raw).Trim())" } | Sort-Object) -join '; ' }; $before = & $tree
  # Three weeks of somebody: three apps in the mornings, one at night and one of a group every day.
  $note = @{}; foreach ($one in 'explorer.exe', 'system32\notepad.exe', 'system32\mspaint.exe', 'regedit.exe', 'system32\taskmgr.exe') { $note["c:\windows\$one"] = [ordered]@{} }; $late = [ordered]@{}; $pair = @()
  foreach ($back in 1..21) { $day = (Get-Date).Date.AddDays(-$back); $number = [int]($day - [datetime]'1970-01-01').TotalDays; $note['c:\windows\system32\taskmgr.exe']["$number"] = (1 -shl 10) -bor (1 -shl 16) -bor (1 -shl 22)
    if ($day.DayOfWeek -in 'Saturday', 'Sunday') { continue }; $pair += $number
    $note['c:\windows\explorer.exe']["$number"] = (1 -shl 9) -bor (1 -shl 10); $note['c:\windows\system32\notepad.exe']["$number"] = 1 -shl 10; $note['c:\windows\system32\mspaint.exe']["$number"] = (1 -shl 10) -bor (1 -shl 11) }
  $script:learned = @{ used = $note; after = @{ "c:\windows\explorer.exe`nc:\windows\system32\mspaint.exe" = $pair }; never = @() }
  $script:more = @(@{ id = 'loose'; kind = 'folder'; name = 'Descargas'; path = $home1 }); $script:keeps = @{ autoHideMode = 'off'; iconSize = 48; language = 'es'; assistantAi = $true }
  Start-Settings 'prefs-mine' 'dark' '' $true; Start-Sleep 9
  $push = { param([string]$What, [string]$Label, [double]$Wait = 1) if (-not (Push-At (Find-On 'BookiPanel' $What))) { Fail "mine: there is no '$What' to press" }; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds ([int]($Wait * 1000)); if ($Label) { Save-Screen "mine-$Label" } }
  # The folder: by type, by month, and by its names, with what goes in sight before it goes.
  $null = Push-At (Find-On 'BookiHands' 'Descargas*'); Start-Sleep 2; Save-Screen 'mine-folder'
  & $push $t['sort.open'] 'sort-kind' 1.5; if (-not (Find-On 'BookiPanel' $t['sort.put'].Replace('{n}', '12'))) { Fail 'mine: by type it is not 12 files' }
  if (Find-On 'BookiPanel' 'pelicula*') { Fail 'mine: a download on its way is to be moved' }
  & $push $t['sort.month'] 'sort-month'; & $push $t['sort.names'] 'sort-asks'
  if (Find-On 'BookiPanel' $t['sort.put'].Replace('{n}', '8')) { Fail 'mine: it was asked before anybody pressed' }
  & $push $t['sort.ask'] 'sort-thinks' 0.7; Start-Sleep 3; Save-Screen 'mine-sort-names'
  if (Find-On 'BookiPanel' '*2031*') { Fail 'mine: a year that nobody said is in a name' }
  & $push 'Billetes.pdf' 'sort-chosen'; & $push $t['sort.put'].Replace('{n}', '7') 'sort-done' 1.6; Start-Sleep 1; Save-Screen 'mine-sort-after'
  $after = & $tree; Say "mine: the folder is now $after"
  foreach ($one in 'Facturas\Luz, diciembre.pdf=antes', 'Facturas\Luz, diciembre (2).pdf=factura_luz_dic (3).pdf', 'Facturas\factura_agua_nov.pdf=', 'Lisboa\Hotel.pdf=viaje_lisboa_hotel.pdf', 'Historia\Examen 2025.pdf=', 'viaje_lisboa_billetes.pdf=viaje_lisboa_billetes.pdf', 'Instaladores\setup_v8.exe=setup_v8 (1).exe') { if (-not $after.Contains($one)) { Fail "mine: '$one' is not in the folder" } }
  $null = Push-At (Find-On 'BookiPanel' $t['act.undo']); Start-Sleep 2; Save-Screen 'mine-sort-undone'; if ((& $tree) -ne $before) { Fail "mine: it is not as it was: $(& $tree)" }; if (Test-Path (Join-Path $home1 'Lisboa')) { Fail 'mine: a folder was left behind' }
  # The same by type, and undone from the folder, later.
  if (-not (Find-On 'BookiPanel' $t['sort.open'])) { $null = Push-At (Find-On 'BookiHands' 'Descargas*'); Start-Sleep 2 }; & $push $t['sort.open'] '' 1.5; & $push $t['sort.put'].Replace('{n}', '12') '' 2; Send-Keys '{ESC}'; Start-Sleep 9
  $null = Push-At (Find-On 'BookiHands' 'Descargas*'); Start-Sleep 2; Save-Screen 'mine-sorted'; $box = Find-On 'BookiPanel' $t['folder.look']; $null = Push-At $box; Start-Sleep 1; Save-Screen 'mine-views'; & $push $t['sort.open'] 'sort-again' 1.5
  & $push $t['act.undo'] 'sort-undone-later' 2; if ((& $tree) -ne $before) { Fail "mine: undone later it is not as it was: $(& $tree)" }; Send-Keys '{ESC}'; Start-Sleep 1
  # Something that is written for them.
  Send-Keys '^% '; Start-Sleep -Milliseconds 1300; Send-Keys 'responde que sí, pero mejor el jueves'; Start-Sleep -Milliseconds 900; Save-Screen 'mine-write'; Send-Keys '{ENTER}'; Start-Sleep -Milliseconds 700; Save-Screen 'mine-write-thinks'; Start-Sleep 3; Save-Screen 'mine-written'
  if (-not (Find-On 'BookiPanel' '*cuenta conmigo*')) { Fail 'mine: what was written is not shown' }; & $push $t['write.shorter'] 'written-thinks' 0.7; Start-Sleep 3; Save-Screen 'mine-written-shorter'
  [System.Windows.Forms.Clipboard]::SetText('antes'); Send-Keys '{ENTER}'; Start-Sleep -Milliseconds 400; Save-Screen 'mine-written-copied'; Start-Sleep 1; $kept = [System.Windows.Forms.Clipboard]::GetText(); if ($kept -ne 'Sí, pero mejor el jueves.') { Fail "mine: what was copied is '$kept'" }
  Stop-Settings 'prefs-mine'
  # The ideas, and what goes before more are asked for.
  @(Get-Content $answers)[3] | Set-Content $answers -Encoding utf8NoBOM
  Start-Settings 'prefs-hours' 'dark' 'home'; Start-Sleep 4; Turn-Wheel 5; Save-Window 'mine-ideas'
  foreach ($one in 'rhythm.hoursDo', 'rhythm.outDo', 'rhythm.besideDo') { if (-not (Find-Once $t[$one])) { Fail "mine: '$($t[$one])' is not offered" } }
  Use-Named $t['ideas.think']; Turn-Wheel 9; Save-Window 'mine-ideas-sends'; Use-Named $t['sort.ask']; Start-Sleep 4; Turn-Wheel -20; Turn-Wheel 5; Save-Window 'mine-ideas-thought'; if (-not (Find-Once '*Las usas juntas*') -and -not (Find-Once $t['ideas.groupDo'])) { Fail 'mine: what OpenCode thought of is not shown' }
  Use-Named $t['rhythm.outDo']; Start-Sleep 1; if (-not ((Read-Config).pinned | Where-Object id -eq 'taskmgr')) { Fail 'mine: it was not taken out of its group' }; Save-Screen 'mine-out'
  $many = @((Read-Config).pinned).Count; Use-Named $t['rhythm.hoursDo']; Start-Sleep 3; Save-Screen 'mine-hours'; $rules = (Read-Config).profileRules; Say "mine: the hours are $($rules | ConvertTo-Json -Compress)"
  if (-not $rules.enabled -or $rules.scheduleProfile -ne $t['rhythm.name.morning'] -or $rules.scheduleFrom -ne '09:00' -or -not $rules.otherProfile) { Fail 'mine: the mornings have no profile of their own' }
  Use-Named $t['tab.profiles']; Start-Sleep 2; Save-Window 'mine-profiles'; Say "mine: $many pins before, and $(@((Read-Config).pinned).Count) now, in '$((Read-Config).lastProfile)'"
  Remove-Item Env:BOOKI_ANSWERS, Env:BOOKI_DND; $script:more = @(); $script:keeps = $null; $script:learned = $null; Stop-Settings 'prefs-hours'; Remove-Item $home1 -Recurse -Force -ErrorAction SilentlyContinue
}
# The first start by itself, what Settings tells of the dock, going back to before a change, the menu of an app and the profiles.
function Test-Steps {
  $t = $names['es']['text']; $script:keeps = @{ onboarded = $false; pinned = @(); language = 'es'; autoHideMode = 'off'; iconSize = 48 }
  Start-Settings 'prefs-first' 'dark' '' $true; foreach ($try in 1..60) { Start-Sleep -Milliseconds 500; if (Get-Settings) { break } }; Start-Sleep 5; Save-Screen 'steps-apps'
  if (-not (Get-Settings)) { Fail 'steps: Settings did not open the first time' } else {
    $apps = { @((Read-Config).pinned | Where-Object { $_.kind -eq 'app' }) }; Say "steps: the first dock has $((& $apps).Count) apps"
    $offers = @((Get-Settings).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.BoundingRectangle.Height -gt 88 -and $_.Current.BoundingRectangle.Height -lt 97 -and $_.Current.Name }); Say "steps: it offers $($offers.Count): $(($offers | Select-Object -First 6 | ForEach-Object { $_.Current.Name }) -join ', ')"
    if (-not $offers.Count) { Fail 'steps: no app is offered' } else { $many = (& $apps).Count; Use-Named $offers[-1].Current.Name; Start-Sleep 1; $now = (& $apps).Count; Say "steps: $many apps, and $now after pressing one"; if ([Math]::Abs($now - $many) -ne 1) { Fail 'steps: pressing an app changed nothing' }; Save-Screen 'steps-apps-one' }
    Use-Named $t['start.go'].Replace('{n}', "$((& $apps).Count)"); Start-Sleep 1; Save-Screen 'steps-look'; Use-Named $t['styles.air']; Start-Sleep 1; Save-Screen 'steps-look-air'; if ((Read-Config).iconSize -ne 56) { Fail 'steps: the look was not put on' }
    Use-Named $t['start.next']; Start-Sleep 1; Save-Screen 'steps-ready'; Use-Named $t['start.end']; Start-Sleep 2; Save-Screen 'steps-home'
  }
  Stop-Settings 'prefs-first'
  $script:keeps = @{ autoHideMode = 'smart'; iconSize = 48; language = 'es'; appTiles = $false }; Start-Settings 'prefs-tells' 'dark' 'dock'; Start-Sleep 3
  foreach ($way in 'free', 'window', 'full') { Use-Named $t["happens.$way"]; Save-Screen "tells-dock-$way" }
  Use-Named $t['notch.section']; Save-Screen 'tells-notch'; Turn-Wheel 5; foreach ($one in 'beh.liveBattery', 'beh.liveVolume', 'notices.devices', 'beh.liveCapture') { Use-Named $t[$one]; Start-Sleep -Milliseconds 300; Save-Screen "tells-$($one.Split('.')[1])-off"; Use-Named $t[$one]; Start-Sleep -Milliseconds 300; Save-Screen "tells-$($one.Split('.')[1])" }
  Use-Named $t['tab.appearance']; Use-Named $t['styles.air']; Start-Sleep 4; if ((Read-Config).iconSize -ne 56) { Fail 'tells: the look was not put on' }
  Use-Named $t['overhaul.home']; Start-Sleep 3; Save-Screen 'tells-home'; Use-Named $t['activity.title']; Start-Sleep 2; Save-Screen 'tells-activity'; Use-Named $t['activity.back']; Start-Sleep 5; $size = (Read-Config).iconSize; Say "tells: icons of $size after going back (48 is right)"; if ($size -ne 48) { Fail 'tells: it did not go back' }; Save-Screen 'tells-back'
  Use-Named $t['tab.profiles']; Start-Sleep 2; Use-Named $t['prof.idea.work']; Start-Sleep 3; Use-Named $t['prof.idea.play']; Start-Sleep 3; Save-Screen 'tells-profiles'; Turn-Wheel 6; Use-Named $t['autoProf.toggle']; Start-Sleep 1; Save-Screen 'tells-rules'
  $window = Get-Settings; $null = [Booki.Win]::PostMessageW([IntPtr]$window.Current.NativeWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2
  $right = { param($At, [string]$Label) if (-not $At) { Fail "tells: nothing to press for $Label"; return }; $null = [Booki.Win]::SetCursorPos($At[0], $At[1]); Start-Sleep -Milliseconds 300; [Booki.Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900; Save-Screen "tells-$Label" }
  $open = Start-Process notepad -PassThru; Start-Sleep 3; & $right (Find-On 'BookiHands' 'Notepad*') 'menu-app'; $null = Push-At (Find-On 'BookiPanel' $t['m.moreOf']); Start-Sleep 1; Save-Screen 'tells-menu-more'; if (-not (Find-On 'BookiPanel' $t['m.remove'])) { Fail 'tells: the rest of the menu is not there' }
  $null = Push-At (Find-On 'BookiPanel' $t['m.dockMenu']); Start-Sleep 1; $null = Push-At (Find-On 'BookiPanel' $t['prof.title']); Start-Sleep 2; Save-Screen 'tells-menu-profiles'; Send-Keys '{ESC}'; Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
  $script:keeps = $null; Stop-Settings 'prefs-tells'
}
# What is not used is not there, and a menu is as it is wanted.
function Test-Own {
  $t = $names['es']['text']; $script:keeps = @{ autoHideMode = 'off'; iconSize = 48; language = 'es'; lastProfile = 'Trabajo' }; Start-Settings 'prefs-own' 'dark' 'parts'; Save-Screen 'own-parts'
  if (-not (Find-Named $t['tab.profiles'])) { Fail 'own: Profiles was not in the list' }; Use-Named $t['tab.profiles']; Start-Sleep 1; Save-Screen 'own-parts-profiles'; if ((Read-Config).parts.profiles -ne $false) { Fail 'own: Profiles was not turned off' }
  Use-Named $t['tab.dock']; Save-Screen 'own-list'; if (Find-Once $t['tab.profiles']) { Fail 'own: Profiles is still in the list' }
  $window = Get-Settings; $null = [Booki.Win]::PostMessageW([IntPtr]$window.Current.NativeWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2
  $right = { param($At, [string]$Label) if (-not $At) { Fail "own: nothing to press for $Label"; return }; $null = [Booki.Win]::SetCursorPos($At[0], $At[1]); Start-Sleep -Milliseconds 300; [Booki.Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900; Save-Screen "own-$Label" }
  & $right (Find-On 'BookiHands' 'Paint*') 'menu'; if (Find-On 'BookiPanel' $t['m.remove']) { Fail 'own: what is a step away is in sight' }; $null = Push-At (Find-On 'BookiPanel' $t['m.moreOf']); Start-Sleep 1; Save-Screen 'own-menu-more'; $null = Push-At (Find-On 'BookiPanel' $t['menus.edit']); Start-Sleep 4; Save-Screen 'own-menus'
  if (-not (Get-Settings)) { Fail 'own: the menu does not lead to where it is changed' } else {
    foreach ($do in @($t['m.remove'], $t['menus.front']), @($t['m.runAsAdmin'], $t['menus.off'])) {
      $rows = (Get-Settings).FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::HelpTextProperty, $do[0])); $one = $rows | Where-Object { $_.Current.Name -eq $do[1] } | Select-Object -First 1
      if ($one) { $one.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep 1 } else { Fail "own: there is no '$($do[1])' for '$($do[0])'" }
    }
    Save-Screen 'own-menus-changed'; Say "own: the menu of apps is kept as $((Read-Config).menus.app | ConvertTo-Json -Compress)"
    $window = Get-Settings; $null = [Booki.Win]::PostMessageW([IntPtr]$window.Current.NativeWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2
    & $right (Find-On 'BookiHands' 'Paint*') 'menu-changed'; if (-not (Find-On 'BookiPanel' $t['m.remove'])) { Fail 'own: what was put in sight is not there' }; $null = Push-At (Find-On 'BookiPanel' $t['menus.moreShort']); Start-Sleep 1; Save-Screen 'own-menu-changed-more'; if (Find-On 'BookiPanel' $t['m.runAsAdmin']) { Fail 'own: what was taken out is still there' }; Send-Keys '{ESC}'
  }
  $script:keeps = $null; Stop-Settings 'prefs-own'
}
# The widgets in their shapes, and the gallery where they are chosen.
function Test-Shapes([bool]$Dew = $false) {
  $t = $names['es']['text']; $today = Get-Date -Format 'yyyy-MM-dd'; $env:BOOKI_LOUD = '40'
  $env:BOOKI_SAMPLE = @{ media = @{ title = 'Una tarde junto al mar'; artist = 'Costa Norte'; art_id = 'sample'; playing = $true; position_ms = 60000; duration_ms = 200000 }; volume = @(40, $false); battery = @(80, $false)
    devices = @(@{ name = 'Cascos'; level = 80; kind = 'headset' }, @{ name = 'Raton'; level = 45; kind = 'mouse' }, @{ name = 'Teclado'; level = 14; kind = 'keyboard' }) } | ConvertTo-Json -Depth 6 -Compress
  $env:BOOKI_COVER = (Resolve-Path (Join-Path $PSScriptRoot '../tools/presentation/grounds/day.png')).Path
  $one = { param($id, $widget, $form, $span, $more = @{}) $style = @{ form = $form } + $more; if ($span) { $style.span = $span }; @{ id = $id; kind = 'widget'; widget = $widget; style = $style } }
  $some = @{ minutes = 25; remaining = 930 }; $tasks = @{ tasks = @(@{ id = '1'; text = 'Llamar a Ana'; remind = @{ at = '23:30'; date = $today; days = @() } }, @{ id = '2'; text = 'Cena con Leo'; remind = @{ at = '23:50'; date = $today; days = @() } }, @{ id = '3'; text = 'Comprar pan' }); minutes = 25; remaining = 930 }
  $place = @{ city = 'Madrid'; latitude = 40.4165; longitude = -3.70256 }
  $rows = [ordered]@{
    'clock' = @((& $one 'a' 'clock' 'hands' 1), (& $one 'b' 'clock' 'night' 1), (& $one 'c' 'clock' 'time' 2), (& $one 'd' 'clock' 'date' 2), (& $one 'e' 'clock' 'leaf' 1), (& $one 'f' 'clock' 'week' 3))
    'day' = @((& $one 'a' 'clock' 'next' 3), (& $one 'b' 'clock' 'three' 3), (& $one 'c' 'focus' 'go' 2 $tasks), (& $one 'd' 'focus' 'hoop' 1 $some), (& $one 'e' 'focus' 'edge' 2 $some))
    'song' = @((& $one 'a' 'media' 'cover' 1), (& $one 's' 'media' 'song' 3), (& $one 'b' 'media' 'buttons' 3), (& $one 'c' 'media' 'track' 3), (& $one 'd' 'volume' 'level' 1), (& $one 'e' 'volume' 'bar' 2))
    'pc' = @((& $one 'a' 'system' 'hoops' 0), (& $one 'b' 'system' 'graph' 2), (& $one 'c' 'devices' 'hoops' 3), (& $one 'd' 'devices' 'name' 2), (& $one 'e' 'battery' 'level' 1), (& $one 'f' 'battery' 'hoop' 1))
    'sky' = @((& $one 'a' 'weather' 'small' 1 $place), (& $one 'b' 'weather' 'now' 2 $place), (& $one 'c' 'weather' 'more' 3 $place), (& $one 'd' 'weather' 'hours' 3 $place), (& $one 'e' 'clock' 'sky' 3))
    'rest' = @((& $one 'a' 'notes' 'text' 3 @{ note = "Compra`nPan, leche y cafe" }), (& $one 'b' 'notes' 'sheet' 1 @{ note = 'x' }), (& $one 'c' 'wifi' 'name' 2), (& $one 'd' 'bluetooth' 'icon' 1), (& $one 'e' 'clipboard' 'text' 3), (& $one 'f' 'winsettings' 'icon' 1)) }
  foreach ($row in $(if ($Dew) { @() } else { $rows.Keys })) { foreach ($tone in $(if ($row -in 'clock', 'song') { 'dark', 'light' } else { 'dark' })) {
    $script:keeps = @{ pinned = $rows[$row]; autoHideMode = 'off'; iconSize = 56; language = 'es'; theme = $tone }; Start-Settings "prefs-shapes-$row-$tone" $tone '' $true; Start-Sleep 7; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 500; Save-Screen "shapes-$row-$tone"; if ($row -eq 'song') { $songs = @(foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiHands'))) { foreach ($tile in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) { if ($tile.Current.Name -like 'Multimedia*') { $tile.Current.BoundingRectangle } } }); if ($songs.Count -gt 1) { $null = [Booki.Win]::SetCursorPos([int]($songs[1].X + 28), [int]($songs[1].Y + 28)); Start-Sleep -Milliseconds 900; Save-Screen "shapes-song-near-$tone" } }; if ($row -in 'sky', 'day') { $null = Push-At (Find-On 'BookiHands' $(if ($row -eq 'sky') { "$($t['w.weather'])*" } else { "$($t['w.clock'])*" })); Start-Sleep 3; Save-Screen "shapes-$row-panel" }; Stop-Settings "prefs-shapes-$row-$tone" } }
  # The dew: the bar, what opens and its page, by night and by day. There is no graphics card to blur with: Booki is told what is behind.
  Add-Type -Namespace Booki -Name Ground -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint what, uint a, string file, uint how);' -ErrorAction SilentlyContinue
  $walls = @(Get-ChildItem 'C:/Windows/Web/Wallpaper' -Recurse -Filter *.jpg | Sort-Object FullName); Say "walls: $(($walls | ForEach-Object { $_.FullName.Substring(25) }) -join ', ')"
  $was = (Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper; $grounds = @($was) + @($walls | Where-Object { $_.DirectoryName -match 'Theme' } | Select-Object -First 3 | ForEach-Object FullName); $at = 0
  foreach ($ground in $grounds) { if (-not $ground -or -not (Test-Path $ground)) { continue }; $at++
    $null = [Booki.Ground]::SystemParametersInfoW(20, 0, $ground, 3); $env:BOOKI_BEHIND = $ground; Start-Sleep 2
    foreach ($tone in 'dark', 'light') {
      $script:keeps = @{ pinned = @($rows['song'] | Select-Object -Skip 1 -First 2) + @($rows['clock'] | Select-Object -First 1) + @($rows['pc'] | Select-Object -Skip 2 -First 1) + @(@{ id = 'timer'; kind = 'widget'; widget = 'focus'; style = $some }); autoHideMode = 'off'; iconSize = 56; language = 'es'; theme = $tone; surfaceStyle = 'dew'; colorSource = 'wallpaper'; springs = $true; materialStrength = 60; cornerRadius = 18 }
      Start-Settings "prefs-dew-$at-$tone" $tone '' $true; Start-Sleep 8; $null = Push-At (Find-On 'BookiHands' 'Enfoque*' ); Start-Sleep 2; Save-Screen "dew-$at-$tone"; Send-Keys '{ESC}'; Stop-Settings "prefs-dew-$at-$tone"
    }
    if ($at -eq 1) { Start-Settings 'prefs-dew-page' 'dark' 'appearance' $true; Start-Sleep 6; Save-Screen 'dew-page'; Stop-Settings 'prefs-dew-page' }
  }
  $null = [Booki.Ground]::SystemParametersInfoW(20, 0, $was, 3); $env:BOOKI_BEHIND = $null; if ($Dew) { Remove-Item Env:BOOKI_SAMPLE, Env:BOOKI_LOUD; $script:keeps = $null; return }
  $script:keeps = @{ autoHideMode = 'off'; iconSize = 56; language = 'es' }; $script:more = @((& $one 'song' 'media' 'song' 3), (& $one 'loud' 'volume' 'level' 1)); Start-Settings 'prefs-gallery' 'dark' '' $true; Start-Sleep 8
  $style = { param($id) ((Read-Config).pinned | Where-Object id -eq $id).style }
  $clock = Find-On 'BookiHands' "$($t['w.clock'])*"; $null = [Booki.Win]::SetCursorPos($clock[0], $clock[1]); Start-Sleep -Milliseconds 300; [Booki.Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900; Save-Screen 'gallery-menu'
  if (-not (Push-At (Find-On 'BookiPanel' $t['gallery.change']))) { Fail 'gallery: the menu of a widget does not lead to it' }; Start-Sleep 1; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 400; Save-Screen 'gallery-clock'
  $null = Push-At (Find-On 'BookiPanel' $t['form.hands']); Start-Sleep 1; Save-Screen 'gallery-hands'; $now = & $style 'clock'; Say "gallery: the clock is '$($now.form)' of $($now.span)"; if ($now.form -ne 'hands' -or $now.span -ne 1) { Fail 'gallery: the clock was not changed' }
  foreach ($theme in 'day.title', 'w.weather', 'w.media', 'w.system', 'w.devices', 'w.notes', 'gallery.others') { if (-not (Push-At (Find-On 'BookiPanel' $t[$theme]))) { Fail "gallery: there is no '$($t[$theme])'" }; Start-Sleep -Milliseconds 700; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 300; Save-Screen "gallery-$($theme.Split('.')[1])" }
  # One of the dock is pressed: it is the one that is changed, and the gallery stays.
  $null = Push-At (Find-On 'BookiHands' 'Volumen*'); Start-Sleep 1; Save-Screen 'gallery-picks'; if (-not (Find-On 'BookiPanel' $t['form.bar'])) { Fail 'gallery: pressing a widget of the dock did not lead to its shapes' }; $null = Push-At (Find-On 'BookiPanel' $t['form.bar']); Start-Sleep 1; if ((& $style 'loud').form -ne 'bar') { Fail 'gallery: the volume was not changed' }
  # Its red button takes it off, with a way back; and another one is added.
  $many = @((Read-Config).pinned).Count; foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiHands'))) { foreach ($tile in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) { if ($tile.Current.Name -like 'Volumen*') { $box = $tile.Current.BoundingRectangle } } }
  $null = Push-At @([int]($box.Right - 6), [int]($box.Y + 6)); Start-Sleep 1; Save-Screen 'gallery-gone'; $left = @((Read-Config).pinned).Count; Say "gallery: $many things, and $left after its red button"; if ($left -ne $many - 1) { Fail 'gallery: its red button did not take it off' }
  if (-not (Find-On 'BookiPanel' $t['w.clock'])) { Fail 'gallery: it went away when one was taken off' }; $null = Push-At (Find-On 'BookiPanel' $t['w.clock']); Start-Sleep -Milliseconds 700; $null = Push-At (Find-On 'BookiPanel' $t['gallery.another']); Start-Sleep -Milliseconds 600; $null = Push-At (Find-On 'BookiPanel' $t['form.night']); Start-Sleep 1; Save-Screen 'gallery-added'; $clocks = @((Read-Config).pinned | Where-Object widget -eq 'clock').Count; if ($clocks -ne 2) { Fail "gallery: there are $clocks clocks" }
  Send-Keys '{ESC}'; Start-Sleep -Milliseconds 700; Save-Screen 'gallery-shut'; if (Find-On 'BookiPanel' $t['form.night']) { Fail 'gallery: Escape does not shut it' }
  # Without the gallery a widget opens its panel, as always.
  $null = Push-At (Find-On 'BookiHands' 'Enfoque*'); Start-Sleep 1; Save-Screen 'gallery-after'; if (-not (Find-On 'BookiPanel' '*')) { Fail 'gallery: a widget does not open after it' }
  # The button of the timer is always in sight: pressed, it begins and opens nothing.
  Send-Keys '{ESC}'; Start-Sleep -Milliseconds 700; $box = $null; foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiHands'))) { foreach ($tile in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) { if ($tile.Current.Name -like 'Enfoque*') { $box = $tile.Current.BoundingRectangle } } }
  $null = Push-At @([int]($box.Right - 27), [int]($box.Y + $box.Height / 2)); Start-Sleep 2; Save-Screen 'gallery-timer'; $timer = @((Read-Config).pinned | Where-Object widget -eq 'focus')[0].style; Say "gallery: the timer ends at '$($timer.endsAt)'"; if (-not $timer.endsAt) { Fail 'gallery: the button of the timer did not begin it' }; if (Find-On 'BookiPanel' '*') { Fail 'gallery: the button of the timer opened its panel' }
  Remove-Item Env:BOOKI_SAMPLE, Env:BOOKI_LOUD; $script:more = @(); $script:keeps = $null; Stop-Settings 'prefs-gallery'
}
# What the notch and what is open say: each thing the notch shows, one message, one with a button and several that wait.
function Test-Says {
  $file = Join-Path $env:TEMP 'booki-says.txt'; '' | Set-Content $file; $env:BOOKI_SAYS = $file; $env:BOOKI_DND = 'off'
  $said = { param([string]$What) $What | Set-Content $file -Encoding utf8NoBOM }
  # Dock hidden: it is the notch. What is painted there is as high whatever it says.
  foreach ($shape in 'floating', 'attached', 'smart') {
    $tone = $(if ($shape -eq 'attached') { 'light' } else { 'dark' })
    $script:keeps = @{ autoHideMode = 'edge'; notchMode = $shape; language = 'es'; theme = $tone }; Start-Settings "prefs-says-$shape" $tone '' $true; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep 9; Save-Screen "says-$shape-0"
    $all = if ($shape -eq 'floating') { 'volume|62', 'muted|0', 'charging|80', 'battery|9', 'mic|Discord', 'camera|Zoom', 'timer|1125', 'download|46', 'failed|0', 'song|Clair de lune', 'done|0', 'tray|3' } else { 'volume|62', 'timer|1125', 'song|Clair de lune' }
    foreach ($one in $all) { & $said $one; Start-Sleep -Milliseconds 900; Save-Screen "says-$shape-$(($one -split '\|')[0])" }
    & $said 'note|headphones|Auriculares|15%'; Start-Sleep -Milliseconds 1100; Save-Screen "says-$shape-short"
    & $said "note|download|Trabajo final.docx|Descarga lista|Abrir`nnote|timer|Enfoque terminado|Es un buen momento para un descanso|Descansar|yours`nnote|bell|Llamar a Ana|17:30|Hecho|yours"; Start-Sleep -Milliseconds 5200; Save-Screen "says-$shape-several"
    $boxes = { foreach ($name in 'Trabajo final*', 'Enfoque terminado*', 'Llamar a Ana*') { $at = Find-On 'BookiPanel' $name; if ($at) { return @($name, $at[0], $at[1]) } } }
    $first = & $boxes; $next = Find-On 'BookiPanel' 'Siguiente mensaje*'; if (-not $first -or -not $next) { Fail "says ${shape}: the notch does not say it, or has no next one ($first, $next)" } else {
      $null = Push-At $next; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 900; Save-Screen "says-$shape-next"; $second = & $boxes
      Say "says ${shape}: first '$($first[0])', and then '$($second[0])', $([Math]::Abs($second[2] - $first[2])) px higher or lower (0 is right)"; if ($second[0] -eq $first[0] -or [Math]::Abs($second[2] - $first[2]) -gt 1) { Fail "says ${shape}: the next one is not the next one, or not as high" } }
    # Answered one by one, the notch is itself again.
    foreach ($n in 1..4) { foreach ($does in 'Abrir', 'Descansar', 'Hecho') { if (Push-At (Find-On 'BookiPanel' $does)) { Start-Sleep -Milliseconds 700 } } }; $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 1500; Save-Screen "says-$shape-end"; if (& $boxes) { Fail "says ${shape}: it is still said after its answer" }
    Stop-Settings "prefs-says-$shape"
  }
  # The dock out: beside it, and a part of the panel of a widget or of the launcher.
  $script:keeps = @{ autoHideMode = 'off'; iconSize = 56; language = 'es' }; & $said ''; Start-Settings 'prefs-says-dock' 'dark' '' $true; Start-Sleep 9
  & $said 'note|bell|Llamar a Ana|17:30|Hecho|yours'; Start-Sleep -Milliseconds 1200; Save-Screen 'says-dock'
  $null = Push-At (Find-On 'BookiHands' 'Enfoque*'); $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 1200; Save-Screen 'says-widget'; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 900; Save-Screen 'says-widget-shut'
  $note = Find-On 'BookiPanel' 'Llamar a Ana*'; $dock = Find-On 'BookiHands' 'Enfoque*'; if (-not $note -or $dock[1] - $note[1] -gt 150) { Fail 'says: it did not come down to the dock' }
  $env:BOOKI_SAYS = $null; $script:keeps = $null; Stop-Settings 'prefs-says-dock'
}
# A code that arrives, the bars with what sounds, and a calendar by its link.
function Test-Ideas {
  $file = Join-Path $env:TEMP 'booki-ideas.txt'; '' | Set-Content $file; $env:BOOKI_SAYS = $file; $env:BOOKI_DND = 'off'; $env:BOOKI_BEAT = '1'
  $env:BOOKI_SAMPLE = @{ media = @{ title = 'Una tarde junto al mar'; artist = 'Costa Norte'; art_id = 'sample'; playing = $true; position_ms = 60000; duration_ms = 200000 } } | ConvertTo-Json -Depth 5 -Compress
  $env:BOOKI_COVER = (Resolve-Path (Join-Path $PSScriptRoot '../tools/presentation/grounds/day.png')).Path
  $aside = { $null = [Booki.Win]::SetCursorPos(30, 60); Start-Sleep -Milliseconds 500 }
  # The calendar somebody shares, as theirs would answer.
  $day = Get-Date; $on = { param($days, $clock) $day.AddDays($days).ToString('yyyyMMdd') + $clock }; $secret = 'privado-7f3a9c'
  $soon = $day.AddMinutes(20).ToUniversalTime(); $from = $day.AddMinutes(-10).ToUniversalTime()
  $event = { param($id, $lines) @('BEGIN:VEVENT', "UID:$id") + $lines + 'END:VEVENT' }
  $lines = @('BEGIN:VCALENDAR', 'VERSION:2.0', 'X-WR-CALNAME:Universidad') + (& $event 'a' @("DTSTART:$($from.ToString('yyyyMMddTHHmm00Z'))", "DTEND:$($from.AddMinutes(60).ToString('yyyyMMddTHHmm00Z'))", 'SUMMARY:Clase de diseño', 'LOCATION:Aula 3')) +
    (& $event 'b' @("DTSTART:$($soon.ToString('yyyyMMddTHHmm00Z'))", 'DURATION:PT45M', 'SUMMARY:Tutoría con Ana')) + (& $event 'c' @("DTSTART;VALUE=DATE:$(& $on 0 '')", "DTEND;VALUE=DATE:$(& $on 1 '')", 'SUMMARY:Cumpleaños de Leo')) +
    (& $event 'd' @("DTSTART:$(& $on -28 'T090000')", 'DURATION:PT1H', 'RRULE:FREQ=DAILY', 'SUMMARY:Gimnasio cada mañana')) + 'END:VCALENDAR'
  $served = Join-Path $env:TEMP 'ideas.ics'; ($lines -join "`r`n") + "`r`n" | Set-Content $served -Encoding utf8NoBOM -NoNewline
  $server = Start-Job -ArgumentList $served { param($file) $on = [System.Net.HttpListener]::new(); $on.Prefixes.Add('http://127.0.0.1:8127/'); $on.Start(); while ($true) { $one = $on.GetContext(); $path = $one.Request.Url.AbsolutePath; if ($path -like '*.ics') { $bytes = [IO.File]::ReadAllBytes($file) } elseif ($path -like '*page*') { $bytes = [Text.Encoding]::UTF8.GetBytes('<html></html>') } else { $one.Response.StatusCode = 404; $bytes = @() }; if ($bytes.Count) { $one.Response.OutputStream.Write($bytes, 0, $bytes.Count) }; $one.Response.Close() } }
  $script:more = @(@{ id = 'copied'; kind = 'widget'; widget = 'clipboard' }, @{ id = 'song'; kind = 'widget'; widget = 'media'; style = @{ form = 'song'; span = 3 } })
  $script:keeps = @{ autoHideMode = 'off'; iconSize = 56; language = 'es' }; Start-Settings 'prefs-ideas' 'dark' '' $true; Start-Sleep 9
  # The bars.
  & $aside; foreach ($n in 1..4) { Save-Screen "ideas-beat-$n"; Start-Sleep -Milliseconds 260 }
  # A code: said, copied, and out of the lists of what was copied.
  'code|Mi banco|Tu código de verificación es 482 913. No lo compartas.' | Set-Content $file -Encoding utf8NoBOM; Start-Sleep -Milliseconds 1300; Save-Screen 'ideas-code'
  Set-Clipboard 'otra cosa'; Start-Sleep -Milliseconds 700; if (-not (Push-At (Find-On 'BookiPanel' 'Copiar*'))) { Fail 'ideas: the code has no button to copy it' }; Start-Sleep -Milliseconds 900; $got = Get-Clipboard -Raw; Say "ideas: copied '$got' (482913 is right)"; if ($got.Trim() -ne '482913') { Fail 'ideas: the code was not copied' }; & $aside; Save-Screen 'ideas-code-copied'
  'code|Tienda|Tu pedido 482913 sale hoy' | Set-Content $file -Encoding utf8NoBOM; Start-Sleep -Milliseconds 1000; if (Find-On 'BookiPanel' 'Copiar*') { Fail 'ideas: the number of an order was taken for a code' }
  $null = Push-At (Find-On 'BookiHands' 'Portapapeles*'); Start-Sleep 1; & $aside; Save-Screen 'ideas-clips'; if (Find-On 'BookiPanel' '*482913*') { Fail 'ideas: the code was kept in the list' }; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 600
  # The calendar: from the day to where it is given, a wrong one, and the good one.
  $null = Push-At (Find-On 'BookiHands' 'Reloj*'); Start-Sleep 1; & $aside; Save-Screen 'ideas-day-bare'; if (-not (Push-At (Find-On 'BookiPanel' 'Ver aquí tu calendario'))) { Fail 'ideas: the day does not lead to the calendar' }; Start-Sleep 3; Save-Window 'ideas-calendar-place'; Send-Keys 'x'; Start-Sleep -Milliseconds 500; Save-Window 'ideas-calendar-writes'; Send-Keys '{BACKSPACE}'
  $gives = { param([string]$Link, [string]$Label) if ($Label -ne 'wrong') { Use-Named 'Pega su enlace privado (.ics)' }; Set-Clipboard $Link; Send-Keys '^v'; Start-Sleep -Milliseconds 400; Save-Window "ideas-calendar-$Label-0"; Send-Keys '{ENTER}'; Start-Sleep 2; Save-Window "ideas-calendar-$Label" }
  & $gives 'hola' 'wrong'; if (-not (Find-Named 'Quitar este calendario')) { Say 'ideas: what is not a link was not taken (right)' } else { Fail 'ideas: what is not a link was taken' }
  & $gives 'http://127.0.0.1:8127/page' 'page'; & $gives "http://127.0.0.1:8127/$secret/basic.ics" 'good'
  if (-not (Find-Named 'Quitar este calendario')) { Fail 'ideas: the calendar was not taken' }; $left = Get-Clipboard -Raw; if ($left -match $secret) { Fail 'ideas: its link stays in the clipboard' }
  $kept = @(Get-ChildItem $data -Recurse -File | Where-Object { $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($_.FullName)); $text.Contains($secret) }); Say "ideas: files where its link can be read: $($kept.Count) (0 is right)"; if ($kept.Count) { Fail "ideas: its link can be read in $($kept.Name -join ', ')" }; if (-not (Test-Path (Join-Path $data 'calendars.json'))) { Fail 'ideas: the calendar was not kept' }
  $window = Get-Settings; if ($window) { $null = [Booki.Win]::SetForegroundWindow([IntPtr]$window.Current.NativeWindowHandle); Send-Keys '%{F4}'; Start-Sleep 1 }
  $null = Push-At (Find-On 'BookiHands' 'Reloj*'); Start-Sleep 1; & $aside; Save-Screen 'ideas-day'; $tops = @([System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiPanel')) | ForEach-Object { $_.Current.BoundingRectangle } | Where-Object { $_.Height -gt 300 } | ForEach-Object { [int]$_.Y }); Say "ideas: the day begins at $($tops -join ', ')"; if ($tops | Where-Object { $_ -lt 0 }) { Fail 'ideas: the day does not fit over the dock' }; foreach ($name in 'Clase de diseño', 'Tutoría con Ana', 'Cumpleaños de Leo', 'Gimnasio cada mañana', 'Ahora · hasta las *Aula 3') { if (-not (Find-On 'BookiPanel' $name)) { Fail "ideas: the day has not '$name'" } }; Send-Keys '{ESC}'
  Stop-Job $server; Remove-Job $server -Force; Remove-Item Env:BOOKI_SAYS, Env:BOOKI_DND, Env:BOOKI_BEAT, Env:BOOKI_SAMPLE, Env:BOOKI_COVER; $script:more = @(); $script:keeps = $null; Stop-Settings 'prefs-ideas'
}
# The files of a folder that is open: copied, pasted, called something else, taken to the desktop and thrown away.
function Test-Files {
  $home2 = Join-Path $env:TEMP 'booki-files'; Remove-Item $home2 -Recurse -Force -ErrorAction SilentlyContinue; $null = New-Item -ItemType Directory "$home2/Facturas"; 'uno' | Set-Content "$home2/Lista.txt"; 'dos' | Set-Content "$home2/Horario.txt"; 'tres' | Set-Content "$home2/Viejo.txt"
  $table = [Environment]::GetFolderPath('Desktop'); Remove-Item "$table/Horario.txt" -ErrorAction SilentlyContinue
  $script:more = @(@{ id = 'mine'; kind = 'folder'; name = 'Mis cosas'; path = $home2.Replace('\', '/') }); $script:keeps = @{ autoHideMode = 'off'; iconSize = 56; language = 'es' }; Start-Settings 'prefs-files' 'dark' '' $true; Start-Sleep 9
  $right = { param($At, [string]$Label) if (-not $At) { Fail "files: nothing to press for $Label"; return }; $null = [Booki.Win]::SetCursorPos($At[0], $At[1]); Start-Sleep -Milliseconds 200; [Booki.Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [Booki.Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700; Save-Screen "files-$Label" }
  $picks = { param([string]$Row) if (-not (Push-At (Find-On 'BookiPanel' $Row))) { Fail "files: the menu has no '$Row'" }; Start-Sleep -Milliseconds 1100 }
  $has = { param([string]$Path, [bool]$There, [string]$What) $from = Get-Date; while ((Test-Path "$home2/$Path") -ne $There -and ((Get-Date) - $from).TotalSeconds -lt 5) { Start-Sleep -Milliseconds 100 }; if ((Test-Path "$home2/$Path") -ne $There) { Fail "files: $What" } else { Say "files: $What, right, after $([int]((Get-Date) - $from).TotalMilliseconds) ms more" } }
  if (-not (Push-At (Find-On 'BookiHands' 'Mis cosas*'))) { Fail 'files: the folder is not on the dock' }; Start-Sleep 1
  & $right (Find-On 'BookiPanel' 'Lista*') 'menu'; & $picks 'Copiar'
  $folder = Find-On 'BookiPanel' 'Facturas*'; & $right $folder 'menu-folder'; & $picks 'Pegar dentro'; & $has 'Facturas/Lista.txt' $true 'the copy is inside'; & $has 'Lista.txt' $true 'the first one stays'
  # Nothing is under the pointer in the title: the menu is of the folder.
  $one = Find-On 'BookiPanel' 'Facturas*'; if (-not $one) { Fail 'files: the folder closed by itself after pasting'; $null = Push-At (Find-On 'BookiHands' 'Mis cosas*'); Start-Sleep 1; $one = Find-On 'BookiPanel' 'Facturas*' }; $title = @(($one[0] + 40), ($one[1] - 105)); & $right $title 'menu-place'; & $picks 'Pegar'; if (@(Get-ChildItem $home2 -Filter 'Lista*').Count -ne 2) { Fail 'files: pasted where it was, there are not two' }
  $one = Find-On 'BookiPanel' 'Facturas*'; $title = @(($one[0] + 40), ($one[1] - 105)); & $right $title 'menu-place-2'; & $picks 'Carpeta nueva'; Save-Screen 'files-new'; Send-Keys 'Viajes{ENTER}'; Start-Sleep 1; Save-Screen 'files-called'; & $has 'Viajes' $true 'the new folder has the name that was written'
  & $right (Find-On 'BookiPanel' 'Viejo*') 'menu-old'; & $picks 'Cambiar nombre'; Send-Keys 'Lista{ENTER}'; Start-Sleep 1; Save-Screen 'files-taken'; & $has 'Viejo.txt' $true 'nothing is written over'; if ((Get-Content "$home2/Lista.txt") -ne 'uno') { Fail 'files: one was lost' }
  if (-not (Find-On 'BookiPanel' 'Viejo*')) { Fail 'files: the folder closed by itself after the name'; $null = Push-At (Find-On 'BookiHands' 'Mis cosas*'); Start-Sleep 1 }
  & $right (Find-On 'BookiPanel' 'Horario*') 'menu-time'; & $picks 'Mover al escritorio'; Start-Sleep 1; & $has 'Horario.txt' $false 'it left the folder'; if (-not (Test-Path "$table/Horario.txt")) { Fail 'files: it is not on the desktop' }; Save-Screen 'files-moved'
  & $right (Find-On 'BookiPanel' 'Viejo*') 'menu-gone'; & $picks 'A la papelera'; & $has 'Viejo.txt' $true 'it asks before'; Save-Screen 'files-asked'; $from = Find-On 'BookiPanel' 'Facturas*'; $asks = Find-On 'BookiPanel' 'Cancelar*'; if (-not $from) { Fail 'files: the question shut the folder it is of' } elseif ($asks) { Say "files: the question is $([int]($from[1] - $asks[1])) over the first row" }
  $null = Push-At $asks; Start-Sleep -Milliseconds 700; Save-Screen 'files-kept'; if (-not (Find-On 'BookiPanel' 'Viejo*')) { Fail 'files: the folder is not there after saying no' }; & $has 'Viejo.txt' $true 'saying no leaves it'; & $right (Find-On 'BookiPanel' 'Viejo*') 'menu-gone-2'; & $picks 'A la papelera'
  if (-not (Push-At (Find-On 'BookiPanel' 'Eliminar*'))) { Fail 'files: there is no question to answer' }; Start-Sleep 2; & $has 'Viejo.txt' $false 'it is in the bin'; Save-Screen 'files-end'; if (-not (Push-At (Find-On 'BookiPanel' 'Deshacer'))) { Fail 'files: what went to the bin cannot be undone' }; Start-Sleep -Milliseconds 1500; & $has 'Viejo.txt' $true 'it came back from the bin'; Save-Screen 'files-back'; if (-not (Find-On 'BookiPanel' 'Facturas*')) { Fail 'files: the folder is not there after the bin' }
  # Something is said with the folder open, and then it is shut: what is said comes down to the dock.
  & $right (Find-On 'BookiPanel' 'Facturas*') 'menu-last'; & $picks 'Cambiar nombre'; Send-Keys 'Viajes{ENTER}'; Start-Sleep -Milliseconds 700; $high = Find-On 'BookiPanel' 'Aquí ya hay uno*'; Send-Keys '{ESC}'; Start-Sleep -Milliseconds 900; Save-Screen 'files-down'; $low = Find-On 'BookiPanel' 'Aquí ya hay uno*'; $dock = Find-On 'BookiHands' 'Mis cosas*'
  if (-not $high -or -not $low) { Say "files: the message was not read (open: $([bool]$high), shut: $([bool]$low))" } else { Say "files: the message was $($dock[1] - $high[1]) over the dock with the folder open, and $($dock[1] - $low[1]) after"; if ($dock[1] - $low[1] -gt 140) { Fail 'files: a message stays up there by itself' } }
  Remove-Item "$table/Horario.txt", $home2 -Recurse -Force -ErrorAction SilentlyContinue; $script:more = @(); $script:keeps = $null; Stop-Settings 'prefs-files'
}
# The end of a widget is pulled, and it is another length.
function Test-Sizes {
  $script:keeps = @{ autoHideMode = 'off'; iconSize = 48; spacing = 8 }; Start-Settings 'prefs-sizes' 'dark' '' $true; Start-Sleep 9
  $place = { foreach ($window in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'BookiHands'))) { foreach ($one in $window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) { if ($one.Current.Name -like 'Focus*') { $one.Current.BoundingRectangle } } } }
  $span = { $pin = (Read-Config).pinned | Where-Object id -eq 'focus'; if ($pin.style.span) { [int]$pin.style.span } else { 2 } }
  $pull = { param([int]$By, $Label, [bool]$Stops) $box = @(& $place)[0]; if (-not $box) { Fail 'sizes: the widget is not on the dock'; return }; $x = [int]($box.Right - 3); $y = [int]($box.Y + $box.Height / 2)
    foreach ($n in 5..0) { $null = [Booki.Win]::SetCursorPos($x - 3 * $n, $y); Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 250; Save-Screen "$Label-end"
    [Booki.Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); foreach ($n in 1..12) { $null = [Booki.Win]::SetCursorPos($x + [int]($By * $n / 12), $y); Start-Sleep -Milliseconds 35 }; Start-Sleep -Milliseconds 350; Save-Screen "$Label-pulled"
    if ($Stops) { Send-Keys '{ESC}'; Start-Sleep -Milliseconds 300 }; [Booki.Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900 }
  & $pull 70 'sizes-more'; $more = & $span; & $pull (-130) 'sizes-less'; $less = & $span; & $pull 4 'sizes-still'; $still = & $span; Save-Screen 'sizes-still'
  Say "sizes: 2, pulled out $more (3 is right), pushed in $less (1 is right), only pressed $still (1 is right)"; if ($more -ne 3 -or $less -ne 1 -or $still -ne 1) { Fail 'sizes: a widget is not as long as it was pulled' }
  $script:keeps = $null; Stop-Settings 'prefs-sizes'
}
# With the dock that hides by itself, what she does is seen: it does not leave in the middle.
function Test-Stays {
  $answers = Join-Path $env:TEMP 'stays.txt'; $env:BOOKI_ANSWERS = $answers; $env:BOOKI_DND = 'off'
  @('{"say": "The games go together.", "dock": [{"id": "new", "name": "Games", "items": ["p2", "p3"]}]}') | Set-Content $answers -Encoding utf8NoBOM
  $script:more = @(@{ id = 'her'; kind = 'widget'; widget = 'assistant' }); $script:keeps = @{ autoHideMode = 'edge'; autoHideDelay = 500 }; Start-Settings 'prefs-stays' 'light' '' $true; Start-Sleep 3; if (-not (Find-On 'BookiHands' 'Assistant*')) { Send-Keys '^%b'; $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $null = Push-At @([int]($area.Width / 2), [int]($area.Height - 60)); Start-Sleep 1 }
  Save-Screen 'stays-0'; if (-not (Push-At (Find-On 'BookiHands' 'Assistant*'))) { Fail 'stays: she is not on the dock' }; Start-Sleep 1; Send-Keys 'my games together{ENTER}'; Start-Sleep 5; Save-Screen 'stays-asked'
  $at = Find-On 'BookiPanel' 'Apply'; if (-not (Push-At $at)) { Fail 'stays: there is nothing to apply' }
  # Away at once, and her panel shut: the dock has nothing that holds it but what is being done.
  Start-Sleep -Milliseconds 150; Send-Keys '{ESC}'; $null = [Booki.Win]::SetCursorPos(30, 300); $watch = [Diagnostics.Stopwatch]::StartNew(); $seen = @()
  foreach ($shot in 1..26) { $there = [bool](Find-On 'BookiHands' 'Explorer*'); $seen += "$([int]($watch.ElapsedMilliseconds / 100) / 10)=$(if ($there) { 'dock' } else { 'away' })"; if ($shot % 3 -eq 1) { Save-Screen "stays-$shot" }; Start-Sleep -Milliseconds 330 }
  Say "stays: $($seen -join ' ')"; Say "stays: it is $(Read-Board)"
  $first = @($seen | Where-Object { $_ -like '*away' })[0]; if ($first -and [double]($first -split '=')[0] -lt 4) { Fail "stays: it left at $first" }; if (-not $first) { Fail 'stays: it never left again' }
  $script:keeps = $null; $script:more = @(); Remove-Item Env:BOOKI_ANSWERS, Env:BOOKI_DND; Stop-Settings 'prefs-stays'
}
# An update from its beginning to its end but for putting it: an older Booki
# that finds the one that is published, with what a list tells of it.
function Test-Update {
  $list = Join-Path $env:TEMP 'booki-list.json'; $env:BOOKI_UPDATE_LIST = $list; $env:BOOKI_UPDATE_FROM = '2.3.0'; $env:BOOKI_UPDATE_SLOW = '45'
  $all = Invoke-RestMethod 'https://github.com/punkable/booki/releases/latest/download/latest.json' | ConvertTo-Json -Depth 9 | ConvertFrom-Json -AsHashtable
  $brings = Get-Content (Join-Path $PSScriptRoot '../app/src/bar/news.json') -Raw | ConvertFrom-Json -AsHashtable; $all['news'] = @{}
  foreach ($lang in $brings.Keys) { $one = @($brings[$lang] | Where-Object { $_.gains.Count })[0]; $all.news[$lang] = @{ headline = $one.headline; gains = $one.gains; sections = @($one.sections | ForEach-Object { , @($_[1], $_[2]) }) } }
  $all.platforms.'windows-x86_64'.size = [long](Invoke-WebRequest $all.platforms.'windows-x86_64'.url -Method Head).Headers.'Content-Length'[0]
  $good = $all | ConvertTo-Json -Depth 12; $version = $all.version; Set-Content $list $good -Encoding utf8NoBOM
  foreach ($lang in 'es', 'en') {
    $script:keeps = @{ language = $lang }; $words = $names[$lang]['text']; $tone = $(if ($lang -eq 'es') { 'dark' } else { 'light' })
    Start-Settings "prefs-renew-$lang" $tone 'updates'; Start-Sleep -Seconds 2; Save-Window "renew-there-$lang"
    Use-Named $words['updates.all']; Save-Window "renew-all-$lang"; Turn-Wheel 5; Save-Window "renew-all-$lang-2"; Turn-Wheel -20
    if ($lang -eq 'es') {
      Use-Named $words['updates.skip']; Save-Window 'renew-skipped'; Say "update skipped: '$((Read-Config).skippedUpdate)' ($version is right)"; if ((Read-Config).skippedUpdate -ne $version) { Fail 'update: it was not skipped' }
      Use-Named $words['updates.unskip']; if ((Read-Config).skippedUpdate) { Fail 'update: it is still skipped' }
      Use-Named $words['overhaul.home']; Save-Window 'renew-home'; Use-Named $words['updates.title']
    }
    $get = Find-Named $words['updates.get']; $get.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    foreach ($shot in 0..7) { Start-Sleep -Milliseconds 350; Save-Screen "renew-comes-$lang-$shot" }
    $ready = $null; foreach ($try in 1..60) { $ready = Find-Once $words['updates.put']; if ($ready) { break }; Start-Sleep -Milliseconds 500 }
    if (-not $ready) { Fail "update: it did not get ready ($lang)" }; Save-Window "renew-ready-$lang"
    Use-Named $words['updates.calm']; Save-Window "renew-calm-$lang"
    $copies = @(Get-ChildItem (Join-Path $data 'update-backups') -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.FullName -like '*update-backups*' }); Say "update: copies of the settings: $($copies.Name -join ', ')"; if ($copies.Name -notcontains 'config.json') { Fail 'update: the settings were not copied' }
    Stop-Settings "prefs-renew-$lang"
  }
  # Beside the page: it goes on, and it is told when it is there.
  $env:BOOKI_DND = 'off'; Start-Settings 'prefs-renew-away' 'dark' 'updates'; Start-Sleep -Seconds 2; (Find-Named $text['updates.get']).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); $null = [Booki.Win]::PostMessageW([IntPtr](Get-Settings).Current.NativeWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  foreach ($shot in 0..15) { Save-Screen "renew-away-$shot"; Start-Sleep -Milliseconds 420 }; Start-Sleep -Seconds 2; Save-Screen 'renew-away-end'; Stop-Settings 'prefs-renew-away'; Remove-Item Env:BOOKI_DND
  # Signed by another, and with nowhere to look.
  $wrong = $good | ConvertFrom-Json -AsHashtable; $other = $wrong.platforms.'windows-aarch64'.signature; $wrong.platforms.'windows-x86_64'.signature = $other; $wrong | ConvertTo-Json -Depth 12 | Set-Content $list -Encoding utf8NoBOM
  Start-Settings 'prefs-renew-wrong' 'dark' 'updates'; Start-Sleep -Seconds 2; Use-Named $text['updates.get']; Start-Sleep -Seconds 12; Save-Window 'renew-wrong'; if (Find-Once $text['updates.put']) { Fail 'update: one with another signature could be put' } else { Say 'update: one with another signature is not put' }; Stop-Settings 'prefs-renew-wrong'
  Remove-Item $list; Start-Settings 'prefs-renew-none' 'light' 'updates'; Start-Sleep -Seconds 2; Save-Window 'renew-none'; Stop-Settings 'prefs-renew-none'
  # Up to date.
  Set-Content $list $good -Encoding utf8NoBOM; $env:BOOKI_UPDATE_FROM = $version; Start-Settings 'prefs-renew-now' 'dark' 'updates'; Start-Sleep -Seconds 2; Save-Window 'renew-now'; Stop-Settings 'prefs-renew-now'
  Remove-Item Env:BOOKI_UPDATE_LIST, Env:BOOKI_UPDATE_FROM, Env:BOOKI_UPDATE_SLOW; $script:keeps = $null
}
# What is changed in Appearance is seen and told at once in the viewer.
function Test-Viewer {
  $script:keeps = @{ language = 'es' }; $words = $names['es']['text']
  Start-Settings 'prefs-viewer' 'dark' 'appearance'; Save-Window 'viewer-first'
  $changes = @(@('motion.title', 8), @('motion.title', 8), @('be.magnify', 9), @('be.bounce', 9), @('be.showLabels', 5), @('be.showIndicators', 1), @('look.tiles', 1))
  $nth = 0; foreach ($change in $changes) {
    $one = Find-Named $words[$change[0]]; if (-not $one) { Fail "viewer: there is no '$($change[0])'"; continue }
    $do = $null; if ($one.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$do)) { $do.Invoke() } elseif ($one.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$do)) { $do.Toggle() } else { Fail "viewer: '$($change[0])' cannot be used" }
    foreach ($shot in 1..$change[1]) { Start-Sleep -Milliseconds 230; Save-Window "viewer-$nth-$($change[0])-$shot" }; Start-Sleep -Milliseconds 1700; $nth++
  }
  if (-not (Find-Named $words['theme.light'])) { Fail 'viewer: no light' }; Use-Named $words['theme.light']; Save-Window 'viewer-light'; Use-Named $words['styles.candy']; Save-Window 'viewer-style'
  $size = Find-Named $words['ap.iconSize']; if ($size) { $size.SetFocus(); foreach ($step in 1..5) { Send-Keys '{RIGHT}' }; Save-Window 'viewer-bigger'; foreach ($step in 1..10) { Send-Keys '{LEFT}' }; Save-Window 'viewer-smaller' }
  Stop-Settings 'prefs-viewer'
}
# The settings go back to how they came, and come back.
function Test-System {
  $script:keeps = @{ language = 'es'; iconSize = 64 }; $words = $names['es']['text']
  Start-Settings 'prefs-system' 'light' 'system'; Save-Window 'system-1'; Turn-Wheel 7; Save-Window 'system-2'; Turn-Wheel 9; Save-Window 'system-3'
  $one = Find-Named $words['ab.resetHint']; if (-not $one) { $one = Find-Named $words['act.reset'] }; foreach ($twice in 1..2) { $one = Find-Named $words[$(if ($twice -eq 1) { 'act.reset' } else { 'ab.resetConfirm' })]; if ($one) { $one.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() } else { Fail "system: no way to reset, $twice" }; Start-Sleep -Milliseconds 900 }
  $size = (Read-Config).iconSize; Save-Window 'system-reset'; $now = $names[$(if ((Read-Config).language -eq 'es') { 'es' } else { 'en' })]['text']; Use-Named $now['act.undo']; Start-Sleep -Seconds 1; $back = (Read-Config).iconSize; Save-Window 'system-back'
  Say "system: icons of 64 were $size after the reset, and $back after it was undone"; if ($size -eq 64 -or $back -ne 64) { Fail 'system: the reset or its way back did nothing' }
  Stop-Settings 'prefs-system'
}
if ($Only -eq 'shapes') { Test-Shapes; return }
if ($Only -eq 'ideas') { Test-Mine; Test-Ideas; return }
if ($Only -eq 'dew') { Test-Shapes $true; return }
if ($Only -eq 'smart') { Test-Smart; Test-Steps; Test-Own; return }
if ($Only -eq 'says') { Test-Says; Test-Pushes; Test-Files; return }
if ($Only -eq 'renew') { Test-Slide; Test-Groups; Test-Sizes; Test-Stays; Test-Update; Test-Viewer; Test-System; $script:keeps = @{ language = 'es' }; Start-Settings 'prefs-offers' 'dark' 'apps'; Start-Sleep -Seconds 3; Save-Window 'offers'; Turn-Wheel 7; Save-Window 'offers-2'; Stop-Settings 'prefs-offers'; return }
if ($Only -eq 'strip') {
  Start-Settings 'prefs-new' 'dark' 'home'; foreach ($page in 'home', 'notch', 'activity', 'widgets', 'dock') { Open-Under $page; Use-Named $titles[$page]; Save-Window "new-$page"; Turn-Wheel 7; Save-Window "new-$page-2" }; Stop-Settings 'prefs-new'
  Test-Strip; Test-Carry; Test-Copy; Test-Modes; return
}

foreach ($tone in 'dark', 'light') {
  Start-Settings "prefs-$tone" $tone $Pages[0]
  foreach ($page in $Pages) {
    Open-Under $page; Use-Named $titles[$page]; Start-Sleep -Milliseconds 400; Save-Window "$page-$tone"
    # What does not fit is under it.
    foreach ($part in 2..4) { Turn-Wheel 7; Save-Window "$page-$tone-$part" }
  }
  Stop-Settings "prefs-$tone"
}

# Used, and what is kept of it.
Start-Settings 'prefs-used' 'dark' 'dock'
$window = Get-Settings
Say "it is called '$($window.Current.Name)' and has $($window.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition).Count) things"
Use-Named $text['be.hideInFullscreen']; Say "hideInFullscreen: $((Read-Config).hideInFullscreen) (False is right)"
Use-Named $text['beh.idle']; Say "autoHideMode: $((Read-Config).autoHideMode) (edge is right)"
Use-Named $text['dock.more']; Save-Window 'used-more'
$drop = "$($text['edge.top']) · $($text['be.notchEnd'])"
Use-Named $drop; Say "placed: $((Read-Config).edge) $((Read-Config).notchPosition) (top end is right)"
Save-Window 'used-placed'
Use-Named "$($text['edge.bottom']) · $($text['be.notchCenter'])"
Use-Named $titles['system']; Use-Named $text['ap.language']; Start-Sleep -Milliseconds 500
Save-Screen 'used-list'
Send-Keys '{DOWN}{ENTER}'; Start-Sleep -Seconds 1; Say "language: $((Read-Config).language) (es is right)"; Save-Window 'used-spanish'
Send-Keys '^k'; Send-Keys 'pantalla'; Start-Sleep -Milliseconds 500; Save-Window 'used-search'
Send-Keys '{ENTER}'; Start-Sleep -Milliseconds 900; Save-Window 'used-found'
# Inside: a pin, a widget, what is new, the terms, a profile, all in the other language too.
$es = $names['es']['text']
Use-Named $es['overhaul.appsFolders']; Use-Named $es['tab.widgets']; Use-Named $es['strip.widgetsMore']; $clock = (Get-Settings).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like "$($names['es']['text']['w.clock'])*" } | Select-Object -First 1
if ($clock) { $clock.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 700; Save-Window 'in-clock'; Turn-Wheel 5; Save-Window 'in-clock-2'; Send-Keys '{ESC}' } else { Fail 'the clock is not on its page' }
Use-Named $es['overhaul.appsFolders']; Use-Named 'Tools'; Save-Window 'in-tray'; Use-Named $es['strip.colour']; Save-Window 'in-group'; Turn-Wheel 5; Save-Window 'in-group-2'; Send-Keys '{ESC}'
Use-Named 'Notepad'; Save-Window 'in-picked'; Use-Named $es['strip.icon']; Save-Window 'in-app'; Turn-Wheel 5; Save-Window 'in-app-2'; Send-Keys '{ESC}'; Save-Window 'in-back'; Send-Keys '{ESC}'
Use-Named $es['overhaul.system']; Use-Named $es['ab.title']; Use-Named $es['ab.whatsNew']; Save-Window 'in-news'; Turn-Wheel 5; Save-Window 'in-news-2'; Send-Keys '{ESC}'
Use-Named $es['plugins.title']; Use-Named "$($es['plugins.turnOn']): HeadsetControl"; Save-Window 'in-terms'; Use-Named $es['trash.cancel']
Say "terms accepted without a yes: $([int](Read-Config).pluginTerms) (0 is right)"
Use-Named $es['tab.profiles']; $name = $es['prof.idea.work']; if (-not $name) { $name = 'Trabajo' }
Use-Named $name; Start-Sleep -Milliseconds 1200; Save-Window 'in-profile'; Say "profile in use: '$((Read-Config).lastProfile)'; kept: $(@(Get-ChildItem (Join-Path $data 'profiles') -File -ErrorAction SilentlyContinue).Name -join ', ')"
Use-Named $es['mind.page']; Save-Window 'in-basic'; if (Find-Once $es['assist.key']) { Fail 'mind: with no AI its key is asked for' }; Use-Named $es['assist.title']
$size = (Read-Config).iconSize; Use-Named $es['moods.big']; Start-Sleep -Milliseconds 900; Save-Window 'in-mood'; if ((Read-Config).iconSize -ne 64) { Fail 'mood: the larger dock was not put on' }
if (-not (Push-At (Find-On 'BookiPanel' $es['act.undo']))) { Fail 'mood: there is no way back by the dock' }; Start-Sleep -Milliseconds 900; if ((Read-Config).iconSize -ne $size) { Fail "mood: it did not go back to $size" }
# Chosen on Home, its key is asked for at once.
Use-Named $es['overhaul.home']; Save-Window 'in-home'; Use-Named $es['mind.ai']; Start-Sleep -Seconds 1; Save-Window 'in-mind'; if ((Read-Config).assistantAi -ne $true) { Fail 'mind: the AI was not chosen' }; if (-not (Find-Once $es['assist.key'])) { Fail 'mind: nobody asks for the key' }
Use-Named $es['assist.sends']; Turn-Wheel 5; Save-Window 'in-sends'
# The way back by keys, and a row that is moved with them.
Use-Named $es['tab.dock']; Use-Named $es['overhaul.system']; Send-Keys '%{LEFT}'; Save-Window 'in-went-back'
Use-Named $es['overhaul.appsFolders']; (Find-Named 'Paint').SetFocus(); Start-Sleep -Milliseconds 300; Send-Keys '%{UP}'; Start-Sleep -Seconds 1
Say "after Alt+Up on Paint: $((Read-Config).pinned.name -join ', ') (Paint before Notepad is right)"; Save-Window 'in-moved'
Use-Named $es['mind.page']
# A key that is not one: it is never shown, nor told to a screen reader.
Turn-Wheel -5; Use-Named $es['assist.key']; Send-Keys 'oc_not_a_real_one'; Start-Sleep -Milliseconds 400; Save-Window 'in-key'
$told = (Get-Settings).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name; $value = $null; if ($_.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { $value.Current.Value } }
Say "the key is told: $([bool]($told -match 'not_a_real')) (False is right)"; Send-Keys '{ESC}'
# Escape leaves the field and no more, however quick it goes up again.
foreach ($n in 1..8) { if (-not (Get-Settings)) { Fail "in-key: Escape shut all of Settings ($n)"; break }; Use-Named $es['assist.key']; Send-Keys 'oc_x{ESC}' }
Use-Named $es['tab.dock']; Send-Keys '{TAB}{TAB}{TAB}'; Save-Window 'in-keys'
# Another size, the least it can be, and closed.
$found = [IntPtr](Get-Settings).Current.NativeWindowHandle
foreach ($size in @(@(720, 600), @(300, 200), @(1500, 900))) {
  $null = [Booki.Win]::SetWindowPos($found, [IntPtr]::Zero, 40, 20, $size[0], $size[1], 0x14); Start-Sleep -Milliseconds 500
  $box = (Get-Settings).Current.BoundingRectangle; Say "asked for $($size -join 'x'): $([int]$box.Width)x$([int]$box.Height)"; Save-Window "used-$($size[0])"
}
$null = [Booki.Win]::PostMessageW($found, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep -Milliseconds 700
Say "after closing it: $(if (Get-Settings) { 'it is still there' } else { 'gone' }), Booki $(if ($running.HasExited) { 'closed' } else { 'goes on' })"
Stop-Settings 'prefs-used'
# As someone who needs a bigger text has it.
$reads = 'HKCU:\Software\Microsoft\Accessibility'; $null = New-Item -Force $reads; Set-ItemProperty $reads TextScaleFactor 150 -Type DWord
# The board of the apps, arranged by hand: between two, on one, out of a group and into it.
Start-Settings 'prefs-board' 'light' 'apps'
Move-Tile 'Windows' 'Notepad' 0.06 'between'; Expect-Board 'Explorer, Windows, Notepad, Paint, Tools*'
Move-Tile 'Paint' 'Notepad' 0.5 'group'; Expect-Board 'Explorer, Windows, *(Notepad+Paint), Tools*'
Use-Named 'Tools'; Save-Window 'board-open'
Move-Tile 'Registry Editor' 'Explorer' 0.05 'out'; Expect-Board 'Registry Editor, Explorer, *Tools(Task Manager)*'
Move-Tile 'Explorer' 'Task Manager' 0.95 'in'; Expect-Board '*Tools(Task Manager+Explorer)*'
Save-Window 'board-end'; Stop-Settings 'prefs-board'
Set-ItemProperty $reads TextScaleFactor 100 -Type DWord; Test-Strip; Set-ItemProperty $reads TextScaleFactor 150 -Type DWord
# As many as somebody may have, with long names and one that is not there; and by keyboard alone.
$programs = 'Visual Studio Code Insiders', 'Calculator', 'Snipping Tool', 'Remote Desktop Connection', 'Character Map', 'Steps Recorder', 'WordPad', 'Windows PowerShell ISE', 'Event Viewer', 'Disk Cleanup', 'Resource Monitor', 'Component Services', 'Magnifier', 'Narrator', 'On-Screen Keyboard', 'iSCSI Initiator', 'System Information', 'Print Management', 'Services', 'Terminal'
$files = 'cmd', 'calc', 'SnippingTool', 'mstsc', 'charmap', 'psr', 'write', 'powershell_ise', 'eventvwr', 'cleanmgr', 'resmon', 'dcomcnfg', 'Magnify', 'Narrator', 'osk', 'iscsicpl', 'msinfo32', 'nowhere', 'taskmgr', 'cmd'
$script:more = @(0..19 | ForEach-Object { @{ id = "m$_"; kind = 'app'; name = $programs[$_]; path = "C:/Windows/System32/$($files[$_]).exe" } }) + @(@{ id = 'line'; kind = 'separator' })
Start-Settings 'prefs-many' 'dark' 'apps'; Save-Window 'many'; Use-Named 'Tools'; Save-Window 'many-open'; Use-Named 'Tools'
$window = Get-Settings; $one = Find-Named 'Explorer'; $one.SetFocus(); Start-Sleep -Milliseconds 300
Send-Keys '{RIGHT}{DOWN}'; Save-Window 'many-keys'; $on = [System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name; Say "board, by keyboard: right and down of Explorer is '$on'"
Send-Keys '%{UP}'; Start-Sleep -Milliseconds 700; Say "board, and Alt+Up: $((Read-Board).Split(', ')[0..9] -join ', ')"
Turn-Wheel 6; Save-Window 'many-end'; $script:more = @(); Stop-Settings 'prefs-many'
Start-Settings 'prefs-big' 'light' 'home'; Save-Screen 'big-home'; foreach ($page in 'apps', 'appearance', 'dock') { Use-Named $titles[$page]; Save-Screen "big-$page" }
Stop-Settings 'prefs-big'; Remove-ItemProperty $reads TextScaleFactor
# The Assistant: what it does by itself with a dock in disorder, and what is made of a model's answers, which are written here.
$real = @{ Discord = 'charmap'; Slack = 'mstsc'; Excel = 'msinfo32'; Word = 'dxdiag'; Spotify = 'osk'; VLC = 'eventvwr' }
$mess = { @(@{ id = 'l1'; kind = 'separator' }, @{ id = 'l2'; kind = 'separator' }, @{ id = 'again'; kind = 'app'; name = 'Notepad again'; path = 'C:\Windows\System32\notepad.exe' }, @{ id = 'lost'; kind = 'app'; name = 'Lost'; path = 'C:/Windows/nowhere.exe'; keep = $false }) +
  @('Discord', 'Slack', 'Excel', 'Word', 'Spotify', 'VLC' | ForEach-Object { @{ id = $_; kind = 'app'; name = $_; path = "C:/Windows/System32/$($real[$_]).exe" } }) }
$script:more = & $mess; Start-Settings 'prefs-deeds' 'light' 'assistant'; Save-Window 'deeds'; $began = Read-Board; Say "deeds, at first: $began"
Use-Named 'Fix what is wrong'; Start-Sleep 2; Save-Window 'deeds-asks'; Expect-Board $began
Use-Named 'Apply'; Start-Sleep -Milliseconds 900; Say "deeds, fixed: $(Read-Board)"; Save-Window 'deeds-fixed'
Expect-Board 'Explorer, Notepad, Paint, Tools(Registry Editor+Task Manager), Windows, clock, focus, l1, Discord, Slack, Excel, Word, Spotify, VLC'
Use-Named 'Undo'; Start-Sleep -Milliseconds 900; Expect-Board $began
Use-Named 'Group apps by type'; Start-Sleep 2; Say "deeds, grouped: $(Read-Board)"; Save-Window 'deeds-grouped'; Expect-Board '*Messages(Discord+Slack)*Work(Excel+Word)*'
Use-Named 'Tidy my dock'; Start-Sleep 2; Say "deeds, tidy: $(Read-Board)"; Save-Window 'deeds-tidy'; $tidy = Read-Board
Use-Named 'Tidy my dock'; Start-Sleep 2; Expect-Board $tidy; Save-Window 'deeds-well'; Stop-Settings 'prefs-deeds'
$answers = Join-Path $env:TEMP 'answers.txt'; $env:BOOKI_ANSWERS = $answers
@('{"say": "I have tidied your dock for you!"}', '<think>{well}</think> {"dock": [{"name": "Talk", "items": [{"id": "p14"}, "p15"]}, "w:weather"], "settings": {"iconSize": 48}, "remove": [], "say": "Your chats are together, with the weather."}', '{"say": "Of course, it is all tidy now."}', '{"say": "Of course, it is all tidy now."}', '{"do": ["fix", "tidy"], "say": "What was broken goes, and the rest is in order."}') | Set-Content $answers -Encoding utf8NoBOM
Start-Settings 'prefs-asks' 'dark' 'assistant'; Turn-Wheel 3; Save-Window 'asks'
$asks = "Ask or say what you want to change$([char]0x2026)"
Use-Named $asks; Send-Keys 'put my chats together{ENTER}'; Start-Sleep 5; Save-Window 'asks-proposal'; Expect-Board $began
Use-Named 'Apply'; Start-Sleep -Milliseconds 900; Say "asks, applied: $(Read-Board), icons of $((Read-Config).iconSize)"; Expect-Board '*Talk(Discord+Slack)*'; if ((Read-Config).iconSize -ne 48) { Fail 'asks: the size did not change' }
Send-Keys 'make it nice{ENTER}'; Start-Sleep 6; Save-Window 'asks-nothing'
Send-Keys 'now really{ENTER}'; Start-Sleep 5; Save-Window 'asks-again'; Use-Named 'Apply'; Start-Sleep -Milliseconds 900; Say "asks, at last: $(Read-Board)"
if ((Read-Board) -like '*Lost*') { Fail 'asks: it was not mended' }
Stop-Settings 'prefs-asks'
# A conversation that does more: a reminder, a note, a timer, a look, a page, and what may come next. It is seen while it is written, and stays when the window is shut.
$long = 'I have put a reminder and a note, and a while to focus begins. The notch now shows as a small dot, out of the way until something happens. If you would like it to open by itself when the pointer comes near, that is in its page.'
@("{`"say`": `"$long`", `"acts`": [{`"act`": `"task`", `"text`": `"Call Ana`", `"at`": `"9:30`"}, {`"act`": `"note`", `"text`": `"Shopping`"}, {`"act`": `"timer`", `"minutes`": 25}], `"settings`": {`"notchMode`": `"smart`", `"accent`": `"#3a8a4d`", `"captureVisible`": false}, `"page`": `"notch`", `"remember`": [`"Prefers green`"], `"next`": [`"Make it open on hover`", `"Tidy my dock too`"]}",
  '{"say": "Paint is opening.", "acts": [{"act": "open", "id": "p3"}]}') | Set-Content $answers -Encoding utf8NoBOM
$script:more = @(); Start-Settings 'prefs-talk' 'light' 'assistant'
Save-Window 'talk-welcome'; Use-Named $asks; Send-Keys 'remind me to call Ana'; Start-Sleep -Milliseconds 500; Save-Window 'talk-listens'
Send-Keys '{ENTER}'; Start-Sleep -Milliseconds 700; Save-Window 'talk-thinks'; Start-Sleep -Milliseconds 1500; Save-Window 'talk-live'
Start-Sleep 5; Save-Window 'talk-proposal'; Use-Named 'Apply'; Start-Sleep 2; Save-Window 'talk-applied'
$now = Read-Config; $focus = ($now.pinned | Where-Object widget -eq 'focus').style; $notes = ($now.pinned | Where-Object widget -eq 'notes').style
Say "talk: task '$($focus.tasks[0].text)' at $($focus.tasks[0].remind.at), note '$($notes.notes[-1].text)', focus until $($focus.endsAt), notch $($now.notchMode), accent $($now.accent) of $($now.colorSource)"
if ($focus.tasks[0].remind.at -ne '09:30' -or $notes.notes[-1].text -ne 'Shopping' -or -not $focus.endsAt -or $now.notchMode -ne 'smart' -or $now.accent -ne '#3a8a4d' -or -not $now.captureVisible) { Fail 'talk: not all of it was done, or too much was' }
Get-Process mspaint -ErrorAction SilentlyContinue | Stop-Process -Force
Send-Keys 'open Paint{ENTER}'; Start-Sleep 6; Say "talk: Paint is open: $([bool](Get-Process mspaint -ErrorAction SilentlyContinue)) (True is right)"; Get-Process mspaint -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
Save-Window 'talk-opened'; Send-Keys 'my key is oc_sk_not0a0real0one0123456789{ENTER}'; Start-Sleep 1; Save-Window 'talk-secret'
$told = (Get-Settings).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }; if (-not ($told -like 'That looks like a key*') -or ($told -like '*oc_sk_not*')) { Fail 'talk: a key was taken for words' }
Send-Keys '^a{BACKSPACE}thanks!{ENTER}'; Start-Sleep 3; Save-Window 'talk-thanks'
$told = (Get-Settings).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }; if (-not ($told -like "You're welcome*")) { Fail 'talk: nobody said you are welcome' }
$kept = Join-Path $data 'assistant.dat'; Say "talk: what it learned is kept: $(Test-Path $kept) (True is right), and to be read by others: $((Get-Content $kept -Raw) -like '*green*') (False is right)"
Remove-Item Env:BOOKI_ANSWERS; Stop-Settings 'prefs-talk'
# Without Windows' animations she keeps still, and what she says is there at once, with nobody touching anything.
'{"say": "All of it, at once.", "acts": [{"act": "note", "text": "Still"}]}' | Set-Content $answers -Encoding utf8NoBOM; $env:BOOKI_ANSWERS = $answers
$null = [Booki.Win]::SetFlag(0x1043, 0, [IntPtr]::Zero, 3); Start-Settings 'prefs-still' 'dark' 'assistant'
Use-Named $asks; Send-Keys 'be still{ENTER}'; Start-Sleep 6; Save-Window 'still'
$told = @((Get-Settings).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name })
if ('All of it, at once.' -notin $told -or 'Apply' -notin $told) { Fail 'still: without animations the answer is not there' } else { Say 'still: the answer is there without animations' }
$null = [Booki.Win]::SetFlag(0x1043, 0, [IntPtr]1, 3); Remove-Item Env:BOOKI_ANSWERS; Stop-Settings 'prefs-still'
# The Assistant by the dock: asked there, waited for while one is somewhere else, and seen to put the dock right.
function Save-Burst([string]$Label, [int]$Many) {
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $all = @(); $watch = [Diagnostics.Stopwatch]::StartNew()
  foreach ($n in 0..($Many - 1)) { $image = [System.Drawing.Bitmap]::new($area.Width, 190); $on = [System.Drawing.Graphics]::FromImage($image); $on.CopyFromScreen(0, $area.Height - 230, 0, 0, $image.Size); $on.Dispose(); $all += $image; $rest = 45 * ($n + 1) - $watch.ElapsedMilliseconds; if ($rest -gt 0) { Start-Sleep -Milliseconds $rest } }
  foreach ($n in 0..($Many - 1)) { $all[$n].Save((Join-Path $Out ('{0}-{1:d2}.png' -f $Label, $n))); $all[$n].Dispose() }
}
$env:BOOKI_ANSWERS = $answers; $chats = '{"say": "Your chats go together, and the biggest things first.", "do": ["tidy"], "next": ["Now make it dark"]}'
@($chats, '{"say": "I am here, and I waited for you.", "onlySays": true}', '{"act": "talk"}', '{"say": "From the launcher too.", "onlySays": true}') | Set-Content $answers -Encoding utf8NoBOM
$script:more = @(@{ id = 'her'; kind = 'widget'; widget = 'assistant' }) + (& $mess); $script:keeps = @{ autoHideMode = 'off' }; Start-Settings 'prefs-helper' 'light' '' $true; Start-Sleep 10
Save-Screen 'helper-dock'; $was = Read-Board
if (Get-Settings) { Fail 'helper: Settings is open, and this is to be seen without it' }; if (-not (Push-At (Find-On 'BookiHands' 'Assistant*'))) { Fail 'helper: she is not on the dock' }
Start-Sleep 2; Save-Screen 'helper-open'; if (-not (Find-On 'BookiPanel' 'Ask or say*')) { Fail 'helper: there is nowhere to write' }; Send-Keys 'put my chats together'; Start-Sleep -Milliseconds 400; Save-Screen 'helper-listens'; Send-Keys '{ENTER}'; Start-Sleep -Milliseconds 700; Save-Screen 'helper-thinks'
Start-Sleep 5; Save-Screen 'helper-proposal'; if (-not (Push-At (Find-On 'BookiPanel' 'Apply'))) { Fail 'helper: there is nothing to apply' }
Save-Burst 'magic' 34; Start-Sleep 1; Save-Screen 'helper-done'; $now = Read-Board; Say "helper: it was $was"; Say "helper: it is $now"; if ($now -eq $was) { Fail 'helper: the dock is the same' }
$null = Push-At (Find-On 'BookiPanel' 'Ask or say*'); Send-Keys 'are you there my friend{ENTER}'; Start-Sleep -Milliseconds 300; $null = Push-At @(30, 300); Start-Sleep -Milliseconds 2600; Save-Screen 'helper-away'
if (-not (Find-On 'BookiPanel' 'I am here*')) { Fail 'helper: her answer was not waited for' }
Start-Sleep 12; if (Find-On 'BookiPanel' 'I am here*') { Fail 'helper: it did not go by itself' } else { Say 'helper: it stayed to be read, and went by itself' }
Send-Keys '^% '; Start-Sleep 2; Send-Keys 'put my games together'; Start-Sleep 1; Save-Screen 'helper-launcher'; if (Push-At (Find-On 'BookiPanel' 'put my games*')) { $since = Get-Date; while (-not (Find-On 'BookiPanel' 'From the launcher*') -and ((Get-Date) - $since).TotalSeconds -lt 15) { Start-Sleep -Milliseconds 400 }; Say "helper: from the launcher she answered in $([Math]::Round(((Get-Date) - $since).TotalSeconds, 1)) s (some 3 are of the rehearsal)"; Save-Screen 'helper-asked'; if (-not (Find-On 'BookiPanel' 'From the launcher*')) { Fail 'helper: the launcher did not ask her' } } else { Fail 'helper: the launcher does not offer her' }
$script:keeps = $null; $script:more = @(); Remove-Item Env:BOOKI_ANSWERS; Stop-Settings 'prefs-helper'
# What could go wrong with her: answers that are not one, the person changing the dock meanwhile, a dock emptied, a hand in the middle of it, and going back after all.
$hard = @('this is no answer at all', '{"say": "I am', '', '{"dock": [{"id": "nowhere", "items": ["p1", "p2", "p3"]}, {"id": "new", "name": "All", "items": ["p9999", "a777"]}, {"id": "separator"}, {"id": "separator"}], "say": "Odd, but nothing is lost.", "acts": [{"act": "note", "text": "Odd"}]}',
  '{"say": "The biggest first.", "do": ["tidy"]}', '{"say": "All of it goes.", "remove": ["p1", "p2", "p3", "p6", "p7", "p8", "p9", "p10", "p11", "p12", "p13", "p14", "p15", "p16"]}', '{"say": "Four of them open.", "acts": [{"act": "open", "id": "p2"}, {"act": "open", "id": "p3"}, {"act": "open", "id": "p2"}, {"act": "open", "id": "p3"}]}')
# Two that every Windows has, to be pinned by the person.
$own = @('hh.exe', 'HelpPane.exe', 'splwow64.exe', 'winhlp32.exe', 'bfsvc.exe') | Where-Object { Test-Path "C:/Windows/$_" } | Select-Object -First 2; Say "hard: the person pins $($own -join ' and ')"
$hard | Set-Content $answers -Encoding utf8NoBOM; $env:BOOKI_ANSWERS = $answers
$script:more = @(@{ id = 'her'; kind = 'widget'; widget = 'assistant' }) + (& $mess); $script:keeps = @{ autoHideMode = 'off' }; Start-Settings 'prefs-hard' 'dark' '' $true; Start-Sleep 9
function Ask-Her([string]$What, [int]$Wait = 6) { $field = Find-On 'BookiPanel' 'Ask or say*'; if (-not $field) { $field = Find-On 'BookiPanel' 'Change something*' }; if (-not $field) { $null = Push-At (Find-On 'BookiHands' 'Assistant*'); Start-Sleep 1; $field = Find-On 'BookiPanel' 'Ask or say*' }; $null = Push-At $field; Send-Keys "^a$What{ENTER}"; Start-Sleep $Wait }
function Test-Whole([string]$When, [int]$Least) { if ($running.HasExited) { Fail "hard: it closed, $When"; return }; $all = @((Read-Config).pinned | ForEach-Object { $_; $_.children } | Where-Object { $_ }); $ids = @($all | ForEach-Object id); if (@($ids | Select-Object -Unique).Count -ne $ids.Count) { Fail "hard: something is there twice, $When" }; $many = @($all | Where-Object { $_.kind -notin 'separator', 'group' }).Count; if ($many -lt $Least) { Fail "hard: $many things are left, $When" }; Say "hard: $When, $many things" }
$whole = @((Read-Config).pinned | ForEach-Object { $_; $_.children } | Where-Object { $_ -and $_.kind -notin 'separator', 'group' }).Count
Ask-Her 'say something odd' 8; Save-Screen 'hard-broken'; Test-Whole 'after answers that are none' $whole
Ask-Her 'put it all nowhere'; Save-Screen 'hard-nowhere'; $null = Push-At (Find-On 'BookiPanel' 'Apply'); Start-Sleep 3; Test-Whole 'after places that are not there' $whole
Ask-Her 'tidy it please'; Start-Process $Program -ArgumentList '--pin', "C:\Windows\$($own[0])"; Start-Sleep 4
if (-not (Find-On 'BookiPanel' 'Apply')) { $null = Push-At (Find-On 'BookiHands' 'Assistant*'); Start-Sleep 1 }; $null = Push-At (Find-On 'BookiPanel' 'Apply'); Start-Sleep 3; Save-Screen 'hard-meanwhile'; if (-not (@((Read-Config).pinned | ForEach-Object { $_; $_.children }).path -match $own[0])) { Fail 'hard: what was pinned meanwhile was lost when applying' }
Test-Whole 'after tidying with one pinned meanwhile' $whole; $tidied = Read-Board
Start-Process $Program -ArgumentList '--pin', "C:\Windows\$($own[1])"; Start-Sleep 9; Save-Screen 'hard-before-undo'; if (-not (Find-On 'BookiPanel' 'Undo')) { $null = Push-At (Find-On 'BookiHands' 'Assistant*'); Start-Sleep 1 }; if (-not (Push-At (Find-On 'BookiPanel' 'Undo'))) { Fail 'hard: there is no way back' }
# A hand takes an icon while everything flies.
$at = Find-On 'BookiHands' 'Paint*'; if ($at) { $null = [Booki.Win]::SetCursorPos($at[0], $at[1]); [Booki.Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); foreach ($n in 1..12) { $null = [Booki.Win]::SetCursorPos($at[0] + 9 * $n, $at[1] - 2); Start-Sleep -Milliseconds 25 }; [Booki.Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
Start-Sleep 3; Save-Screen 'hard-undone'; Say "hard: undone, $(Read-Board)"; $paths = @((Read-Config).pinned | ForEach-Object { $_; $_.children }).path; if (-not ($paths -match $own[0]) -or -not ($paths -match $own[1])) { Fail 'hard: undoing took off what the person had pinned' }
Test-Whole 'after undoing with a hand in it' $whole
Ask-Her 'take it all off'; Save-Screen 'hard-empties'; $sure = Find-On 'BookiPanel' 'Take off * and apply'; if (-not $sure) { Fail 'hard: emptying the dock is not told' } else { $null = Push-At $sure; Start-Sleep 3; Say "hard: emptied, $(Read-Board)" }
Ask-Her 'open them all'; Save-Screen 'hard-opens'; if (Get-Process mspaint -ErrorAction SilentlyContinue) { Fail 'hard: many programs opened without asking' }
# Shut in the middle, and begun again: the docks of before are there.
Stop-Process -Id $running.Id -Force; Start-Sleep 2; $env:BOOKI_PREFS = 'assistant'; $script:running = Start-Process -FilePath $Program -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out 'prefs-again.log')
foreach ($try in 1..40) { Start-Sleep -Milliseconds 500; if (Get-Settings) { break } }; Start-Sleep 3; Turn-Wheel 30; Use-Named 'Actions and memory'; Use-Named 'How your dock was before'; Start-Sleep 1; Turn-Wheel 30; Save-Window 'hard-before'
Use-Named 'Go back to it'; Start-Sleep 3; Save-Window 'hard-back'; Test-Whole 'back to a dock of before' ($whole - 1)
$script:keeps = $null; $script:more = @(); Remove-Item Env:BOOKI_ANSWERS; Stop-Settings 'prefs-hard'
# A window of others where the notch is: one with nothing to be seen, as a dictation leaves it, and one that is seen.
Start-Settings 'prefs-beside' 'dark' '' $true; Start-Sleep 9
$null = [Booki.Win]::SetCursorPos(2, 2)
function Get-Notch { $one = [IntPtr]::Zero; while (($one = [Booki.Win]::FindWindowExW([IntPtr]::Zero, $one, 'BookiHands', [NullString]::Value)) -ne [IntPtr]::Zero) { if ([Booki.Win]::IsWindowVisible($one)) { $box = [System.Drawing.Rectangle]::Empty; $null = [Booki.Win]::GetWindowRect($one, [ref]$box); return "$([int](($box.X + $box.Width) / 2)),$($box.Y)" } }; 'none' }
$home1 = Get-Notch
$beside = { param($Seen) $code = "Add-Type -A System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.TopMost = 1; `$f.ShowInTaskbar = 0; `$f.Text = 'Booki beside'; `$f.StartPosition = 'Manual'; `$a = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea; `$f.SetBounds(`$a.Width / 2 - 130, `$a.Bottom - 60, 260, 60); " + $(if ($Seen) { "`$f.FormBorderStyle = 'SizableToolWindow'; `$f.ControlBox = 0" } else { "`$f.FormBorderStyle = 'None'; `$f.BackColor = 'Lime'; `$f.TransparencyKey = 'Lime'" }) + "; `$t = New-Object Windows.Forms.Timer; `$t.Interval = 9000; `$t.add_Tick({ `$f.Close() }); `$t.Start(); [Windows.Forms.Application]::Run(`$f)"; Start-Process powershell -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-Command', $code; foreach ($try in 1..80) { if ([Booki.Win]::FindWindowW([NullString]::Value, 'Booki beside') -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 } }
function Wait-Alone { foreach ($try in 1..80) { if ([Booki.Win]::FindWindowW([NullString]::Value, 'Booki beside') -eq [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }; Start-Sleep 3 }
& $beside $false; Start-Sleep 3; $airy = Get-Notch; Save-Screen 'beside-airy'; Wait-Alone
& $beside $true; Start-Sleep 3; $seen = Get-Notch; Save-Screen 'beside-seen'; Wait-Alone; $back = Get-Notch
Say "beside: the notch at $home1; with an empty window over it $airy; with one that is seen $seen; after it $back"
if ($airy -ne $home1 -or $back -ne $home1) { Fail 'beside: the notch did not stay, or did not come back' }
# It has one place, whoever is over it.
if ($seen -ne $home1) { Fail 'beside: the notch moved for a window that is seen' }
Stop-Settings 'prefs-beside'
# The rest of the program busy: what is drawn does not wait for it.
$env:BOOKI_SLOW = '25'; Start-Settings 'prefs-slow' 'dark' 'home' $true
# A screen reader asks every window of the program, and the busy one too: this is asked to Windows alone.
$since = Get-Date; $seen = $false
while (-not $seen -and ((Get-Date) - $since).TotalSeconds -lt 24) { Start-Sleep -Milliseconds 300; $seen = [Booki.Win]::IsWindowVisible([Booki.Win]::FindWindowW('BookiPanel', 'Booki Dev — Settings')) }
Say "with the program busy for 25 s, Settings was there after $([Math]::Round(((Get-Date) - $since).TotalSeconds, 1)) s: $seen"; Start-Sleep -Seconds 2; Save-Screen 'slow'
Stop-Settings 'prefs-slow'; $env:BOOKI_SLOW = $null
# As Windows 10 writes it, without the font of Windows 11.
$env:BOOKI_OLD_FONT = '1'; Start-Settings 'prefs-ten' 'light' 'home'; Save-Screen 'ten-home'; foreach ($page in 'dock', 'widgets') { Open-Under $page; Use-Named $titles[$page]; Save-Screen "ten-$page" }
Stop-Settings 'prefs-ten'; $env:BOOKI_OLD_FONT = $null
# Anything, in any order, for a minute. Not what leaves Booki, downloads or asks for files.
Start-Settings 'prefs-wild' 'dark' 'home'
$leave = 'quit|reset|export|import|choose|upload|reassign|open |folder|file|turn on|get it|install|update|github|code|problem|license|donat|support|star|terms|opencode|sign|system.open|refresh list|pick'
$dice = [Random]::new(7); $did = [System.Collections.Generic.List[string]]::new(); $ends = (Get-Date).AddSeconds(70)
while ((Get-Date) -lt $ends -and -not $running.HasExited) {
  $window = $null; foreach ($try in 1..8) { $window = Get-Settings; if ($window) { break }; Start-Sleep -Milliseconds 250 }
  if (-not $window) { Fail "Settings went away after: $(($did | Select-Object -Last 6) -join ' > ')"; break }
  $all = @($window.FindAll('Children', [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::IsInvokePatternAvailableProperty, $true)) | Where-Object { "$($_.Current.Name) $($_.Current.HelpText)" -notmatch $leave })
  if (-not $all.Count) { Send-Keys '{ESC}'; continue }
  $one = $all[$dice.Next($all.Count)]
  try { $did.Add("$($one.Current.Name)"); $one.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() } catch { }
  if ($dice.Next(5) -eq 0) { [System.Windows.Forms.SendKeys]::SendWait(@('{TAB}', '{DOWN}', 'ab', '{LEFT}', '^z', '{ENTER}', '%{LEFT}', ' ')[$dice.Next(8)]) }
  if ($dice.Next(7) -eq 0) { Turn-Wheel $dice.Next(-6, 7) }
  Start-Sleep -Milliseconds 60
}
$answer = [IntPtr]::Zero; $window = Get-Settings
$well = $window -and [Booki.Win]::SendMessageTimeoutW([IntPtr]$window.Current.NativeWindowHandle, 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 5000, [ref]$answer) -ne [IntPtr]::Zero
Say "wild: $($did.Count) presses; it answers: $([bool]$well); the last: $(($did | Select-Object -Last 6) -join ' > ')"; if (-not $well) { Fail 'after pressing anything it does not answer' }
Save-Screen 'wild'; Stop-Settings 'prefs-wild'
# What it weighs open. Settings are seen in a picture first.
function Read-Weight([int]$Of) {
  $all = Get-CimInstance Win32_Process; $mine = @($Of); $more = $true
  while ($more) { $next = @($all | Where-Object { $_.ParentProcessId -in $mine -and $_.ProcessId -notin $mine } | ForEach-Object ProcessId); $mine += $next; $more = $next.Count -gt 0 }
  $sum = 0; foreach ($id in $mine) { $sum += (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$id").WorkingSetPrivate }
  $web = @($all | Where-Object { $_.ProcessId -in $mine -and $_.Name -match 'webview|edge' }).Count
  '{0:n1} MB in {1} processes, {2} of the web' -f ($sum / 1MB), $mine.Count, $web
}
Start-Settings 'prefs-weight' 'dark' 'system'
Start-Sleep -Seconds 20
Save-Screen 'weight'; Say "with Settings open: $(Read-Weight $running.Id)"
Use-Named $titles['appearance']; Start-Sleep -Seconds 3; Save-Screen 'weight-appearance'; Say "with Settings at Appearance: $(Read-Weight $running.Id)"
$null = [Booki.Win]::PostMessageW([IntPtr](Get-Settings).Current.NativeWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep -Seconds 4; Say "with Settings closed: $(Read-Weight $running.Id)"
Stop-Settings 'prefs-weight'
$env:BOOKI_PREFS = $null
