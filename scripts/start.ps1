param(
    [switch]$Expose
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$backend = Join-Path $root "backend\target\debug\homebase-backend.exe"

if (-not (Test-Path $backend)) {
    throw "Backend binary not found. Run ./scripts/build.ps1 first."
}

$binaryArgs = @()
if ($Expose) {
    $binaryArgs += "--expose"
    Write-Host "Exposed mode requested; HOMEBASE_AUTH_PASSWORD is required."
}

Push-Location (Join-Path $root "backend")
try {
    & $backend @binaryArgs
}
finally {
    Pop-Location
}
