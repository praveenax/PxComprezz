param(
    [string]$InputFile = (Join-Path $PSScriptRoot "sample.txt")
)

$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$RepoRoot = Split-Path -Parent $PSScriptRoot
$RustDir = Join-Path $RepoRoot "rust"
$CargoTomlPath = Join-Path $RustDir "Cargo.toml"

if (-not (Test-Path $InputFile)) {
    throw "Input file not found: $InputFile"
}
$InputFile = (Resolve-Path $InputFile).Path

# Extract project version from rust/Cargo.toml
$cargoToml = Get-Content -Raw $CargoTomlPath
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $ProjectVersion = $Matches[1]
} else {
    $ProjectVersion = "unknown"
}

$TimestampIso = Get-Date -Format "yyyy-MM-ddTHH:mm:ssK"
$DateDisplay = Get-Date -Format "yyyy-MM-dd HH:mm:ss zzz"

# Build release binary
Write-Host "Building pxcomprezz (release)..." -ForegroundColor Cyan
Push-Location $RustDir
try {
    cargo build --release --quiet
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed"
    }
} finally {
    Pop-Location
}

$PxExe = Join-Path $RustDir "target\release\pxcomprezz.exe"
if (-not (Test-Path $PxExe)) {
    throw "Release binary not found at $PxExe"
}

$InputBytes = (Get-Item $InputFile).Length
$InputHash = (Get-FileHash $InputFile -Algorithm SHA256).Hash
$InputName = Split-Path -Leaf $InputFile

