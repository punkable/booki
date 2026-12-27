# Programs of others that Booki asks and tells things to: made up here, each
# answering as the real one does, so that what is seen is what would be.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Program, [string]$Out = 'bar')
. (Join-Path $PSScriptRoot 'read-config.ps1')
. (Join-Path $PSScriptRoot 'hand-windows.ps1')
$pins = @(@{ id = 'explorer'; kind = 'app'; name = 'Explorer'; path = 'C:/Windows/explorer.exe' }, @{ id = 'devices'; kind = 'widget'; widget = 'devices' })
$made = Join-Path $env:TEMP 'Booki kin'; $null = New-Item -ItemType Directory -Force $made
function Find-Cell([string]$Name) { foreach ($window in Get-Windows 'BookiPanel') { foreach ($one in $window.FindAll('Descendants', $everything)) { if ($one.Current.Name -like $Name) { return $one } } } }

# OpenLogi, by its command line. It writes down what it was asked.
$answer = { param($data) @{ schema_version = 1; ok = $true; data = $data } | ConvertTo-Json -Depth 8 -Compress }
$no = @{ schema_version = 1; ok = $false; error = @{ code = 'unsupported_feature'; message = 'no' } } | ConvertTo-Json -Compress
Set-Content (Join-Path $made 'devices.json') (& $answer @{ inventory = 'ready'; devices = @(
  @{ id = 'mouse-1'; name = 'MX Master 3S'; kind = 'mouse'; online = $true; battery = @{ percentage = 72; level = 'good'; status = 'discharging' }; capabilities = $null; light_capabilities = $null },
  @{ id = 'keys-1'; name = 'MX Keys S'; kind = 'keyboard'; online = $true; battery = @{ percentage = 18; level = 'low'; status = 'charging' }; capabilities = $null; light_capabilities = $null },
  @{ id = $null; name = 'M720 Triathlon'; kind = 'mouse'; online = $false; battery = $null; capabilities = $null; light_capabilities = $null }) }) -Encoding ascii
