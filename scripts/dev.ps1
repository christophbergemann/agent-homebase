$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cargo = if (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") {
    "$env:USERPROFILE\.cargo\bin\cargo.exe"
} else {
    "cargo"
}

$backend = Start-Process -FilePath $cargo `
    -ArgumentList "run" `
    -WorkingDirectory (Join-Path $root "backend") `
    -PassThru -NoNewWindow

try {
    Write-Host "Backend starting on http://127.0.0.1:8080 (pid $($backend.Id))"
    Write-Host "Open http://localhost:5173 once Vite is ready."
    npm --prefix (Join-Path $root "frontend") run dev
}
finally {
    if (-not $backend.HasExited) {
        Stop-Process -Id $backend.Id -Force -ErrorAction SilentlyContinue
    }
}
