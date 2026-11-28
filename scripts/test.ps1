$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cargo = if (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") {
    "$env:USERPROFILE\.cargo\bin\cargo.exe"
} else {
    "cargo"
}

Write-Host "Testing backend ..."
Push-Location (Join-Path $root "backend")
try {
    & $cargo test
    if ($LASTEXITCODE -ne 0) { throw "backend tests failed" }
    & $cargo fmt --check
    if ($LASTEXITCODE -ne 0) { throw "cargo fmt check failed" }
}
finally {
    Pop-Location
}

Write-Host "Testing runtime harness ..."
npm --prefix (Join-Path $root "runtime") test
if ($LASTEXITCODE -ne 0) { throw "runtime tests failed" }

Write-Host "Testing frontend ..."
npm --prefix (Join-Path $root "frontend") test
if ($LASTEXITCODE -ne 0) { throw "frontend tests failed" }
npm --prefix (Join-Path $root "frontend") run lint
if ($LASTEXITCODE -ne 0) { throw "frontend lint failed" }

Write-Host "All checks passed."
