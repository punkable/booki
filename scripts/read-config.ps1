# The settings are encrypted on the disk, for this Windows user and with a key of Booki's own that is in the
# Credential Manager. The tests of Windows open them as Booki does: what they read is what is really kept.
Add-Type -Namespace Booki -Name Open -MemberDefinition @'
[System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)] public struct Blob { public int Size; public System.IntPtr Data; }
[System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential, CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public struct Cred { public int Flags; public int Type; public string Target; public string Comment; public long Written; public int Size; public System.IntPtr Data; public int Persist; public int Count; public System.IntPtr Attributes; public string Alias; public string User; }
[System.Runtime.InteropServices.DllImport("advapi32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, SetLastError = true)] static extern bool CredReadW(string target, int type, int flags, out System.IntPtr cred);
[System.Runtime.InteropServices.DllImport("advapi32.dll")] static extern void CredFree(System.IntPtr cred);
[System.Runtime.InteropServices.DllImport("crypt32.dll", SetLastError = true)] static extern bool CryptUnprotectData(ref Blob data, System.IntPtr name, ref Blob entropy, System.IntPtr none, System.IntPtr prompt, int flags, out Blob result);
[System.Runtime.InteropServices.DllImport("kernel32.dll")] static extern System.IntPtr LocalFree(System.IntPtr data);
static Blob Put(byte[] bytes) { var one = new Blob { Size = bytes.Length, Data = System.Runtime.InteropServices.Marshal.AllocHGlobal(System.Math.Max(1, bytes.Length)) }; System.Runtime.InteropServices.Marshal.Copy(bytes, 0, one.Data, bytes.Length); return one; }
public static byte[] Data(byte[] shut, byte[] with) {
  Blob data = Put(shut), key = Put(with), open;
  try { if (!CryptUnprotectData(ref data, System.IntPtr.Zero, ref key, System.IntPtr.Zero, System.IntPtr.Zero, 1, out open)) return null; var bytes = new byte[open.Size]; System.Runtime.InteropServices.Marshal.Copy(open.Data, bytes, 0, open.Size); LocalFree(open.Data); return bytes; }
  finally { System.Runtime.InteropServices.Marshal.FreeHGlobal(data.Data); System.Runtime.InteropServices.Marshal.FreeHGlobal(key.Data); }
}
public static byte[] Kept(string name) {
  System.IntPtr found; if (!CredReadW(name, 1, 0, out found)) return null;
  var one = (Cred)System.Runtime.InteropServices.Marshal.PtrToStructure(found, typeof(Cred)); var bytes = new byte[one.Size]; System.Runtime.InteropServices.Marshal.Copy(one.Data, bytes, 0, one.Size); CredFree(found); return bytes;
}
'@
# Use the official data directory only on a fresh hosted runner.
$TestBooki = 'Booki Dev'
if ($env:BOOKI_EDITION -eq 'booki') {
  if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Official tests need a disposable hosted runner' }
  $TestBooki = 'Booki'
}
function Read-Sealed([string]$Path, [string]$Of = "$($TestBooki.Replace(' ',''))/Files") {
  $all = $null; foreach ($try in 1..5) { try { $all = [IO.File]::ReadAllBytes($Path); break } catch { Start-Sleep -Milliseconds 80 } }
  if (-not $all) { return '' }
  $utf = [Text.Encoding]::UTF8; $mark = $utf.GetBytes("booki-dpapi-v1`n"); $own = $utf.GetBytes('booki2:'); $lock = $utf.GetBytes('booki1:')
  if ($all.Length -lt $mark.Length -or $utf.GetString($all, 0, $mark.Length) -ne "booki-dpapi-v1`n") { return $utf.GetString($all).TrimStart([char]0xFEFF) }
  $body = $all[$mark.Length..($all.Length - 1)]; $with = [byte[]]@()
  if ($utf.GetString($body, 0, $own.Length) -eq 'booki2:') {
    $body = $body[$own.Length..($body.Length - 1)]; $kept = [Booki.Open]::Kept($Of)
    if (-not $kept) { throw "Booki's own key ($Of) is not in the Credential Manager" }
    $with = [Booki.Open]::Data([byte[]]$kept[$lock.Length..($kept.Length - 1)], $utf.GetBytes($Of))
  }
  $open = [Booki.Open]::Data([byte[]]$body, [byte[]]$with); if (-not $open) { throw "$Path could not be opened" }
  $utf.GetString($open)
}
function Test-Sealed([string]$Path) { $all = [IO.File]::ReadAllBytes($Path); $all.Length -gt 15 -and [Text.Encoding]::UTF8.GetString($all, 0, 14) -eq 'booki-dpapi-v1' }
