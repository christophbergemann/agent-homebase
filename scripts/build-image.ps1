param(
    [string]$Image = "homebase/agent-runtime:0.1.0"
)

$ErrorActionPreference = "Stop"

$token = $env:NODE_AUTH_TOKEN
if (-not $token) { $token = $env:PLAYSPAWN_NODE_AUTH }
if (-not $token) { $token = [Environment]::GetEnvironmentVariable("PLAYSPAWN_NODE_AUTH", "User") }
if (-not $token) {
    throw "No npm token found. Create a classic GitHub PAT with read:packages, then store it as PLAYSPAWN_NODE_AUTH (or set NODE_AUTH_TOKEN)."
}

$runtimeDir = Join-Path $PSScriptRoot "..\runtime"
$tokenFile = [System.IO.Path]::GetTempFileName()
try {
    Set-Content -Path $tokenFile -Value $token -NoNewline -Encoding ascii
    $env:DOCKER_BUILDKIT = "1"

    Write-Host "Building $Image ..."
    docker build --secret "id=npm_token,src=$tokenFile" -t $Image $runtimeDir
    if ($LASTEXITCODE -ne 0) {
        throw "docker build failed with exit code $LASTEXITCODE"
    }

    Write-Host "Verifying the token is absent from image history and environment ..."
    $history = (docker history --no-trunc $Image | Out-String)
    $inspect = (docker image inspect $Image | Out-String)
    if ($history.Contains($token) -or $inspect.Contains($token)) {
        throw "The npm token leaked into the image history or configuration."
    }

    Write-Host "Built $Image successfully."
}
finally {
    Remove-Item $tokenFile -Force -ErrorAction SilentlyContinue
}
