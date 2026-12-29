# The installer on a real Windows: the last published Booki is installed, used
# and updated as its own updater does it, then weighed, called again, and taken
# off. Leaves what it saw in bar/did.txt.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Setup, [string]$Out = 'bar', [switch]$UpgradeOnly, [switch]$CheckMedia)
. (Join-Path $PSScriptRoot 'read-config.ps1')
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Run only on an isolated GitHub-hosted Windows runner' }
$null = New-Item -ItemType Directory -Force $Out; $Out = (Resolve-Path $Out).Path; $Setup = (Resolve-Path $Setup).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Booki -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string kind, string title);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr of, IntPtr after, string kind, string title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint kind, IntPtr w, IntPtr l);
[DllImport("kernel32.dll")] public static extern bool QueryProcessCycleTime(IntPtr process, out ulong cycles);
'@
function Say([string]$What) { $What | Tee-Object -Append (Join-Path $Out 'did.txt') }
$script:bad = 0
function Check([string]$What, [bool]$Right, [string]$Saw = '') { if (-not $Right) { $script:bad++; "$What $Saw" | Out-File -Append (Join-Path $Out 'trouble.txt') }; Say "$(if ($Right) { 'ok ' } else { 'BAD' }) $What $Saw" }
function Save-Picture([string]$Label) {
  if ($UpgradeOnly) { return }
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $image = [System.Drawing.Bitmap]::new($area.Width, $area.Height); $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen(0, 0, 0, 0, $image.Size); $image.Save((Join-Path $Out "$Label.png")); $on.Dispose(); $image.Dispose()
}
$home1 = Join-Path $env:LOCALAPPDATA 'Booki'; $program = Join-Path $home1 'booki-dock.exe'; $data = Join-Path $env:APPDATA 'Booki'
$listed = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Booki'
$menu = Join-Path $env:APPDATA 'Microsoft/Windows/Start Menu/Programs/Booki.lnk'; $desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Booki.lnk'
function Get-Booki { @(Get-Process booki-dock -ErrorAction SilentlyContinue) }
function Wait-For([scriptblock]$What, [int]$Seconds = 30) { $since = Get-Date; while (((Get-Date) - $since).TotalSeconds -lt $Seconds) { if (& $What) { return $true }; Start-Sleep -Milliseconds 300 }; $false }
function Read-Config { Read-Sealed (Join-Path $data 'config.json') 'Booki/Files' | ConvertFrom-Json }

# The published one, as anybody has it.
$last = if ($UpgradeOnly) { '3.0.1' } else { (Invoke-RestMethod 'https://github.com/punkable/booki/releases/latest/download/latest.json').version.TrimStart('v') }; Say "the last one published is $last"
$old = Join-Path $env:TEMP 'old-setup.exe'; Invoke-WebRequest "https://github.com/punkable/booki/releases/download/v$last/Booki_${last}_x64-setup.exe" -OutFile $old
if ($UpgradeOnly -and (Get-FileHash $old).Hash -ne 'a1ad5e38a96041ce5402635f4dfb0ab06766bb0ae8cd965b680881ed41089499') { throw 'Unexpected 3.0.1 installer' }
Start-Process $old '/S' -Wait; Check "$last is installed" (Test-Path $program); $was = (Get-FileHash $program).Hash; $webWas = Join-Path $env:LOCALAPPDATA 'com.booki.dock'
$null = New-Item -ItemType Directory -Force $data
# Up to 2.0 there was a browser in it, that left its things: who comes from there has them still.
$null = New-Item -ItemType Directory -Force (Join-Path $webWas 'EBWebView/Default')
# Seed the public signed alpha in a disposable profile. Booki must verify
# each manifest and fetch the update by itself on first launch after upgrade.
if ($CheckMedia) {
  if (-not $UpgradeOnly) { throw 'Requires the isolated upgrade test' }
  foreach ($product in 'pulso','estudio') {
    $root = Join-Path $home1 "plugins/$product"
    if (Test-Path $root) { throw 'Expected an empty plugin profile' }
    $base = "https://github.com/punkable/booki-pulso/releases/download/v0.1.0/booki-$product-windows-x64"
    Invoke-WebRequest "${base}-v1.json" -OutFile (Join-Path $Out "$product.json")
    Invoke-WebRequest "${base}-v1.json.sig" -OutFile (Join-Path $Out "$product.sig")
    $body = [IO.File]::ReadAllText((Join-Path $Out "$product.json"))
    $signature = [IO.File]::ReadAllText((Join-Path $Out "$product.sig"))
    $info = $body | ConvertFrom-Json
    if ($info.version -ne '0.1.0' -or $info.sha256 -cnotmatch '^[a-f0-9]{64}$') { throw 'Unexpected test manifest' }
    $dir = Join-Path $root $info.sha256
    $null = New-Item -ItemType Directory -Force $dir
    $exe = Join-Path $dir "booki-$product-windows-x64.exe"
    Invoke-WebRequest "$base.exe" -OutFile $exe
    if ((Get-FileHash $exe).Hash -ne $info.sha256) { throw 'Unexpected test executable' }
    @{ current = @{ body = $body; signature = $signature }; previous = $null } | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $root 'installed.json') -Encoding utf8NoBOM
  }
}
$begins = @{ mediaTools = @{ pulso = [bool]$CheckMedia; estudio = [bool]$CheckMedia; fast = $true }; pinned = @(@{ id = 'explorer'; kind = 'app'; name = 'Explorer'; path = 'C:/Windows/explorer.exe' }, @{ id = 'notepad'; kind = 'app'; name = 'Notepad'; path = 'C:/Windows/System32/notepad.exe' }, @{ id = 'paint'; kind = 'app'; name = 'Paint'; path = 'C:/Windows/System32/mspaint.exe' }, @{ id = 'line'; kind = 'separator' }, @{ id = 'clock'; kind = 'widget'; widget = 'clock' }, @{ id = 'system'; kind = 'widget'; widget = 'system' })
  theme = 'dark'; iconSize = 44; autoHideMode = 'off'; captureVisible = $true; onboarded = $true; seenVersion = $last; settingsRev = 14; language = 'en'; dockEngine = 'rust' } | ConvertTo-Json -Depth 8; Set-Content (Join-Path $data 'config.json') $begins -Encoding utf8NoBOM
