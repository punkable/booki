# Booki with the real programs it talks to, every condition of the rules, and
# how long a paste takes while Booki looks at all the apps of the PC.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Program, [string]$Out = 'bar', [ValidateSet('paste', 'rules', 'lights', 'logi')][string]$Only)
. (Join-Path $PSScriptRoot 'read-config.ps1')
. (Join-Path $PSScriptRoot 'hand-windows.ps1')
$ProgressPreference = 'SilentlyContinue'
Add-Type -Namespace Booki -Name Clip -MemberDefinition '[DllImport("user32.dll")] public static extern bool OpenClipboard(IntPtr of); [DllImport("user32.dll")] public static extern bool CloseClipboard(); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);'
$made = Join-Path $env:TEMP 'Booki real'; $null = New-Item -ItemType Directory -Force $made
function Read-Names { foreach ($window in Get-Windows 'BookiPanel') { foreach ($one in $window.FindAll('Descendants', $everything)) { if ($one.Current.Name) { $one.Current.Name } } } }
function Wait-Until([scriptblock]$What, [int]$Seconds = 30) { $watch = [Diagnostics.Stopwatch]::StartNew(); while ($watch.Elapsed.TotalSeconds -lt $Seconds) { if (& $What) { return [int]$watch.ElapsedMilliseconds }; Start-Sleep -Milliseconds 120 }; -1 }
function Expect([scriptblock]$What, [string]$Says, [int]$Seconds = 30) { $took = Wait-Until $What $Seconds; if ($took -lt 0) { Trouble "$Says, not after $Seconds s" } else { Say "$Says, after $took ms" } }
# Booki may be reading it at that moment.
function Put([string]$Path, [string]$Text) { foreach ($try in 1..20) { try { [IO.File]::WriteAllText($Path, $Text); return } catch { Start-Sleep -Milliseconds 60 } }; throw "$Path could not be written" }
function Do-Part([string]$Name, [scriptblock]$What) { if ($Only -and $Only -ne $Name) { return }; try { & $What } catch { Trouble "${Name}: $_ at line $($_.InvocationInfo.ScriptLineNumber)" } }
$explorer = @{ id = 'explorer'; kind = 'app'; name = 'Explorer'; path = 'C:/Windows/explorer.exe' }

