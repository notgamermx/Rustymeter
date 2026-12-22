# Builds a portable Rustymeter app folder + zip (and setup.exe if Inno Setup is installed) in .\dist
param(
    [string]$Version = "0.2.0"
)
$ErrorActionPreference = 'Stop'
cargo build --workspace --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$out = Join-Path $PSScriptRoot 'dist\Rustymeter'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force -Path $out, "$out\Plugins" | Out-Null

Copy-Item target\release\Rustymeter.exe, target\release\SkinInstaller.exe, target\release\rustymeter.dll $out
Copy-Item Language "$out\Language" -Recurse
New-Item -ItemType Directory -Force -Path "$out\Defaults" | Out-Null
Copy-Item Build\Skins "$out\Defaults\Skins" -Recurse
Copy-Item README.md $out

$zip = Join-Path $PSScriptRoot "dist\Rustymeter-$Version-win-x64.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "App folder: $out"
Write-Host "Zip:        $zip"

$isccCandidates = @(
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}
if ($iscc) {
    & $iscc "/DMyAppVersion=$Version" (Join-Path $PSScriptRoot 'installer\Rustymeter.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
    Write-Host "Installer:  $(Join-Path $PSScriptRoot "dist\Rustymeter-$Version-setup.exe")"
}
