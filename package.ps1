# Builds a portable Rustymeter app folder + zip in .\dist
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

$zip = Join-Path $PSScriptRoot 'dist\Rustymeter-0.1.0-win-x64.zip'
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "App folder: $out"
Write-Host "Zip:        $zip"
