param(
    [switch]$Expose
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cargo = if (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") {
    "$env:USERPROFILE\.cargo\bin\cargo.exe"
} else {
    "cargo"
}

if ($Expose) {
    $env:HOMEBASE_EXPOSE = "true"
    Write-Host "Exposed mode requested; HOMEBASE_AUTH_PASSWORD is required."
}

$backend = Start-Process -FilePath $cargo `
    -ArgumentList "run" `
    -WorkingDirectory (Join-Path $root "backend") `
    -PassThru -NoNewWindow

try {
    Write-Host "Backend starting with the configured bind address (pid $($backend.Id))"
    Write-Host "Open http://localhost:5173 once Vite is ready."
    npm --prefix (Join-Path $root "frontend") run dev
}
finally {
    if (-not $backend.HasExited) {
        Stop-Process -Id $backend.Id -Force -ErrorAction SilentlyContinue
    }
}
