# The way of a release with a certificate of Windows, with one made here for the
# test: what is inside is signed, then what wraps it, and it is installed and
# taken off. Leaves what it saw in bar/did.txt.
[CmdletBinding()]
param([string]$Target = 'x86_64-pc-windows-msvc', [string]$Out = 'bar')
$ErrorActionPreference = 'Stop'; $null = New-Item -ItemType Directory -Force $Out
function Say([string]$What) { $What | Tee-Object -Append (Join-Path $Out 'did.txt') }
function Run([scriptblock]$What) { & $What; if ($LASTEXITCODE) { throw "It ended with $LASTEXITCODE" } }
$look = Join-Path $PSScriptRoot 'check-signature.ps1'; $version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$mine = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Booki test' -CertStoreLocation Cert:\CurrentUser\My; $own = $mine.Thumbprint
try {
  Run { node scripts/package.mjs --target $Target --parts dist/parts }
  $parts = @(Get-ChildItem dist/parts/x64/*.exe); if ($parts.Count -ne 2) { throw "There are $($parts.Count) parts." }
  foreach ($part in $parts) {
    $about = $part.VersionInfo; Say "$($part.Name): $($about.ProductName) $($about.ProductVersion), $($about.CompanyName)"
    if ($about.ProductName.Trim() -ne 'Booki' -or $about.ProductVersion.Trim() -ne $version -or $about.CompanyName.Trim() -ne 'Booki') { throw "$($part.Name) does not say what it is, and would not be signed." }
    $null = Set-AuthenticodeSignature $part.FullName $mine -HashAlgorithm SHA256
  }
  & $look -Files $parts.FullName -Certificate $own | ForEach-Object { Say $_ }
  Run { node scripts/package.mjs --target $Target --from dist/parts }
  $setup = (Get-ChildItem "app/target/$Target/release/bundle/nsis/*-setup.exe").FullName; $null = Set-AuthenticodeSignature $setup $mine -HashAlgorithm SHA256
  & $look -Files $setup -Certificate $own | ForEach-Object { Say $_ }
  # A byte that is not the one that was signed is seen.
  $other = Join-Path $env:TEMP 'other-setup.exe'; $bytes = [IO.File]::ReadAllBytes($setup); $bytes[4096] = $bytes[4096] -bxor 1; [IO.File]::WriteAllBytes($other, $bytes)
  $seen = $false; try { $null = & $look -Files $other -Certificate $own } catch { $seen = $true }; if (-not $seen) { throw 'A changed installer passed for a good one.' }; Say 'a changed installer is seen'
  Start-Process $setup '/S' -Wait; $there = Join-Path $env:LOCALAPPDATA 'Booki'
  & $look -Files (Join-Path $there 'booki-dock.exe'), (Join-Path $there 'uninstall.exe') -Certificate $own | ForEach-Object { Say "installed: $_" }
  $open = Start-Process (Join-Path $there 'booki-dock.exe') -PassThru; Start-Sleep -Seconds 8; if ($open.HasExited) { throw 'It does not stay open.' }; Say 'it opens'
  $open | Stop-Process -Force; Start-Sleep -Seconds 1
  Start-Process (Join-Path $there 'uninstall.exe') '/S' -Wait; foreach ($wait in 1..40) { if (-not (Test-Path (Join-Path $there 'booki-dock.exe'))) { break }; Start-Sleep -Milliseconds 500 }
  if (Test-Path (Join-Path $there 'booki-dock.exe')) { throw 'The signed uninstaller does not take it off.' }; Say 'its signed uninstaller takes it off'
} catch { "$_" | Out-File -Append (Join-Path $Out 'trouble.txt'); throw } finally { Remove-Item "Cert:\CurrentUser\My\$own" -ErrorAction SilentlyContinue }
