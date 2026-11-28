$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

$token = $env:NODE_AUTH_TOKEN
if (-not $token) { $token = $env:PLAYSPAWN_NODE_AUTH }
if (-not $token) { $token = [Environment]::GetEnvironmentVariable("PLAYSPAWN_NODE_AUTH", "User") }
if ($token) {
    $env:NODE_AUTH_TOKEN = $token
    $env:PLAYSPAWN_NODE_AUTH = $token
}
else {
    Write-Warning "No NODE_AUTH_TOKEN or PLAYSPAWN_NODE_AUTH found; the runtime install will fail against GitHub Packages."
}

Write-Host "Installing frontend dependencies ..."
npm --prefix (Join-Path $root "frontend") install --no-audit --no-fund
if ($LASTEXITCODE -ne 0) { throw "frontend npm install failed" }

Write-Host "Installing runtime dependencies ..."
npm --prefix (Join-Path $root "runtime") install --no-audit --no-fund
if ($LASTEXITCODE -ne 0) { throw "runtime npm install failed" }

Write-Host "Fetching Rust dependencies ..."
$cargo = if (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") {
    "$env:USERPROFILE\.cargo\bin\cargo.exe"
} else {
    "cargo"
}
Push-Location (Join-Path $root "backend")
try {
    & $cargo fetch
    if ($LASTEXITCODE -ne 0) { throw "cargo fetch failed" }
}
finally {
    Pop-Location
}

Write-Host "Dependencies installed."
