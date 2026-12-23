param(
    [string]$Image = "homebase/agent-runtime:0.1.0",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cargo = if (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") {
    "$env:USERPROFILE\.cargo\bin\cargo.exe"
} else {
    "cargo"
}

if (-not $SkipBuild) {
    & (Join-Path $PSScriptRoot "build-image.ps1") -Image $Image
} else {
    Write-Host "Using existing image $Image (build skipped)."
}

$dataDir = Join-Path $env:TEMP ("homebase-smoke-" + [guid]::NewGuid().ToString("N"))
$mockPort = 4010
$apiBase = "http://127.0.0.1:8080/api"

# Use an address reachable from both the host (provider test) and the container.
$hostIp = (Get-NetIPAddress -AddressFamily IPv4 |
    Where-Object {
        $_.IPAddress -notlike "127.*" -and
        $_.IPAddress -notlike "169.254.*" -and
        $_.InterfaceAlias -notmatch "vEthernet|Loopback|Tailscale"
    } |
    Select-Object -First 1 -ExpandProperty IPAddress)
if (-not $hostIp) { $hostIp = "host.docker.internal" }

$env:PORT = "$mockPort"
$env:HOST = "0.0.0.0"
$mock = Start-Process -FilePath "node" `
    -ArgumentList (Join-Path $root "scripts\mock-openai.mjs") `
    -WorkingDirectory $root -PassThru -NoNewWindow

$env:HOMEBASE_DATA_DIR = $dataDir
$env:HOMEBASE_RUNTIME_IMAGE = $Image
$env:HOMEBASE_BIND = "127.0.0.1:8080"
$backend = Start-Process -FilePath $cargo `
    -ArgumentList "run" `
    -WorkingDirectory (Join-Path $root "backend") `
    -PassThru -NoNewWindow

try {
    Write-Host "Waiting for the backend ..."
    $ready = $false
    for ($attempt = 0; $attempt -lt 120; $attempt += 1) {
        try {
            $health = Invoke-RestMethod -Uri "$apiBase/health" -TimeoutSec 2
            if ($health.status -eq "ok") { $ready = $true; break }
        } catch {
            Start-Sleep -Seconds 1
        }
    }
    if (-not $ready) {
        throw "backend did not become healthy; check that the image and Docker are available"
    }

    $providerBody = @{
        baseUrl = "http://${hostIp}:$mockPort/v1"
        model = "mock-model"
        apiKey = "test-key"
    } | ConvertTo-Json

    Invoke-RestMethod -Method Put -Uri "$apiBase/settings/provider" `
        -ContentType "application/json" -Body $providerBody | Out-Null

    $test = Invoke-RestMethod -Method Post -Uri "$apiBase/settings/provider/test"
    if (-not $test.ok) {
        throw "provider test failed: $($test.error)"
    }
    Write-Host "Provider test OK ($($test.latencyMs) ms)"

    $runBody = @{ prompt = "Say hello from the smoke test." } | ConvertTo-Json
    $run = Invoke-RestMethod -Method Post -Uri "$apiBase/runs" `
        -ContentType "application/json" -Body $runBody
    Write-Host "Created run $($run.id)"

    $final = $null
    for ($attempt = 0; $attempt -lt 180; $attempt += 1) {
        Start-Sleep -Seconds 1
        $final = Invoke-RestMethod -Uri "$apiBase/runs/$($run.id)"
        if ($final.status -in @("succeeded", "failed", "cancelled")) { break }
    }

    if ($final.status -ne "succeeded") {
        $logs = ""
        try {
            $logs = Invoke-RestMethod -Uri "$apiBase/runs/$($run.id)/logs"
        } catch {
            $logs = "(logs unavailable)"
        }
        throw "run ended as $($final.status): $($final.error)`n$logs"
    }

    if (-not ($final.artifacts | Where-Object { $_.relativePath -eq "index.html" -and -not $_.skipped })) {
        throw "run succeeded without a captured index.html"
    }

    $site = Invoke-WebRequest -Uri "$apiBase/runs/$($run.id)/site/" -UseBasicParsing
    $html = $site.Content
    if ($site.StatusCode -ne 200) { throw "site returned $($site.StatusCode)" }
    if ($site.Headers["Content-Type"] -notmatch "text/html") {
        throw "site content type was $($site.Headers['Content-Type'])"
    }
    if ($site.Headers["Content-Security-Policy"] -notmatch "sandbox") {
        throw "site response is missing the sandbox CSP"
    }
    if ($site.Headers["X-Content-Type-Options"] -ne "nosniff") {
        throw "site response is missing nosniff"
    }
    if ($html -notmatch "<!doctype html>") {
        throw "site response is not an HTML document"
    }

    Write-Host "Site captured:"
    Write-Host $html.Substring(0, [Math]::Min(240, $html.Length))

    $index = Invoke-WebRequest -Uri "$apiBase/runs/$($run.id)/site/index.html" -UseBasicParsing
    if ($index.StatusCode -ne 200) { throw "site/index.html returned $($index.StatusCode)" }

    $responseFile = Join-Path $env:TEMP ("homebase-response-" + $run.id + ".md")
    try {
        Invoke-WebRequest -Uri "$apiBase/runs/$($run.id)/artifacts/response.md" -OutFile $responseFile | Out-Null
        Write-Host "Secondary response.md is present."
    } catch {
        Write-Host "No secondary response.md (expected for site-first agents)."
    }

    $logs = Invoke-RestMethod -Uri "$apiBase/runs/$($run.id)/logs"
    if ($logs) {
        Write-Host "Captured logs:"
        Write-Host $logs
    } else {
        Write-Warning "No container logs were captured."
    }

    Invoke-RestMethod -Method Delete -Uri "$apiBase/runs/$($run.id)" | Out-Null
    try {
        Invoke-RestMethod -Uri "$apiBase/runs/$($run.id)" -ErrorAction Stop | Out-Null
        throw "run still exists after delete"
    } catch {
        if ($_.Exception.Response.StatusCode.value__ -ne 404) { throw }
    }

    Write-Host "Smoke test passed. Data directory: $dataDir"
}
finally {
    if (-not $backend.HasExited) { Stop-Process -Id $backend.Id -Force -ErrorAction SilentlyContinue }
    if (-not $mock.HasExited) { Stop-Process -Id $mock.Id -Force -ErrorAction SilentlyContinue }
}
