[CmdletBinding()]
param(
    [switch]$SkipTests,
    [switch]$SkipDependencies,
    [switch]$SkipFrontend
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$projectRoot = (Get-Location).Path
$commonScript = Join-Path $projectRoot "scripts\common-windows.ps1"
$configPath = Join-Path $projectRoot "src-tauri\tauri.conf.json"

if (-not (Test-Path $commonScript)) {
    throw "Run this script from the BetterM913 project root. Missing: $commonScript"
}
if (-not (Test-Path $configPath)) {
    throw "Tauri configuration not found: $configPath"
}

. $commonScript

$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$productName = [string]$config.productName
$version = [string]$config.version
$targetTriple = "x86_64-pc-windows-msvc"
$targetRoot = Join-Path $projectRoot "src-tauri\target\$targetTriple\release"
$releaseRoot = Join-Path $projectRoot "release"

Write-Host "Preparing Windows release build for $productName $version ..." -ForegroundColor Cyan

Initialize-M913WindowsToolchain
Remove-M913LegacyGnuArtifacts -ProjectRoot $projectRoot
if (-not $SkipDependencies) {
    Install-M913NodeDependencies -ProjectRoot $projectRoot
}

if (-not (Test-Path (Join-Path $projectRoot "package-lock.json"))) {
    throw "package-lock.json is missing. Run npm install to create it."
}
if (-not (Test-Path (Join-Path $projectRoot "src-tauri\Cargo.lock"))) {
    Write-Host "Generating Cargo.lock ..." -ForegroundColor Cyan
    Invoke-M913Native -Command { cargo generate-lockfile --manifest-path .\src-tauri\Cargo.toml } -FailureMessage "Could not generate Cargo.lock"
}

if (-not $SkipFrontend) {
    Write-Host "Building frontend ..." -ForegroundColor Cyan
    Invoke-M913Native `
        -Command { npm run build } `
        -FailureMessage "Frontend build failed"
} elseif (-not (Test-Path (Join-Path $projectRoot "dist\index.html"))) {
    throw "Frontend output is missing. Run npm run build or omit -SkipFrontend."
}

if (-not $SkipTests) {
    Write-Host "Running Rust tests ..." -ForegroundColor Cyan
    Invoke-M913Native `
        -Command { cargo test --manifest-path .\src-tauri\Cargo.toml --target $targetTriple } `
        -FailureMessage "Rust tests failed"

    Write-Host "Running Clippy with warnings denied ..." -ForegroundColor Cyan
    Invoke-M913Native `
        -Command { cargo clippy --manifest-path .\src-tauri\Cargo.toml --all-targets --target $targetTriple -- -D warnings } `
        -FailureMessage "Clippy failed"
}

$bundleDirectory = Join-Path $targetRoot "bundle\nsis"
if (Test-Path $releaseRoot) {
    Get-ChildItem -LiteralPath $releaseRoot -Force |
        Where-Object { $_.Name -ne "BetterM913-1.0.0" } |
        ForEach-Object { Remove-Item -LiteralPath $_.FullName -Recurse -Force }
}
if (Test-Path $bundleDirectory) { Remove-Item -LiteralPath $bundleDirectory -Recurse -Force }

Write-Host "Building NSIS setup executable ..." -ForegroundColor Cyan
Invoke-M913Native `
    -Command { npm run tauri build -- --target $targetTriple --bundles nsis --ci } `
    -FailureMessage "Tauri NSIS build failed"

$setupExe = Get-ChildItem `
    -LiteralPath (Join-Path $targetRoot "bundle\nsis") `
    -Filter "*.exe" `
    -File `
    -ErrorAction Stop |
    Sort-Object LastWriteTimeUtc -Descending |
    Select-Object -First 1

$appExe = Join-Path $targetRoot "betterm913.exe"
if (-not (Test-Path $appExe)) {
    $appExe = Get-ChildItem `
        -LiteralPath $targetRoot `
        -Filter "*.exe" `
        -File `
        -ErrorAction Stop |
        Where-Object { $_.DirectoryName -eq $targetRoot } |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1 `
        -ExpandProperty FullName
}

if (-not $setupExe) {
    throw "The NSIS build succeeded, but no setup executable was found."
}
if (-not $appExe -or -not (Test-Path $appExe)) {
    throw "The release application executable was not found."
}

New-Item -ItemType Directory -Path $releaseRoot -Force | Out-Null

$safeProductName = $productName -replace '[^A-Za-z0-9._-]+', '-'
$setupDestination = Join-Path $releaseRoot "$safeProductName-$version-Setup.exe"
$appDestination = Join-Path $releaseRoot "$safeProductName-$version-Standalone.exe"

Copy-Item -LiteralPath $setupExe.FullName -Destination $setupDestination -Force
Copy-Item -LiteralPath $appExe -Destination $appDestination -Force

$hashes = @(
    Get-FileHash -Algorithm SHA256 -LiteralPath $setupDestination
    Get-FileHash -Algorithm SHA256 -LiteralPath $appDestination
)
$checksumPath = Join-Path $releaseRoot "SHA256SUMS.txt"
$hashes | ForEach-Object {
    "{0}  {1}" -f $_.Hash.ToLowerInvariant(), (Split-Path $_.Path -Leaf)
} | Set-Content -LiteralPath $checksumPath -Encoding ASCII

Write-Host ""
Write-Host "Release build completed." -ForegroundColor Green
Write-Host "Installer: $setupDestination" -ForegroundColor Green
Write-Host "App EXE:   $appDestination" -ForegroundColor Green
Write-Host "Checksums: $checksumPath" -ForegroundColor Green
Write-Host ""
Write-Host "The Setup executable is the recommended file for distribution." -ForegroundColor DarkGray
Write-Host "The standalone executable requires Microsoft Edge WebView2 to be installed and stores settings in your Windows user profile." -ForegroundColor DarkGray
