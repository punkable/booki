# GUI workers must be awaited with a real pipe, just like the Rust launcher.
param(
  [Parameter(Mandatory)][string]$File,
  [Parameter(Mandatory)][ValidateSet("pulso","estudio")][string]$Component,
  [Parameter(Mandatory)][string]$Version
)
$ErrorActionPreference = "Stop"
$info = [System.Diagnostics.ProcessStartInfo]::new()
$info.FileName = (Resolve-Path -LiteralPath $File).Path
$info.Arguments = "--booki-protocol"
$info.UseShellExecute = $false
$info.RedirectStandardOutput = $true
$info.CreateNoWindow = $true
$process = [System.Diagnostics.Process]::Start($info)
try {
  if (-not $process.WaitForExit(5000)) {
    $process.Kill($true)
    throw "Media protocol timeout"
  }
  $reply = $process.StandardOutput.ReadToEnd().Trim()
  if ($process.ExitCode -ne 0 -or $reply -cne "booki-$Component 1 $Version") {
    throw "Media protocol mismatch"
  }
  Write-Host "Verified $reply"
} finally {
  $process.Dispose()
}
