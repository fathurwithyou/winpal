$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot
try {
    git config core.hooksPath .githooks
    Write-Host "[OK] Configured Git hooks path to '.githooks'." -ForegroundColor Green
} finally {
    Pop-Location
}
