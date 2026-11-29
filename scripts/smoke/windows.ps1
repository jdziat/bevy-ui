# GUI smoke test on a real Windows machine (a CI runner has a desktop session): the OS reads work, the apps open a window and draw.
$ErrorActionPreference = "Continue"
$root = Resolve-Path "$PSScriptRoot/../.."
$ex = "$root/target/debug/examples"
$out = if ($env:SMOKE_OUT) { $env:SMOKE_OUT } else { Join-Path $env:RUNNER_TEMP "bevy-ui-smoke" }
Remove-Item -Recurse -Force $out -ErrorAction SilentlyContinue; New-Item -ItemType Directory $out | Out-Null
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "ok    $name" } else { Write-Host "FAIL  $name"; $script:fails++ } }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

$os = & "$ex/theme.exe" os 2>&1 | Out-String
Write-Host $os
Check "the OS read says light or dark" ($os -match "prefers_dark=Some")
Check "the OS accent read ran" ($os -match "accent=(Some|None)")

foreach ($app in "hello", "shell", "gallery") {
  $cfg = Join-Path $out "cfg-$app"; New-Item -ItemType Directory $cfg | Out-Null
  $env:BEVY_UI_CONFIG_DIR = $cfg
  $p = Start-Process -FilePath "$ex/$app.exe" -PassThru -RedirectStandardError (Join-Path $out "$app.err") -RedirectStandardOutput (Join-Path $out "$app.log")
  Start-Sleep -Seconds 25
  Check "$app is still running after 25 s" (-not $p.HasExited)
  $png = Join-Path $out "$app.png"
  try {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
    $bmp.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
  } catch { Write-Host "capture failed: $_" }
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
  $size = if (Test-Path $png) { (Get-Item $png).Length } else { 0 }
  Check "$app drew something (screen capture $size bytes)" ($size -gt 60000)
  $panics = (Select-String -Path (Join-Path $out "$app.err"), (Join-Path $out "$app.log") -Pattern "panicked" -ErrorAction SilentlyContinue | Measure-Object).Count
  Check "$app ran without a panic" ($panics -eq 0)
}
exit $fails
