# Whether files have the signature of Windows they should: whole, and of whom
# is expected. Without -Certificate, Windows has to trust it too.
[CmdletBinding()]
param([Parameter(Mandatory)][string[]]$Files, [string]$Publisher = 'SignPath Foundation', [string]$Certificate)
$ErrorActionPreference = 'Stop'
$all = @(Get-ChildItem $Files -File); if (-not $all) { throw "There is nothing to look at: $Files" }
foreach ($file in $all) {
  $has = Get-AuthenticodeSignature $file.FullName
  if (-not $has.SignerCertificate) { throw "$($file.Name) is not signed." }
  if ($has.Status -eq 'HashMismatch') { throw "$($file.Name) was changed after it was signed." }
  if ($Certificate) { if ($has.SignerCertificate.Thumbprint -ne $Certificate) { throw "$($file.Name) is signed by somebody else." } }
  else {
    if ($has.Status -ne 'Valid') { throw "$($file.Name): Windows does not trust its signature ($($has.Status))." }
    if ($has.SignerCertificate.GetNameInfo('SimpleName', $false) -ne $Publisher) { throw "$($file.Name) is signed by $($has.SignerCertificate.Subject)." }
    if (-not $has.TimeStamperCertificate) { throw "$($file.Name) has no time, and would stop being trusted with its certificate." }
  }
  "$($file.Name): $($has.SignerCertificate.Subject)"
}
