$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    $Target = "x86_64-pc-windows-msvc"
    cargo build --release --locked --target $Target
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $ExePath = Join-Path $Root "target\$Target\release\crewweave.exe"
    if (-not (Test-Path $ExePath)) {
        throw "Expected release binary not found: $ExePath"
    }

    # Verify PE x86_64 (AMD64 = 0x8664) machine type
    $bytes = [System.IO.File]::ReadAllBytes($ExePath)
    $peOffset = [System.BitConverter]::ToInt32($bytes, 0x3C)
    $machine = [System.BitConverter]::ToUInt16($bytes, $peOffset + 4)
    if ($machine -ne 0x8664) {
        throw ("Unexpected PE machine type: 0x{0:X4} (expected 0x8664)" -f $machine)
    }

    $Dist = Join-Path $Root "dist"
    $Stage = Join-Path $Dist "crewweave-windows-x64"
    $Zip = Join-Path $Dist "crewweave-windows-x64.zip"
    $Sums = Join-Path $Dist "SHA256SUMS.txt"

    if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
    if (Test-Path $Zip) { Remove-Item -Force $Zip }
    New-Item -ItemType Directory -Path $Stage -Force | Out-Null

    Copy-Item $ExePath (Join-Path $Stage "crewweave.exe")
    Copy-Item (Join-Path $Root "LICENSE") (Join-Path $Stage "LICENSE")
    Copy-Item (Join-Path $Root "CHANGELOG.md") (Join-Path $Stage "CHANGELOG.md")
    Copy-Item (Join-Path $Root "README.md") (Join-Path $Stage "README.md")
    Copy-Item (Join-Path $Root "README.vi.md") (Join-Path $Stage "README.vi.md")
    Copy-Item -Recurse (Join-Path $Root "docs") (Join-Path $Stage "docs")
    Copy-Item -Recurse (Join-Path $Root "skills") (Join-Path $Stage "skills")
    Copy-Item -Recurse (Join-Path $Root "examples") (Join-Path $Stage "examples")

    # Strip any local runtime/temp artifacts if present
    Get-ChildItem -Path $Stage -Recurse -Force -Include ".crewweave", "*.tmp" | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

    Compress-Archive -Path (Join-Path $Stage "*") -DestinationPath $Zip -Force

    $ExeHash = (Get-FileHash (Join-Path $Stage "crewweave.exe") -Algorithm SHA256).Hash.ToLowerInvariant()
    $ZipHash = (Get-FileHash $Zip -Algorithm SHA256).Hash.ToLowerInvariant()

    @(
        "$ExeHash  crewweave.exe"
        "$ZipHash  crewweave-windows-x64.zip"
    ) | Set-Content -Path $Sums -Encoding UTF8

    Write-Host "Packaged: $Zip"
    Write-Host "PE Machine: 0x8664 (Windows x64)"
    Write-Host "crewweave.exe SHA256: $ExeHash"
    Write-Host "crewweave-windows-x64.zip SHA256: $ZipHash"
} finally {
    Pop-Location
}