Set-Content (Join-Path $made 'dpi.json') (& $answer @{ device = 'mouse-1'; current = 1200; supported = @(200, 400, 800, 1000, 1200, 1400, 1600, 2000, 4000, 8000) }) -Encoding ascii
Set-Content (Join-Path $made 'smartshift.json') (& $answer @{ device = 'mouse-1'; mode = 'ratchet'; auto_disengage = 16 }) -Encoding ascii
Set-Content (Join-Path $made 'report-rate.json') (& $answer @{ device = 'mouse-1'; current = 125; supported = @(125) }) -Encoding ascii
Set-Content (Join-Path $made 'easy-switch.json') (& $answer @{ device = 'mouse-1'; current_channel = 2; channels = @(@{ channel = 1; paired = $true; name = 'Laptop'; os = 'macos' }, @{ channel = 2; paired = $true; name = 'Desk'; os = 'windows' }, @{ channel = 3; paired = $false }) }) -Encoding ascii
Set-Content (Join-Path $made 'no.json') $no -Encoding ascii
$asked = Join-Path $made 'asked.txt'; Remove-Item $asked -ErrorAction SilentlyContinue
Set-Content (Join-Path $made 'openlogi.cmd') "@echo off`r`necho %*>> `"$asked`"`r`nif `"%2`"==`"devices`" goto say`r`nif not `"%4`"==`"mouse-1`" goto no`r`n:say`r`ntype `"$made\%2.json`"`r`nexit /b 0`r`n:no`r`ntype `"$made\no.json`"`r`nexit /b 1" -Encoding ascii
$env:BOOKI_OPENLOGI = Join-Path $made 'openlogi.cmd'
Use-Booki 'logi' @{} {
  $tile = $null; foreach ($try in 1..20) { $tile = Get-Tile 'Devices'; if ($tile -and (Get-Content $asked -ErrorAction SilentlyContinue)) { break }; Start-Sleep -Milliseconds 500 }
  Start-Sleep -Seconds 4; Point-At $tile.X $tile.Y; Click; Start-Sleep -Seconds 5; Save-Picture 'logi'
  $names = foreach ($window in Get-Windows 'BookiPanel') { foreach ($one in $window.FindAll('Descendants', $everything)) { $one.Current.Name } }
  foreach ($want in 'MX Master 3S', 'MX Keys S', '*72%*', '*18%*', '*1200 DPI*125 Hz*') { if (-not ($names | Where-Object { $_ -like $want })) { Trouble "logi: nothing says $want" } }
  Say "logi: $(($names | Where-Object { $_ }) -join ' | ')"
  Click-Named 'MX Master 3S'; Start-Sleep -Milliseconds 900; Save-Picture 'logi-open'
  Click-Named 'Faster'; Start-Sleep -Milliseconds 1500; Click-Named 'Free'; Start-Sleep -Milliseconds 1500; Save-Picture 'logi-changed'
  $told = Get-Content $asked; foreach ($want in '*dpi --device mouse-1 --set 1400 --save*', '*smartshift --device mouse-1 --mode free --save*') { if (-not ($told | Where-Object { $_ -like $want })) { Trouble "logi: it was not told $want" } }
  Say "logi: asked $($told.Count) times"
}
Remove-Item Env:BOOKI_OPENLOGI

# A folder of the downloads: whole when it opens, each thing in its place, and a
# double click goes into one folder and not two.
$downloads = Join-Path $made 'Downloads'; Remove-Item $downloads -Recurse -Force -ErrorAction SilentlyContinue
$set = Join-Path $downloads 'Set'; $null = New-Item -ItemType Directory -Force $set
foreach ($n in 1..30) { Set-Content (Join-Path $downloads "Report $n.pdf") 'x'; Set-Content (Join-Path $set "Page $n.txt") 'x' }
foreach ($name in 'Alpha', 'Beta', 'Gamma') { $null = New-Item -ItemType Directory -Force (Join-Path $set $name); Set-Content (Join-Path $set "$name/Inside $name.txt") 'x' }
(Get-Item $set).LastWriteTime = (Get-Date).AddMinutes(-5); foreach ($n in 1..15) { (Get-Item (Join-Path $downloads "Report $n.pdf")).LastWriteTime = (Get-Date).AddDays(-3) }
$pins = @(@{ id = 'explorer'; kind = 'app'; name = 'Explorer'; path = 'C:/Windows/explorer.exe' }, @{ id = 'down'; kind = 'folder'; name = 'Downloads'; path = $downloads }, @{ id = 'clips'; kind = 'widget'; widget = 'clipboard' })
function Read-Names { foreach ($window in Get-Windows 'BookiPanel') { foreach ($one in $window.FindAll('Descendants', $everything)) { if ($one.Current.Name) { $one.Current.Name } } } }
Use-Booki 'folder' @{} {
  $tile = Get-Tile 'Downloads'; Point-At $tile.X $tile.Y; Start-Sleep -Milliseconds 700; Click
  foreach ($n in 1..4) { Start-Sleep -Milliseconds 60; Save-Picture "folder-$n" }
  $names = @(Read-Names); $first = @($names | Where-Object { $_ -eq 'Set' -or $_ -like 'Report*' })[0]
  if ($first -ne 'Set') { Trouble "folder: the folder of today is not the first, but $first" }
  $cell = Find-Cell 'Set'; $at = $cell.Current.BoundingRectangle; Point-At ([int]($at.X + 60)) ([int]($at.Y + $at.Height / 2)); Start-Sleep -Milliseconds 200
  Click; Start-Sleep -Milliseconds 140; Click
  foreach ($n in 1..4) { Start-Sleep -Milliseconds 60; Save-Picture "inside-$n" }
  Start-Sleep -Milliseconds 700; $names = @(Read-Names); Save-Picture 'inside'
  $order = @($names | Where-Object { $_ -in 'Alpha', 'Beta', 'Gamma' -or $_ -like 'Page*' }) | Select-Object -First 4
  if (($order -join ',') -ne 'Alpha,Beta,Gamma,Page 1.txt') { Trouble "folder: inside it is $($order -join ',')" }
  Say "folder: inside it is $($order -join ', ')"
  if (Get-Process notepad -ErrorAction SilentlyContinue) { Trouble 'folder: a double click opened a file' }
}
Use-Booki 'clips' @{} {
  Set-Clipboard 'The first thing'; Start-Sleep -Seconds 1; Set-Clipboard 'https://example.com/a'; Start-Sleep -Seconds 1; Set-Clipboard 'The last thing'; Start-Sleep -Seconds 2
  $tile = Get-Tile 'Clipboard'; Point-At $tile.X $tile.Y; Click; Start-Sleep -Milliseconds 1200; Save-Picture 'clips'
  $keys = foreach ($window in Get-Windows 'BookiPanel') { foreach ($one in $window.FindAll('Descendants', $everything)) { if ($one.Current.Name -eq 'Copy') { $one } } }
  if (@($keys).Count -ne 3) { Trouble "clips: $(@($keys).Count) buttons to copy" }
  $at = @($keys)[-1].Current.BoundingRectangle; Point-At ([int]($at.X + $at.Width / 2)) ([int]($at.Y + $at.Height / 2)); Click; Start-Sleep -Milliseconds 350; Save-Picture 'clips-copied'
  if ((Get-Clipboard) -ne 'The first thing') { Trouble "clips: it copied $(Get-Clipboard)" } else { Say 'clips: the first thing is copied again' }
  if (-not (@(Read-Names) -contains 'Copied')) { Trouble 'clips: it does not say that it was copied' }
}