Start-Process $program; Start-Sleep -Seconds 12; Check "$last is open" ((Get-Booki).Count -eq 1); Save-Picture 'old'
Say "what its browser keeps: $(Test-Path (Join-Path $webWas 'EBWebView'))"

# Its updater runs the installer with exactly this and ends.
$since = Get-Date; Start-Process $Setup "/S /UPDATE /R /ARGS  /D=$home1"; Start-Sleep -Milliseconds 700; Get-Booki | Stop-Process -Force
Check 'the new one opened by itself' (Wait-For { (Get-Booki).Count -eq 1 -and (Get-FileHash $program).Hash -ne $was } 60) "after $([int]((Get-Date) - $since).TotalSeconds) s"
Start-Sleep -Seconds 10; Save-Picture 'new'
Check 'it is the only one' ((Get-Booki).Count -eq 1); Check 'no browser' (-not (Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Where-Object { $_.Parent.Id -in (Get-Booki).Id }))
Check 'the settings are encrypted' (Wait-For { Test-Sealed (Join-Path $data 'config.json') } 10); $now = Read-Config; Check 'the settings are the same' ($now.iconSize -eq 44 -and $now.pinned.Count -eq 6) "icons $($now.iconSize), $($now.pinned.Count) pins"
Check 'its shortcuts are there' ((Test-Path $menu) -and (Test-Path $desktop)); Check 'Windows lists it once' ((Get-ItemProperty $listed).DisplayName -eq 'Booki') "as $((Get-ItemProperty $listed).DisplayVersion), in $((Get-ItemProperty $listed).InstallLocation)"
Check 'what the browser kept is gone' (Wait-For { -not (Test-Path (Join-Path $webWas 'EBWebView')) } 40)
Check 'it has an icon, a version and a manifest' ((Get-Item $program).VersionInfo.ProductName -eq 'Booki') "$((Get-Item $program).VersionInfo.FileVersion), $([int]((Get-Item $program).Length / 1KB)) KB; the installer $([int]((Get-Item $Setup).Length / 1KB)) KB, before $([int]((Get-Item $old).Length / 1KB)) KB"