$WorkDir = Join-Path $env:TEMP ("pxcomprezz_bench_" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null

function Measure-Ms {
    param([scriptblock]$Action)
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $Action
    $sw.Stop()
    return [math]::Round($sw.Elapsed.TotalMilliseconds, 2)
}

try {
    $results = @()

    # 1. PxComprezz (Rust RGB PNG)
    $pxPng = Join-Path $WorkDir "out.png"
    $pxDec = Join-Path $WorkDir "px_decoded.txt"

    $pxEncMs = Measure-Ms {
        & $PxExe encode $InputFile $pxPng | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz encode failed" }
    }
    $pxDecMs = Measure-Ms {
        & $PxExe decode $pxPng $pxDec | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz decode failed" }
    }
    $pxSize = (Get-Item $pxPng).Length
    $pxValid = ((Get-FileHash $pxDec -Algorithm SHA256).Hash -eq $InputHash)

    $results += [PSCustomObject]@{
        compressor       = "PxComprezz (RGB PNG)"
        compressed_bytes = $pxSize
        ratio_percent    = [math]::Round(($pxSize / $InputBytes) * 100, 2)
        savings_percent  = [math]::Round((1 - ($pxSize / $InputBytes)) * 100, 2)
        encode_ms        = $pxEncMs
        decode_ms        = $pxDecMs
        roundtrip_ok     = $pxValid
    }

    # 1b. PxComprezz 1D (Rust RGB PNG, height=1px)
    $px1dPng = Join-Path $WorkDir "out_1d.png"
    $px1dDec = Join-Path $WorkDir "px_1d_decoded.txt"

    $px1dEncMs = Measure-Ms {
        & $PxExe encode-1d $InputFile $px1dPng | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz encode-1d failed" }
    }
    $px1dDecMs = Measure-Ms {
        & $PxExe decode-1d $px1dPng $px1dDec | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz decode-1d failed" }
    }
    $px1dSize = (Get-Item $px1dPng).Length
    $px1dValid = ((Get-FileHash $px1dDec -Algorithm SHA256).Hash -eq $InputHash)

    $results += [PSCustomObject]@{
        compressor       = "PxComprezz 1D (RGB PNG)"
        compressed_bytes = $px1dSize
        ratio_percent    = [math]::Round(($px1dSize / $InputBytes) * 100, 2)
        savings_percent  = [math]::Round((1 - ($px1dSize / $InputBytes)) * 100, 2)
        encode_ms        = $px1dEncMs
        decode_ms        = $px1dDecMs
        roundtrip_ok     = $px1dValid
    }

    # 1c. PxComprezz (RGBA PNG)
    $pxRgbaPng = Join-Path $WorkDir "out_rgba.png"
    $pxRgbaDec = Join-Path $WorkDir "px_rgba_decoded.txt"

    $pxRgbaEncMs = Measure-Ms {
        & $PxExe encode --rgba $InputFile $pxRgbaPng | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz encode --rgba failed" }
    }
    $pxRgbaDecMs = Measure-Ms {
        & $PxExe decode $pxRgbaPng $pxRgbaDec | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz decode failed" }
    }
    $pxRgbaSize = (Get-Item $pxRgbaPng).Length
    $pxRgbaValid = ((Get-FileHash $pxRgbaDec -Algorithm SHA256).Hash -eq $InputHash)

    $results += [PSCustomObject]@{
        compressor       = "PxComprezz (RGBA PNG)"
        compressed_bytes = $pxRgbaSize
        ratio_percent    = [math]::Round(($pxRgbaSize / $InputBytes) * 100, 2)
        savings_percent  = [math]::Round((1 - ($pxRgbaSize / $InputBytes)) * 100, 2)
        encode_ms        = $pxRgbaEncMs
        decode_ms        = $pxRgbaDecMs
        roundtrip_ok     = $pxRgbaValid
    }

    # 1d. PxComprezz 1D (RGBA PNG, height=1px)
    $pxRgba1dPng = Join-Path $WorkDir "out_rgba_1d.png"
    $pxRgba1dDec = Join-Path $WorkDir "px_rgba_1d_decoded.txt"

    $pxRgba1dEncMs = Measure-Ms {
        & $PxExe encode-1d --rgba $InputFile $pxRgba1dPng | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz encode-1d --rgba failed" }
    }
    $pxRgba1dDecMs = Measure-Ms {
        & $PxExe decode-1d $pxRgba1dPng $pxRgba1dDec | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "pxcomprezz decode-1d failed" }
    }
    $pxRgba1dSize = (Get-Item $pxRgba1dPng).Length
    $pxRgba1dValid = ((Get-FileHash $pxRgba1dDec -Algorithm SHA256).Hash -eq $InputHash)

    $results += [PSCustomObject]@{
        compressor       = "PxComprezz 1D (RGBA PNG)"
        compressed_bytes = $pxRgba1dSize
        ratio_percent    = [math]::Round(($pxRgba1dSize / $InputBytes) * 100, 2)
        savings_percent  = [math]::Round((1 - ($pxRgba1dSize / $InputBytes)) * 100, 2)
        encode_ms        = $pxRgba1dEncMs
        decode_ms        = $pxRgba1dDecMs
        roundtrip_ok     = $pxRgba1dValid
    }

    # 2. ZIP (Deflate Optimal)
    $zipPath = Join-Path $WorkDir "out.zip"
    $zipExtractDir = Join-Path $WorkDir "zip_out"
    $zipEntryName = $InputName

    $zipEncMs = Measure-Ms {
        $archive = [System.IO.Compression.ZipFile]::Open($zipPath, [System.IO.Compression.ZipArchiveMode]::Create)
        try {
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive,
                $InputFile,
                $zipEntryName,
                [System.IO.Compression.CompressionLevel]::Optimal
            ) | Out-Null
        } finally {
            $archive.Dispose()
        }
    }
    $zipDecMs = Measure-Ms {
        [System.IO.Compression.ZipFile]::ExtractToDirectory($zipPath, $zipExtractDir)
    }
    $zipSize = (Get-Item $zipPath).Length
    $zipDecFile = Join-Path $zipExtractDir $zipEntryName
    $zipValid = ((Get-FileHash $zipDecFile -Algorithm SHA256).Hash -eq $InputHash)

    $results += [PSCustomObject]@{
        compressor       = "ZIP (Deflate Optimal)"
        compressed_bytes = $zipSize
        ratio_percent    = [math]::Round(($zipSize / $InputBytes) * 100, 2)
        savings_percent  = [math]::Round((1 - ($zipSize / $InputBytes)) * 100, 2)
        encode_ms        = $zipEncMs
        decode_ms        = $zipDecMs
        roundtrip_ok     = $zipValid
    }

    # 3. Gzip (Deflate Optimal, raw stream without ZIP/PNG container)
    $gzPath = Join-Path $WorkDir "out.gz"
    $gzDecFile = Join-Path $WorkDir "gz_decoded.txt"

    $gzEncMs = Measure-Ms {
        $inStream = [System.IO.File]::OpenRead($InputFile)
        $outStream = [System.IO.File]::Create($gzPath)
        $gzStream = New-Object System.IO.Compression.GZipStream($outStream, [System.IO.Compression.CompressionLevel]::Optimal)
        try {
            $inStream.CopyTo($gzStream)
        } finally {
            $gzStream.Dispose()
            $outStream.Dispose()
            $inStream.Dispose()
        }
    }
    $gzDecMs = Measure-Ms {
        $inStream = [System.IO.File]::OpenRead($gzPath)
        $gzStream = New-Object System.IO.Compression.GZipStream($inStream, [System.IO.Compression.CompressionMode]::Decompress)
        $outStream = [System.IO.File]::Create($gzDecFile)
        try {
            $gzStream.CopyTo($outStream)
        } finally {
            $outStream.Dispose()
            $gzStream.Dispose()
            $inStream.Dispose()
        }
    }
    $gzSize = (Get-Item $gzPath).Length
    $gzValid = ((Get-FileHash $gzDecFile -Algorithm SHA256).Hash -eq $InputHash)

    $results += [PSCustomObject]@{
        compressor       = "Gzip (Deflate Optimal)"
        compressed_bytes = $gzSize
        ratio_percent    = [math]::Round(($gzSize / $InputBytes) * 100, 2)
        savings_percent  = [math]::Round((1 - ($gzSize / $InputBytes)) * 100, 2)
        encode_ms        = $gzEncMs
        decode_ms        = $gzDecMs
        roundtrip_ok     = $gzValid
    }

    # Record structured JSON history
    $jsonPath = Join-Path $PSScriptRoot "results.json"
    $history = @()
    if (Test-Path $jsonPath) {
        $existing = Get-Content -Raw $jsonPath | ConvertFrom-Json
        if ($existing -is [System.Array]) {
            $history = @($existing)
        } elseif ($null -ne $existing) {
            $history = @($existing)
        }
    }

    $entry = [PSCustomObject]@{
        date        = $TimestampIso
        version     = $ProjectVersion
        input_file  = $InputName
        input_bytes = $InputBytes
        results     = $results
    }
    $history += $entry
    $history | ConvertTo-Json -Depth 5 | Set-Content -Path $jsonPath -Encoding UTF8

    # Append human-readable Markdown table
    $mdPath = Join-Path $PSScriptRoot "RESULTS.md"
    if (-not (Test-Path $mdPath)) {
        @"
# PxComprezz Benchmark History

Comparison of **PxComprezz** against traditional compressors across project versions and dates.

"@ | Set-Content -Path $mdPath -Encoding UTF8
    }

    $sb = New-Object System.Text.StringBuilder
    [void]$sb.AppendLine("## v$ProjectVersion — $DateDisplay")
    [void]$sb.AppendLine("")
    [void]$sb.AppendLine("- **Input:** ``$InputName`` ($InputBytes bytes)")
    [void]$sb.AppendLine("")
    [void]$sb.AppendLine("| Compressor | Compressed Size (bytes) | Size % of Original | Space Savings | Encode (ms) | Decode (ms) | Verified |")
    [void]$sb.AppendLine("| --- | ---: | ---: | ---: | ---: | ---: | :---: |")
    foreach ($r in $results) {
        $verified = if ($r.roundtrip_ok) { "Yes" } else { "NO" }
        [void]$sb.AppendLine("| $($r.compressor) | $($r.compressed_bytes) | $($r.ratio_percent)% | $($r.savings_percent)% | $($r.encode_ms) | $($r.decode_ms) | $verified |")
    }
    [void]$sb.AppendLine("")
    Add-Content -Path $mdPath -Value $sb.ToString() -Encoding UTF8

    Write-Host ""
    Write-Host "Benchmark complete (v$ProjectVersion | $DateDisplay | $InputName = $InputBytes bytes):" -ForegroundColor Green
    $results | Format-Table -AutoSize
    Write-Host "Saved to $jsonPath and $mdPath" -ForegroundColor Cyan
} finally {
    Remove-Item -Recurse -Force $WorkDir -ErrorAction SilentlyContinue
}
