# Which window a click would reach in and around the bar, and a picture.
param([Parameter(Mandatory)][string]$Program, [string]$Out = 'measure')
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Booki -Name Hit -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
[StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point at);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, IntPtr name);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect at);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, System.Text.StringBuilder name, int most);
'@
function Get-Hit([int]$X, [int]$Y) {
  $at = [Booki.Hit+Point]::new(); $at.X = $X; $at.Y = $Y
  $name = [System.Text.StringBuilder]::new(200)
  $null = [Booki.Hit]::GetClassName([Booki.Hit]::WindowFromPoint($at), $name, 200)
  $name.ToString()
}
foreach ($way in 'region', 'layered') {
  $env:BOOKI_WAY = $way
  $running = Start-Process -FilePath $Program -PassThru
  Start-Sleep -Seconds 5
  $rect = [Booki.Hit+Rect]::new()
  $null = [Booki.Hit]::GetWindowRect([Booki.Hit]::FindWindow('BookiNativeDock', [IntPtr]::Zero), [ref]$rect)
  $middle = [int](($rect.L + $rect.R) / 2)
  "$way window $($rect.L),$($rect.T) $($rect.R),$($rect.B): on the bar $(Get-Hit $middle ($rect.B - 40)); above it $(Get-Hit $middle ($rect.T + 20)); at its left $(Get-Hit ($rect.L + 8) ($rect.B - 40))" | Tee-Object -Append (Join-Path $Out 'ways.txt')
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = [System.Drawing.Bitmap]::new($rect.R - $rect.L + 80, $rect.B - $rect.T + 60)
  $on = [System.Drawing.Graphics]::FromImage($image)
  $on.CopyFromScreen([System.Drawing.Point]::new($rect.L - 40, $rect.T - 20), [System.Drawing.Point]::Empty, $image.Size)
  $image.Save((Join-Path $Out "way-$way.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $on.Dispose(); $image.Dispose()
  Stop-Process -Id $running.Id -Force
}