# Opened again, with something to pin, as Explorer's menu does.
$host1 = [Booki.Win]::FindWindowW('BookiHost com.booki.dock', [NullString]::Value); Check 'it hears Windows' ($host1 -ne [IntPtr]::Zero)
$verbs = @(Get-ChildItem 'HKCU:\Software\Classes\Directory\shell' -ErrorAction SilentlyContinue | ForEach-Object PSChildName); Say "entries of Explorer: $($verbs -join ', ')"
$again = Start-Process $program '--pin', 'C:\Windows\regedit.exe' -PassThru; Check 'a second one ends' (Wait-For { $again.HasExited } 10)
Check 'and the first one pinned it' (Wait-For { @((Read-Config).pinned.path) -match 'regedit' } 10); Check 'still one' ((Get-Booki).Count -eq 1); Start-Sleep 2; Save-Picture 'pinned'
# The shortcut of the launcher.
function Find-Panel { $one = [IntPtr]::Zero; do { $one = [Booki.Win]::FindWindowExW([IntPtr]::Zero, $one, 'BookiPanel', [NullString]::Value); if ($one -ne [IntPtr]::Zero -and [Booki.Win]::IsWindowVisible($one)) { return $true } } while ($one -ne [IntPtr]::Zero); $false }
[System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 6; $before = Find-Panel; [System.Windows.Forms.SendKeys]::SendWait('^% '); Check 'Ctrl+Alt+Space opens the launcher' (Wait-For { Find-Panel } 5) "(before: $before)"; Start-Sleep 1; Save-Picture 'launcher'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
# Explorer begins again: the icon by the clock comes back, and Booki goes on.
Stop-Process -Name explorer -Force; Start-Sleep -Seconds 8; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer; Start-Sleep -Seconds 5 }
Check 'it goes on after Explorer' ((Get-Booki).Count -eq 1); Save-Picture 'explorer'

if ($UpgradeOnly) {
  $expected = (Get-Content (Join-Path $PSScriptRoot '../package.json') -Raw | ConvertFrom-Json).version
  Check 'the same installer entry has the new version' ((Get-ItemProperty $listed).DisplayVersion -eq $expected)
  Check 'no separate alpha installation' (-not (Test-Path (Join-Path $env:LOCALAPPDATA 'Booki Alpha/booki-dock.exe')))
  Check 'no separate alpha settings' (-not (Test-Path (Join-Path $env:APPDATA 'Booki Alpha/config.json')))
  Check 'no media executable bundled' (-not (Test-Path (Join-Path $home1 'media/*.exe')))
  if ($CheckMedia) {
    Check 'media preferences survived' ($now.mediaTools.pulso -and $now.mediaTools.estudio -and $now.mediaTools.fast)
    foreach ($product in 'pulso','estudio') {
      $root = Join-Path $home1 "plugins/$product"
      $slot = Join-Path $root 'installed.json'
      Check "automatic signed update for $product" (Wait-For {
        $slots = Get-Content -Raw $slot | ConvertFrom-Json
        $info = $slots.current.body | ConvertFrom-Json
        if ($info.version -eq '0.1.0' -or $info.sha256 -cnotmatch '^[a-f0-9]{64}$') { return $false }
        $exe = Join-Path $root "$($info.sha256)/booki-$product-windows-x64.exe"
        ((Get-FileHash $exe).Hash -eq $info.sha256) -and (($slots.previous.body | ConvertFrom-Json).version -eq '0.1.0')
      } 90)
    }
  }
  if ($script:bad) { throw 'Upgrade checks failed' }
  return
}

# From the double click to the dock in sight.
$times = foreach ($n in 1..3) { Get-Booki | Stop-Process -Force; Start-Sleep 2; $watch = [Diagnostics.Stopwatch]::StartNew(); Start-Process $program
  while ($watch.ElapsedMilliseconds -lt 15000) { $bar = [Booki.Win]::FindWindowW('BookiHands', [NullString]::Value); if ($bar -ne [IntPtr]::Zero -and [Booki.Win]::IsWindowVisible($bar)) { break }; Start-Sleep -Milliseconds 5 }; $watch.ElapsedMilliseconds }
