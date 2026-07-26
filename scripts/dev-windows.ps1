[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"
$projectRoot = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot "common-windows.ps1")

Set-Location $projectRoot
Initialize-M913WindowsToolchain
Remove-M913LegacyGnuArtifacts -ProjectRoot $projectRoot
Install-M913NodeDependencies -ProjectRoot $projectRoot

Write-Host "Starting BetterM913 with the MSVC Rust toolchain ..." -ForegroundColor Cyan
Invoke-M913Native -Command { npm run tauri dev } -FailureMessage "Tauri development launch failed"