# A paste while Booki looks at the apps: a PC with many of them, and one after another from the first moment.
Do-Part 'paste' {
  $stuff = Join-Path $made 'Stuff'; $null = New-Item -ItemType Directory -Force $stuff; $from = Join-Path $made 'From'; $null = New-Item -ItemType Directory -Force $from
  $many = Join-Path $env:APPDATA 'Microsoft/Windows/Start Menu/Programs/Many'; $null = New-Item -ItemType Directory -Force $many; $shell = New-Object -ComObject WScript.Shell
  foreach ($n in 1..250) { $link = $shell.CreateShortcut((Join-Path $many "Tool $n.lnk")); $link.TargetPath = 'C:\Windows\System32\charmap.exe'; $link.Arguments = "$n"; $link.Save() }
  $script:nth = 0; $take = { $script:nth++; $one = Join-Path $from "List $($script:nth).txt"; Set-Content $one $script:nth; $files = [System.Collections.Specialized.StringCollection]::new(); $null = $files.Add($one); [System.Windows.Forms.Clipboard]::SetFileDropList($files) }
  $script:pins = @($explorer, @{ id = 'stuff'; kind = 'folder'; name = 'Stuff'; path = $stuff })
  # Who has the processor meanwhile, four times a second.
  $busy = Join-Path $made 'busy.txt'; Set-Content $busy ''; $looks = Start-Job -ArgumentList $busy { param($Busy) $was = @{}; $cores = [Environment]::ProcessorCount; $clock = [Diagnostics.Stopwatch]::StartNew(); while ($true) { $now = @{}; $since = [Math]::Max(1, $clock.ElapsedMilliseconds); $clock.Restart(); $all = foreach ($one in Get-Process) { $ms = try { $one.TotalProcessorTime.TotalMilliseconds } catch { 0 }; $now[$one.Id] = $ms; if ($was.ContainsKey($one.Id)) { [pscustomobject]@{ Name = $one.ProcessName; Share = [int](($ms - $was[$one.Id]) * 100 / $since / $cores) } } }; $was = $now; $sum = [int]($all | Measure-Object Share -Sum).Sum; Add-Content $Busy "$([DateTime]::Now.ToString('HH:mm:ss.f')) $sum% $(($all | Where-Object Share -GT 2 | Sort-Object Share -Descending | Select-Object -First 4 | ForEach-Object { "$($_.Name) $($_.Share)" }) -join ', ')"; Start-Sleep -Milliseconds 150 } }
  foreach ($round in 1..2) {
    Get-ChildItem $stuff | Remove-Item -Force
    Use-Booki "paste-$round" @{} {
      & $take; $tile = Get-Tile 'Stuff'; Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 200; Click; Start-Sleep -Milliseconds 700; Send-Keys '^v'; Start-Sleep -Milliseconds 700
      foreach ($n in 2..14) { & $take; Start-Sleep -Milliseconds 300; Send-Keys '^v'; Start-Sleep -Milliseconds 700 }
      Start-Sleep -Seconds 3; if ($round -eq 1) { Save-Picture 'paste' }
      $there = @(Get-ChildItem $stuff).Count; if ($there -eq 14) { Say "paste ${round}: all are there" } else { Trouble "paste ${round}: $there of 14 are there" }
    }
    $log = @(Get-ChildItem $Out -Filter "paste-$round*.log" | Get-Content); $log | Where-Object { $_ -match 'apps: \d+ on' } | ForEach-Object { Say "paste ${round}: $($_.Substring(13, 8)) $($_ -replace '.*INFO\] ')" }
    $took = @($log | ForEach-Object { if ($_ -match 'pasted in (\d+) ms, begun at (\d+) and read at (\d+)') { [pscustomobject]@{ All = [int]$Matches[1]; Begun = [int]$Matches[2]; Read = [int]$Matches[3]; When = $_.Substring(13, 8) } } })
    if ($took) { $worst = $took | Sort-Object All -Descending | Select-Object -First 1; Say "paste ${round}: the first at $($took[0].When); all: $(($took | ForEach-Object All) -join ' ')"; if ($worst.All -gt 1000) { Trouble "paste ${round}: one took $($worst.All) ms (begun at $($worst.Begun), read at $($worst.Read))" } }
    else { Trouble "paste ${round}: nothing was pasted" }
  }
  $looks | Stop-Job -PassThru | Remove-Job -Force; Copy-Item $busy (Join-Path $Out 'busy.txt'); Remove-Item $many -Recurse -Force
  # Another program keeps the clipboard: it is said, and nothing is lost.
  Use-Booki 'busy' @{} {
    $tile = Get-Tile 'Stuff'; Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 200; Click; Start-Sleep -Milliseconds 1500; & $take; Start-Sleep -Milliseconds 400; $before = @(Get-ChildItem $stuff).Count
    # Another program keeps it, with a window of its own: a while, and then five seconds.
    $holds = Join-Path $made 'holds.ps1'; Set-Content $holds @'
param($Flag, [int]$Ms)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace B -Name C -MemberDefinition '[DllImport("user32.dll")] public static extern bool OpenClipboard(IntPtr of); [DllImport("user32.dll")] public static extern bool CloseClipboard();'
$own = [Windows.Forms.Form]::new(); if ([B.C]::OpenClipboard($own.Handle)) { Set-Content $Flag yes; Start-Sleep -Milliseconds $Ms; $null = [B.C]::CloseClipboard() }
'@
    $keep = { param([int]$Ms) $flag = Join-Path $made "kept-$Ms"; Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File `"$holds`" `"$flag`" $Ms" -WindowStyle Hidden; if ((Wait-Until { Test-Path $flag } 20) -lt 0) { Trouble 'busy: the test could not take the clipboard' } }
    & $keep 900; Send-Keys '^v'; Start-Sleep -Milliseconds 400; if (@(Get-ChildItem $stuff).Count -ne $before) { Trouble 'busy: nobody had the clipboard' }; Start-Sleep -Milliseconds 2200
    if (@(Get-ChildItem $stuff).Count -ne $before + 1) { Trouble 'busy: a paste did not wait for the clipboard' } else { Say 'busy: a paste waits for its turn' }
    & $take; Start-Sleep -Milliseconds 400; & $keep 5000; Send-Keys '^v'; Start-Sleep -Milliseconds 3200; Save-Picture 'busy'
    if (-not (@(Read-Names) -like 'Another program is using the clipboard*')) { Trouble "busy: nobody says so: $((@(Read-Names) | Select-Object -Last 6) -join ' | ')" } else { Say 'busy: it says who is in the way' }
  }
}

# Something that sounds: a sound card of software, only for this machine of a while.
$sounds = $false
Do-Part 'rules' {
  try {
    $zip = Join-Path $made 'cable.zip'; Invoke-WebRequest 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack43.zip' -OutFile $zip; $cable = Join-Path $made 'cable'; Expand-Archive $zip $cable -Force
    $store = [Security.Cryptography.X509Certificates.X509Store]::new('TrustedPublisher', 'LocalMachine'); $store.Open('ReadWrite'); Get-ChildItem $cable -Filter *.cat | ForEach-Object { $signer = (Get-AuthenticodeSignature $_.FullName).SignerCertificate; if ($signer) { $store.Add($signer) } }; $store.Close()
    $setup = Start-Process (Join-Path $cable 'VBCABLE_Setup_x64.exe') '-i -h' -PassThru; if (-not $setup.WaitForExit(60000)) { $setup | Stop-Process -Force }
    Start-Service audiosrv -ErrorAction SilentlyContinue; Start-Sleep -Seconds 4
  } catch { Say "sound: $_" }
}
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ILevel { int a(); int b(); int c(); int d(); int SetScalar(float level, IntPtr of); int f(); int GetScalar(out float level); int h(); int i(); int j(); int k(); int SetMute(bool mute, IntPtr of); int GetMute(out bool mute); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IPlayer { int Activate(ref Guid id, int how, IntPtr none, [MarshalAs(UnmanagedType.IUnknown)] out object it); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IPlayers { int a(); int GetDefault(int flow, int role, out IPlayer one); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Players { }
public static class Loud {
  static ILevel Now() { IPlayer one; if (((IPlayers)new Players()).GetDefault(0, 0, out one) != 0) return null; var id = typeof(ILevel).GUID; object it; one.Activate(ref id, 23, IntPtr.Zero, out it); return (ILevel)it; }
  public static int Get() { var now = Now(); if (now == null) return -1; float level; now.GetScalar(out level); return (int)Math.Round(level * 100); }
  public static void Set(int level) { Now().SetScalar(level / 100f, IntPtr.Zero); }
}
'@

# Every condition, each with something of its own to do.
# A program that is in front for sure: opened and pressed by its title.
$front = { param([string]$Path) Get-Process charmap, ship, hop -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 700; $one = Start-Process $Path -PassThru; $null = Wait-Until { $one.Refresh(); $one.MainWindowHandle -ne 0 } 15; $at = $Auto::FromHandle($one.MainWindowHandle).Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + 14)); Click; Start-Sleep -Milliseconds 500; $who = Get-Process | Where-Object MainWindowHandle -EQ ([Booki.Hand]::GetForegroundWindow()) | Select-Object -First 1; if ($who.Id -ne $one.Id) { Trouble "game: in front is $($who.ProcessName), and not $Path" }; $one }
Do-Part 'rules' {
  $script:sounds = [Loud]::Get() -ge 0; Say "sound: $(if ($sounds) { "there is a card, at $([Loud]::Get())" } else { 'there is none here: the volume is not tried' })"; if ($sounds) { [Loud]::Set(80) }
  $signs = Join-Path $made 'signs.json'; Put $signs '{}'; $env:BOOKI_SIGNS = $signs; $env:BOOKI_DND = 'off'
  Get-Process notepad, charmap -ErrorAction SilentlyContinue | Stop-Process -Force
  $now = Get-Date; $from = $now.AddMinutes(-2).ToString('HH:mm'); $to = $now.AddHours(2).ToString('HH:mm')
  $script:pins = @($explorer, @{ id = 'clock'; kind = 'widget'; widget = 'clock' })
  $rules = @{
    r1 = @{ on = $true; when = 'headphones'; volume = 30 }; r2 = @{ on = $true; when = 'monitor'; profile = 'Desk' }
    r3 = @{ on = $true; when = 'hours'; from = $from; to = $to; open = 'C:/Windows/System32/charmap.exe'; openName = 'Character Map' }
    r4 = @{ on = $true; when = 'battery'; battery = 20; theme = 'light' }; r5 = @{ on = $true; when = 'game'; pause = $true } }
  $profiles = Join-Path $data 'profiles'; $null = New-Item -ItemType Directory -Force $profiles
  $desk = @{ pinned = @($explorer, @{ id = 'weather'; kind = 'widget'; widget = 'weather' }, @{ id = 'notes'; kind = 'widget'; widget = 'notes' }); theme = 'dark'; autoHideMode = 'off'; captureVisible = $true; onboarded = $true; seenVersion = $version; settingsRev = 12; language = 'en'; rules = $rules; lastProfile = 'Desk' }
  $desk | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $profiles 'Desk.json') -Encoding utf8NoBOM
  # A song that says by itself, in the title of its window, whether it sounds.
  $wav = Join-Path $made 'song.wav'; $long = 8000 * 90; $file = [IO.BinaryWriter]::new([IO.File]::Create($wav)); $file.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $file.Write([int](36 + $long)); $file.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $file.Write([int]16); $file.Write([int16]1); $file.Write([int16]1); $file.Write([int]8000); $file.Write([int]8000); $file.Write([int16]1); $file.Write([int16]8); $file.Write([Text.Encoding]::ASCII.GetBytes('data')); $file.Write([int]$long)
  $wave = [byte[]]::new($long); for ($n = 0; $n -lt $long; $n++) { $wave[$n] = 128 + [int](($n % 40) -ge 20) * 12 }; $file.Write($wave); $file.Close()
  Set-Content (Join-Path $made 'song.html') '<title>starting</title><audio id=a src=song.wav autoplay loop controls></audio><script>a.onplay=()=>document.title="it sounds";a.onpause=()=>document.title="it is quiet"</script>' -Encoding ascii
  $edge = @("${env:ProgramFiles(x86)}/Microsoft/Edge/Application/msedge.exe", "$env:ProgramFiles/Google/Chrome/Application/chrome.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
  $null = Start-Process $edge "--no-first-run --no-default-browser-check --autoplay-policy=no-user-gesture-required --user-data-dir=`"$made\web`" --window-size=500,300 --window-position=40,40 `"file:///$($made.Replace('\', '/'))/song.html`""
  $song = { param([string]$Says) [bool](Get-Process msedge, chrome -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like "$Says*" }) }
  Expect { & $song 'it sounds' } 'rules: a song sounds' 40
  # No profile of its own: it has to be there again all the same.
  Use-Booki 'signs' @{ rules = $rules } {
    Expect { Get-Process charmap -ErrorAction SilentlyContinue } 'hours: what it opens is open'; Save-Picture 'signs-hours'
    Put $signs '{"battery":15}'; Expect { (Read-Config).theme -eq 'light' } 'battery: at 15 it is light'; Start-Sleep -Milliseconds 900; Save-Picture 'signs-battery'
    Put $signs '{"battery":15,"charging":true}'; Expect { (Read-Config).theme -eq 'dark' } 'battery: it charges, and it is dark again'
    if ($sounds) {
      Put $signs '{"headphones":true}'; Expect { [Math]::Abs([Loud]::Get() - 30) -le 2 } 'headphones: the volume is 30'; Start-Sleep -Milliseconds 900; Save-Picture 'signs-headphones'
      Put $signs '{}'; Expect { [Math]::Abs([Loud]::Get() - 80) -le 2 } 'headphones: taken off, it is 80 again'
      Put $signs '{"headphones":true}'; $null = Wait-Until { [Math]::Abs([Loud]::Get() - 30) -le 2 }; Start-Sleep -Seconds 1; [Loud]::Set(55); Start-Sleep -Seconds 1
      Put $signs '{}'; Start-Sleep -Seconds 8; if ([Math]::Abs([Loud]::Get() - 55) -gt 2) { Trouble "headphones: a volume put by hand was not left alone, but $([Loud]::Get())" } else { Say 'headphones: a volume put by hand is left alone' }
    }
    Put $signs '{"monitors":2}'; Expect { (Read-Config).lastProfile -eq 'Desk' } 'monitor: the dock is that of the desk'; Start-Sleep -Milliseconds 1500; Save-Picture 'signs-monitor'
    if (-not (Get-Tile 'Note')) { Trouble "monitor: the dock is not the other one: $((Get-Tiles | ForEach-Object Name) -join ' | ')" }
    Put $signs '{}'; Expect { (Read-Config).lastProfile -eq 'My dock' } 'monitor: unplugged, the dock is that of before'; Start-Sleep -Milliseconds 1500; Save-Picture 'signs-monitor-back'; if ((Get-Tile 'Note') -or @((Read-Config).pinned).Count -ne 2) { Trouble "monitor: the dock of before did not come back: $((Get-Tiles | ForEach-Object Name) -join ' | ')" }
    if (@(Get-Process charmap -ErrorAction SilentlyContinue).Count -ne 1) { Trouble "hours: it is open $(@(Get-Process charmap -ErrorAction SilentlyContinue).Count) times" }
    # What is played: one in the folder of a shop.
    $game = 'C:/Booki games/steamapps/common/Little Ship'; $null = New-Item -ItemType Directory -Force $game
    # A game of nothing: a window. Windows' own programs do not open away from where they are.
    $says = Join-Path $made 'ship.ps1'; Set-Content $says @'
param($To)
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputType WindowsApplication -OutputAssembly $To -TypeDefinition 'public static class Ship { [System.STAThread] public static void Main() { var one = new System.Windows.Forms.Form(); one.Text = "Little Ship"; one.StartPosition = System.Windows.Forms.FormStartPosition.Manual; one.Left = 420; one.Top = 60; one.Width = 420; one.Height = 300; System.Windows.Forms.Application.Run(one); } }'
'@
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File $says "$game/ship.exe"
    if (-not (Test-Path "$game/ship.exe")) { Trouble 'game: there is no game to try with' }
    if (-not (& $song 'it sounds')) { Trouble 'game: the song did not sound before' }
    $ship = & $front (Join-Path $game 'ship.exe')
    Expect { & $song 'it is quiet' } 'game: the song stops by itself'; Start-Sleep -Milliseconds 600; Save-Picture 'signs-game'; $ship | Stop-Process -Force
  }
  # One that only Windows knows, by its own list.
  $hop = 'C:\Booki games\hop.exe'; Copy-Item 'C:/Booki games/steamapps/common/Little Ship/ship.exe' $hop -Force; $key = 'HKCU:/System/GameConfigStore/Children/0b00c1aa-0000-4000-8000-000000000001'; $null = New-Item -Force $key; $null = New-ItemProperty $key 'MatchedExeFullPath' -Value $hop.ToUpper() -Force
  Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force
  Use-Booki 'played' @{ rules = @{ r1 = @{ on = $true; when = 'game'; theme = 'light' } } } {
    $plain = & $front 'C:/Windows/System32/charmap.exe'; Start-Sleep -Seconds 9
    if ((Read-Config).theme -ne 'dark') { Trouble 'game: a program that is not one was taken for it' } else { Say 'game: another program is not one' }; $plain | Stop-Process -Force
    $ship = & $front $hop
    Expect { (Read-Config).theme -eq 'light' } "game: one that is on Windows' own list"; $ship | Stop-Process -Force
  }
  Remove-Item $key -Recurse -Force; Get-Process msedge, chrome -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Remove-Item Env:BOOKI_SIGNS, Env:BOOKI_DND; Remove-Item $profiles -Recurse -Force
}

# The real OpenRGB, the one that Booki installs, with lights that go by the network to a listener: what they get is what they would shine with.
Do-Part 'lights' {
  $one = Get-Content (Join-Path $PSScriptRoot '../data/plugin-catalog.json') | ConvertFrom-Json | ForEach-Object { $_ } | Where-Object id -EQ 'openrgb'
  $zip = Join-Path $made $one.asset; foreach ($try in 1..6) { try { Invoke-WebRequest $one.url -OutFile $zip -UserAgent 'Mozilla/5.0'; break } catch { Say "lights: $($_.Exception.Message)"; Start-Sleep -Seconds 20 } }; if ((Get-FileHash $zip).Hash -ne $one.sha256) { throw 'OpenRGB is not the one of the catalog' }
  Expand-Archive $zip (Join-Path $made 'openrgb') -Force; $exe = Get-ChildItem (Join-Path $made 'openrgb') -Recurse -Filter OpenRGB.exe | Select-Object -First 1; $env:PATH = "$($exe.DirectoryName);$env:PATH"; Say "lights: OpenRGB $($one.tag)"
  $home2 = Join-Path $env:APPDATA 'OpenRGB'; $null = New-Item -ItemType Directory -Force $home2
  @{ E131Devices = @{ devices = @(@{ name = 'Strip'; ip = '127.0.0.1'; num_leds = 4; start_universe = 1; start_channel = 1; keepalive_time = 0; type = 'LINEAR'; rgb_order = 'RGB' }) }; Detectors = @{ initial_detection_delay_ms = 0 } } | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $home2 'OpenRGB.json') -Encoding utf8NoBOM
  $seen = Join-Path $made 'shines.txt'; Set-Content $seen '' -Encoding ascii
  $listens = Start-Job -ArgumentList $seen { param($Seen) $door = [Net.Sockets.UdpClient]::new(5568); $from = [Net.IPEndPoint]::new([Net.IPAddress]::Any, 0); $was = ''; while ($true) { $got = $door.Receive([ref]$from); if ($got.Length -gt 129) { $now = '{0:X2}{1:X2}{2:X2}' -f $got[126], $got[127], $got[128]; if ($now -ne $was) { Add-Content $Seen "$([DateTime]::Now.ToString('HH:mm:ss.fff')) $now"; $was = $now } } } }
  Start-Sleep -Seconds 3; $shines = { $last = Get-Content $seen -ErrorAction SilentlyContinue | Where-Object { $_ } | Select-Object -Last 1; if ($last) { $last.Split(' ')[1] } }
  foreach ($profile in @(@('Night: red', 'FF0000'), @('Sea', '0000FF'))) {
    $save = Start-Process $exe.FullName "--noautoconnect --mode direct --color $($profile[1]) --save-profile `"$($profile[0])`"" -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out "openrgb-$($profile[1]).txt"); if (-not $save.WaitForExit(60000)) { $save | Stop-Process -Force; Trouble 'lights: OpenRGB did not end after saving' }
  }
  Say "lights: OpenRGB keeps $((Get-ChildItem $home2 -Recurse -File | ForEach-Object { $_.FullName.Substring($home2.Length + 1) }) -join ' | '); it shone with $((Get-Content $seen | Where-Object { $_ }) -join ', ')"
  $script:pins = @($explorer, @{ id = 'notepad'; kind = 'app'; name = 'Notepad'; path = 'C:/Windows/System32/notepad.exe' }, @{ id = 'lamps'; kind = 'widget'; widget = 'lighting' })
  Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
  $rule = @{ r1 = @{ on = $true; when = 'app'; app = 'C:/Windows/System32/notepad.exe'; appName = 'Notepad'; lights = 'Night: red' } }
  foreach ($way in 'shut', 'open') {
    if ($way -eq 'open') { $server = Start-Process $exe.FullName '--server --noautoconnect' -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $Out 'openrgb-server.txt'); Start-Sleep -Seconds 8 }
    Use-Booki "lights-$way" @{ rules = $rule } {
      $open = { $tile = Get-Tile 'Light*'; if (-not $tile) { Trouble "lights: nothing on the dock is called so: $((Get-Tiles | ForEach-Object Name) -join ' | ')"; return }; if (-not (Get-Windows 'BookiPanel')) { Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 200; Click }; Start-Sleep -Milliseconds 1800 }
      & $open; Save-Picture "lights-$way"; $names = @(Read-Names); foreach ($want in 'Night: red', 'Sea') { if (-not ($names -like "$want*")) { Trouble "lights, ${way}: $want is not there: $($names -join ' | ')" } }
      Click-Named 'Night: red*'; Expect { (& $shines) -eq 'FF0000' } "lights, ${way}: the night is red" 30; Start-Sleep -Seconds 1; & $open; Click-Named 'Sea*'; Expect { (& $shines) -eq '0000FF' } "lights, ${way}: the sea is blue" 30; Start-Sleep -Seconds 1; & $open
      Click-Named 'Lights off'; Expect { (& $shines) -eq '000000' } "lights, ${way}: they are out" 30; Start-Sleep -Seconds 1; Send-Keys '{ESC}'
      $null = Start-Process notepad; Expect { (& $shines) -eq 'FF0000' } "lights, ${way}: with Notepad open they are red" 30
      Start-Sleep -Seconds 3; Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force; Expect { (& $shines) -eq '000000' } "lights, ${way}: without it they are out again" 30
    }
    if ($server) { $server | Stop-Process -Force -ErrorAction SilentlyContinue }
  }
  Say "lights: all that shone: $((Get-Content $seen | Where-Object { $_ }) -join ', ')"; $listens | Stop-Job -PassThru | Remove-Job -Force
}

# The real OpenLogi, with no mouse of Logitech: what it answers is understood, and Booki goes on by itself.
Do-Part 'logi' {
  $setup = Join-Path $made 'openlogi-setup'; $got = Invoke-WebRequest 'https://openlogi.org/download/windows' -OutFile $setup -PassThru -UserAgent 'Mozilla/5.0'; $kind = [IO.File]::ReadAllBytes($setup)[0..1]; Say "logi: $((Get-Item $setup).Length) bytes, $($got.Headers['Content-Type'])"
  if ($kind[0] -eq 0x4D) { Rename-Item $setup "$setup.exe"; $go = Start-Process "$setup.exe" '/S /VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -PassThru } elseif ($kind[0] -eq 0xD0) { Rename-Item $setup "$setup.msi"; $go = Start-Process msiexec "/i `"$setup.msi`" /qn" -PassThru } else { throw 'what came is no installer' }
  if (-not $go.WaitForExit(90000)) { $go | Stop-Process -Force; Say 'logi: its installer did not end' }
  $cli = Get-ChildItem "$env:LOCALAPPDATA/Programs", $env:ProgramFiles -Recurse -Filter 'openlogi*.exe' -ErrorAction SilentlyContinue; Say "logi: installed $(($cli | ForEach-Object FullName) -join ' | ')"
  $usual = "$env:LOCALAPPDATA/Programs/OpenLogi/bin/openlogi.exe"; if (-not (Test-Path $usual)) { Trouble "logi: it is not where Booki looks for it" ; $usual = ($cli | Where-Object Name -CEQ 'openlogi.exe' | Select-Object -First 1).FullName }
  foreach ($ask in 'devices', 'dpi --device mouse-1') { Say "logi: api $ask says $((& $usual api @($ask.Split(' ')) 2>&1 | Out-String).Trim())" }
  # With its agent there, as whoever has it installed.
  $agent = Start-Process (Join-Path (Split-Path (Split-Path $usual)) 'openlogi-agent.exe') -PassThru; Start-Sleep -Seconds 6; Say "logi: its agent $(if ($agent.HasExited) { "ended with $($agent.ExitCode)" } else { 'is there' }); api devices says $((& $usual api devices 2>&1 | Out-String).Trim())"
  $script:pins = @($explorer, @{ id = 'devices'; kind = 'widget'; widget = 'devices' })
  Use-Booki 'logi' @{} { Start-Sleep -Seconds 5; $tile = Get-Tile 'Devices'; Point-At $tile.X $tile.Y; Click; Start-Sleep -Seconds 5; Save-Picture 'logi'; Say "logi: Booki says $((@(Read-Names)) -join ' | ')" }
  $agent | Stop-Process -Force -ErrorAction SilentlyContinue
}