Say "the dock is there after: $($times -join ', ') ms"
# What it weighs, as it is published: in sight, with Settings, and after them.
function Read-Weight { $of = (Get-Booki)[0].Id; $one = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$of"; '{0:n1} MB, {1} threads' -f ($one.WorkingSetPrivate / 1MB), $one.ThreadCount }
Get-Booki | Stop-Process -Force; Start-Sleep 1; Start-Process $program; Start-Sleep -Seconds 25; Say "in sight, just begun: $(Read-Weight)"; Start-Sleep -Seconds 45; Say "in sight, a while later: $(Read-Weight)"
# Windows adds up a program's time in steps of 15 ms: too coarse for one that rests. The turns of the processor are counted instead.
function Read-Cycles($Of) { $many = [uint64]0; $null = [Booki.Win]::QueryProcessCycleTime($Of.Handle, [ref]$many); $many }
$own = Get-Process -Id $PID; $from = Read-Cycles $own; $watch = [Diagnostics.Stopwatch]::StartNew(); while ($watch.ElapsedMilliseconds -lt 700) { }; $turns = ((Read-Cycles $own) - $from) / $watch.Elapsed.TotalMilliseconds
function Read-Rest([int]$Seconds = 40) { $one = (Get-Booki)[0]; $from = Read-Cycles $one; $watch = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Seconds $Seconds; [Math]::Round(((Read-Cycles $one) - $from) / $turns / $watch.Elapsed.TotalSeconds, 2) }
Say "of the processor, at rest: $(Read-Rest) ms each second"
# Settings are opened by pressing its icon again, from the menu of the icon: here, by what a test can reach.
$log = Join-Path $env:LOCALAPPDATA 'com.booki.dock/logs/Booki.log'; Check 'it writes its log' (Test-Path $log); if (Test-Path $log) { Copy-Item $log (Join-Path $Out 'install.log') }

# Asked to end, it ends well.
$null = [Booki.Win]::PostMessageW([Booki.Win]::FindWindowW('BookiHost com.booki.dock', [NullString]::Value), 0x8002, [IntPtr]::Zero, [IntPtr]::Zero); Check 'it ends when it is asked' (Wait-For { -not (Get-Booki).Count } 10)
# Over itself, and off, with the settings kept.
Start-Process $Setup '/S' -Wait; Check 'over itself' (Test-Path $program); Start-Process $program; Start-Sleep -Seconds 6
Start-Process (Join-Path $home1 'uninstall.exe') '/S' -Wait; Check 'it is taken off, also while it is open' (Wait-For { -not (Test-Path $program) } 40)
Start-Sleep 3; Check 'nothing is left of it' (-not (Test-Path $listed) -and -not (Test-Path $menu) -and -not (Test-Path $desktop)) "$(Get-ChildItem $home1 -ErrorAction SilentlyContinue)"
Check 'the settings stay' (Test-Path (Join-Path $data 'config.json'))
# For the first time, on a PC that never had it, and off with everything.
Remove-Item -Recurse -Force $data; Start-Process $Setup '/S' -Wait
# All as it comes, but seen in pictures: a new dock hides from them.
$null = New-Item -ItemType Directory -Force $data; '{ "captureVisible": true }' | Set-Content (Join-Path $data 'config.json') -Encoding utf8NoBOM; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Process $program; Start-Sleep -Seconds 14; Save-Picture 'first'; Check 'it is open for the first time' ((Get-Booki).Count -eq 1); Start-Process $program; Start-Sleep -Seconds 4; Save-Picture 'first-settings'; Say "the first dock: $(((Read-Config).pinned | ForEach-Object name) -join ', ')"
Start-Process (Join-Path $home1 'uninstall.exe') '/S /DELETEAPPDATA' -Wait; Check 'and with everything' (Wait-For { -not (Test-Path $data) -and -not (Test-Path $program) } 40)
# What a person sees of the installer: the language, the welcome, the licence and the folder.
$wizard = Start-Process $Setup -PassThru; Start-Sleep -Seconds 3; Save-Picture 'wizard-0'
foreach ($n in 1..3) { [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep -Milliseconds 1500; Save-Picture "wizard-$n" }
Stop-Process -Id $wizard.Id -Force -ErrorAction SilentlyContinue
# Whether it rests more than those before it: each of the public ones and this, on the same PC, with the same dock and in two turns.
$before = Get-ChildItem (Join-Path $PSScriptRoot '../docs/releases') -Filter 'v*.md' | ForEach-Object { try { [version]$_.BaseName.TrimStart('v') } catch { } } | Sort-Object -Descending | Select-Object -Skip 1 -First 3 | ForEach-Object { "$_" }
$these = @(foreach ($one in $before) { $file = Join-Path $env:TEMP "rest-$one.exe"; try { Invoke-WebRequest "https://github.com/punkable/booki/releases/download/v$one/Booki_${one}_x64-setup.exe" -OutFile $file; @{ Name = $one; File = $file } } catch { Say "at rest: $one is not public any more" } }) + @{ Name = 'this one'; File = $Setup }
$rests = @{}; foreach ($turn in 1..2) { foreach ($one in $these) {
  Get-Booki | Stop-Process -Force; Start-Sleep 1; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue; $null = New-Item -ItemType Directory -Force $data
  Start-Process $one.File '/S' -Wait; Set-Content (Join-Path $data 'config.json') $begins -Encoding utf8NoBOM; Start-Process $program; Start-Sleep -Seconds 35; if ((Get-Booki).Count -ne 1) { Say "at rest: $($one.Name) is not open"; continue }
  $rests[$one.Name] = @($rests[$one.Name]) + (Read-Rest 25) } }
foreach ($one in $these) { Say "at rest, $($one.Name): $(($rests[$one.Name] | Where-Object { $_ }) -join ' and ') ms of the processor each second" }
Get-Booki | Stop-Process -Force
Say "the end: $script:bad wrong"; if ($script:bad) { exit 1 }
