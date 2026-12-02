$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $Dist = Join-Path $Root "dist"
    $Stage = Join-Path $Dist "crewweave-windows-x64"
    $Zip = Join-Path $Dist "crewweave-windows-x64.zip"
    $Sums = Join-Path $Dist "SHA256SUMS.txt"

    if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
    if (Test-Path $Zip) { Remove-Item -Force $Zip }
    New-Item -ItemType Directory -Path $Stage -Force | Out-Null

    Copy-Item (Join-Path $Root "target\release\crewweave.exe") (Join-Path $Stage "crewweave.exe")
    Copy-Item (Join-Path $Root "LICENSE") (Join-Path $Stage "LICENSE")
    Copy-Item (Join-Path $Root "CHANGELOG.md") (Join-Path $Stage "CHANGELOG.md")
    Copy-Item (Join-Path $Root "README.md") (Join-Path $Stage "README.md")
    Copy-Item (Join-Path $Root "README.vi.md") (Join-Path $Stage "README.vi.md")

    Compress-Archive -Path (Join-Path $Stage "*") -DestinationPath $Zip -Force

    $ExeHash = (Get-FileHash (Join-Path $Stage "crewweave.exe") -Algorithm SHA256).Hash.ToLowerInvariant()
    $ZipHash = (Get-FileHash $Zip -Algorithm SHA256).Hash.ToLowerInvariant()

    @(
        "$ExeHash  crewweave.exe"
        "$ZipHash  crewweave-windows-x64.zip"
    ) | Set-Content -Path $Sums -Encoding UTF8

    Write-Host "Packaged: $Zip"
    Write-Host "crewweave.exe SHA256: $ExeHash"
    Write-Host "crewweave-windows-x64.zip SHA256: $ZipHash"
} finally {
    Pop-Location
}
