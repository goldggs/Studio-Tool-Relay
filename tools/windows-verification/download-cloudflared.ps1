# Download only. Execution is performed by the probe after its own checksum check.
$ErrorActionPreference = 'Stop'
$version = '2026.12.0'
$expected = 'd0e5ea55d46d0d28e5b55029f5a960b08751594634eb75e43652aeeb0082bcba'
$destination = Join-Path $PSScriptRoot "cloudflared-$version-windows-amd64.exe"
$temporary = $destination + '.' + [Guid]::NewGuid().ToString('N') + '.download'
$uri = [Uri]"https://github.com/cloudflare/cloudflared/releases/download/$version/cloudflared-windows-amd64.exe"
$client = $null; $response = $null; $inputStream = $null; $outputStream = $null
try {
    Add-Type -AssemblyName System.Net.Http
    $handler = [System.Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect = $false
    $client = [System.Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(120)
    $client.DefaultRequestHeaders.UserAgent.ParseAdd('Studio-Tool-Relay-Verification/0.1')
    for ($redirect = 0; $redirect -le 5; $redirect++) {
        if ($uri.Scheme -ne 'https' -or $uri.UserInfo -ne '' -or $uri.Port -ne 443) { throw 'Unsafe download redirect rejected.' }
        if ($uri.Host -notin @('github.com', 'release-assets.githubusercontent.com', 'objects.githubusercontent.com')) { throw 'Unexpected download host rejected.' }
        $response = $client.GetAsync($uri, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
        if ([int]$response.StatusCode -in @(301,302,303,307,308)) {
            if ($redirect -eq 5 -or $null -eq $response.Headers.Location) { throw 'Too many redirects or missing redirect location.' }
            $uri = [Uri]::new($uri, $response.Headers.Location)
            $response.Dispose(); $response = $null
            continue
        }
        $response.EnsureSuccessStatusCode() | Out-Null
        break
    }
    $limit = 100MB
    if ($response.Content.Headers.ContentLength -gt $limit) { throw 'Download exceeds 100 MiB.' }
    $inputStream = $response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
    $outputStream = [System.IO.File]::Open($temporary, [System.IO.FileMode]::CreateNew)
    $buffer = New-Object byte[] 32768
    $total = 0
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        if ($timer.Elapsed.TotalSeconds -gt 180) { throw 'Download time limit reached.' }
        # Use a cancellable async read even after ResponseHeadersRead.
        $cancellation = New-Object System.Threading.CancellationTokenSource
        try {
            $cancellation.CancelAfter(15000)
            $readTask = $inputStream.ReadAsync($buffer, 0, $buffer.Length, $cancellation.Token)
            if (-not $readTask.Wait(15000)) { throw 'Download read timed out.' }
            $count = $readTask.GetAwaiter().GetResult()
        } finally { $cancellation.Dispose() }
        if ($count -eq 0) { break }
        $total += $count
        if ($total -gt $limit) { throw 'Download exceeds 100 MiB.' }
        $outputStream.Write($buffer, 0, $count)
    }
    $outputStream.Dispose(); $outputStream = $null
    if ((Get-FileHash -LiteralPath $temporary -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) { throw 'Download SHA-256 mismatch. Binary was not installed or executed.' }
    Move-Item -LiteralPath $temporary -Destination $destination -ErrorAction Stop
    Write-Host 'Official cloudflared download verified.'
} finally {
    if ($null -ne $outputStream) { $outputStream.Dispose() }
    if ($null -ne $inputStream) { $inputStream.Dispose() }
    if ($null -ne $response) { $response.Dispose() }
    if ($null -ne $client) { $client.Dispose() }
    if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary -Force }
}
