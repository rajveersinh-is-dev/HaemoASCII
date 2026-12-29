param(
    [string]$Version = "0.1.0"
)
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root "dist"
$stage = Join-Path $dist "HaemoASCII-$Version-win-x64"
$zip = Join-Path $dist "HaemoASCII-$Version-win-x64.zip"

Write-Host "Building HaemoASCII release binary..."
Push-Location $root
try {
    cargo build --release --bin haemoascii
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    if (Test-Path $zip) { Remove-Item -Force $zip }
    New-Item -ItemType Directory -Force -Path $stage | Out-Null

    Copy-Item "target\release\haemoascii.exe" -Destination $stage
    Copy-Item "README.md","LICENSE","CHANGELOG.md" -Destination $stage -ErrorAction SilentlyContinue

    Compress-Archive -Path "$stage\*" -DestinationPath $zip -CompressionLevel Optimal
    $hash = (Get-FileHash -Path $zip -Algorithm SHA256).Hash.ToLower()
    "$hash  $(Split-Path -Leaf $zip)" | Set-Content -Path "$zip.sha256"

    $binSizeMB = [math]::Round((Get-Item "target\release\haemoascii.exe").Length / 1MB, 2)
    $zipSizeMB = [math]::Round((Get-Item $zip).Length / 1MB, 2)
    Write-Host "Packaged: $zip ($zipSizeMB MB, exe: $binSizeMB MB)"
    Write-Host "SHA-256:  $hash"
} finally {
    Pop-Location
}
