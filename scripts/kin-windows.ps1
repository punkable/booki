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
