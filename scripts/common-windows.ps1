Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$script:M913RustToolchain = "stable-x86_64-pc-windows-msvc"
$script:M913RustTarget = "x86_64-pc-windows-msvc"

function Assert-M913Command {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string]$InstallHint
    )

    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        throw "$Name is missing. $InstallHint"
    }
}

function Invoke-M913Native {
    param(
        [Parameter(Mandatory = $true)][scriptblock]$Command,
        [Parameter(Mandatory = $true)][string]$FailureMessage
    )

    & $Command
    if ($LASTEXITCODE -ne 0) {
        throw "$FailureMessage (exit code $LASTEXITCODE)"
    }
}

function Find-M913VisualStudio {
    $candidates = @()
    if (${env:ProgramFiles(x86)}) {
        $candidates += Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    }
    if ($env:ProgramFiles) {
        $candidates += Join-Path $env:ProgramFiles "Microsoft Visual Studio\Installer\vswhere.exe"
    }

    $vswhere = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $vswhere) {
        return $null
    }

    $installationPath = & $vswhere `
        -latest `
        -products * `
        -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
        -property installationPath 2>$null | Select-Object -First 1

    if ([string]::IsNullOrWhiteSpace($installationPath)) {
        return $null
    }

    return $installationPath.Trim()
}

function Import-M913VisualStudioEnvironment {
    $installationPath = Find-M913VisualStudio
    if (-not $installationPath) {
        $installCommand = 'winget install --id Microsoft.VisualStudio.2022.BuildTools --source winget --force --override "--wait --passive --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621 --addProductLang En-us"'
        throw @"
Microsoft Visual C++ Build Tools were not found.
Install the "Desktop development with C++" workload in Visual Studio Installer,
or run this in an elevated PowerShell:

$installCommand

Then restart PowerShell and launch this script again.
"@
    }

    $vsDevCmd = Join-Path $installationPath "Common7\Tools\VsDevCmd.bat"
    if (-not (Test-Path $vsDevCmd)) {
        throw "Visual Studio was found at '$installationPath', but VsDevCmd.bat is missing. Repair the C++ Build Tools installation."
    }

    $command = "`"$vsDevCmd`" -no_logo -arch=x64 -host_arch=x64 >nul && set"
    $environmentLines = & $env:ComSpec /d /s /c $command
    if ($LASTEXITCODE -ne 0) {
        throw "Could not initialize the Visual Studio x64 build environment."
    }

    foreach ($line in $environmentLines) {
        if ($line -match '^([^=]+)=(.*)$') {
            Set-Item -Path "Env:$($matches[1])" -Value $matches[2]
        }
    }

    Write-Host "Visual C++ build environment: $installationPath" -ForegroundColor DarkGray
}

function Initialize-M913WindowsToolchain {
    if ($env:BETTERM913_TOOLCHAIN_READY -eq $script:M913RustTarget) {
        return
    }

    Assert-M913Command -Name "node" -InstallHint "Install the current Node.js LTS release."
    Assert-M913Command -Name "npm" -InstallHint "Install the current Node.js LTS release."
    Assert-M913Command -Name "rustup" -InstallHint "Install Rust through rustup, then restart PowerShell."
    Assert-M913Command -Name "cargo" -InstallHint "Install Rust through rustup, then restart PowerShell."

    $installed = & rustup toolchain list 2>$null
    if ($LASTEXITCODE -ne 0) {
        throw "rustup could not list installed toolchains."
    }

    $escaped = [regex]::Escape($script:M913RustToolchain)
    if (-not ($installed | Where-Object { $_ -match "^$escaped(?:\s|$)" })) {
        Write-Host "Installing Rust MSVC toolchain $script:M913RustToolchain ..." -ForegroundColor Cyan
        Invoke-M913Native `
            -Command { rustup toolchain install $script:M913RustToolchain --profile minimal } `
            -FailureMessage "Could not install the Rust MSVC toolchain"
    }

    Invoke-M913Native `
        -Command { rustup component add rustfmt clippy --toolchain $script:M913RustToolchain } `
        -FailureMessage "Could not install rustfmt/clippy for the MSVC toolchain"

    # Environment variables outrank a GNU default or a user-level Cargo target.
    $env:RUSTUP_TOOLCHAIN = $script:M913RustToolchain
    $env:CARGO_BUILD_TARGET = $script:M913RustTarget

    $rustcInfo = (& rustc -vV 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0) {
        throw "rustc could not start with $script:M913RustToolchain."
    }
    if ($rustcInfo -notmatch "(?m)^host:\s+$([regex]::Escape($script:M913RustTarget))\s*$") {
        throw "Wrong Rust host remains active. Expected '$script:M913RustTarget'.`n$rustcInfo"
    }

    Import-M913VisualStudioEnvironment

    $env:BETTERM913_TOOLCHAIN_READY = $script:M913RustTarget
    Write-Host "Rust host: $script:M913RustTarget" -ForegroundColor Green
}

function Remove-M913LegacyGnuArtifacts {
    param([Parameter(Mandatory = $true)][string]$ProjectRoot)

    $targetDirectory = Join-Path $ProjectRoot "src-tauri\target"
    $migrationMarker = Join-Path $ProjectRoot ".m913-msvc-migrated"

    if ((Test-Path $targetDirectory) -and -not (Test-Path $migrationMarker)) {
        Write-Host "Removing artifacts created by the previous GNU toolchain ..." -ForegroundColor Yellow
        Remove-Item -LiteralPath $targetDirectory -Recurse -Force
    }

    if (-not (Test-Path $migrationMarker)) {
        Set-Content -LiteralPath $migrationMarker -Value $script:M913RustTarget -Encoding ASCII
    }
}

function Install-M913NodeDependencies {
    param([Parameter(Mandatory = $true)][string]$ProjectRoot)

    Set-Location $ProjectRoot
    if (Test-Path (Join-Path $ProjectRoot "package-lock.json")) {
        Invoke-M913Native -Command { npm ci } -FailureMessage "npm ci failed"
    } else {
        Invoke-M913Native -Command { npm install } -FailureMessage "npm install failed"
    }
}
