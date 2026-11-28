$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cargo = if (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") {
    "$env:USERPROFILE\.cargo\bin\cargo.exe"
} else {
    "cargo"
}

Write-Host "Building backend ..."
Push-Location (Join-Path $root "backend")
try {
    & $cargo build
    if ($LASTEXITCODE -ne 0) { throw "backend build failed" }
}
finally {
    Pop-Location
}

Write-Host "Building runtime harness ..."
npm --prefix (Join-Path $root "runtime") run build
if ($LASTEXITCODE -ne 0) { throw "runtime build failed" }

Write-Host "Building frontend ..."
npm --prefix (Join-Path $root "frontend") run build
if ($LASTEXITCODE -ne 0) { throw "frontend build failed" }

Write-Host "Build complete."
