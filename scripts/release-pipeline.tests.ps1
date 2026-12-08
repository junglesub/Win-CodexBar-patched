#Requires -Version 5.1
<##
Focused, dependency-free checks for the pure release pipeline helpers.
Run with: powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\release-pipeline.tests.ps1
#>

[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
. (Join-Path $scriptRoot 'release-pipeline-common.ps1')

function Assert-True {
    param([Parameter(Mandatory)][bool]$Condition, [Parameter(Mandatory)][string]$Message)
    if (-not $Condition) { throw "Assertion failed: $Message" }
}

function Assert-Equal {
    param([Parameter(Mandatory)]$Actual, [Parameter(Mandatory)]$Expected, [Parameter(Mandatory)][string]$Message)
    if ($Actual -ne $Expected) { throw "Assertion failed: $Message (actual '$Actual', expected '$Expected')" }
}

function Assert-Throws {
    param([Parameter(Mandatory)][scriptblock]$Block, [Parameter(Mandatory)][string]$Message)
    $thrown = $false
    try { & $Block } catch { $thrown = $true }
    Assert-True $thrown $Message
}
Assert-Equal (Get-NodeMajor 'v24.18.0') 24 'Node 24 major parsing'
Assert-Equal (Assert-NodeMajor 'v24.18.0' 24) 24 'Node 24 requirement'
Assert-Throws { Assert-NodeMajor 'v23.11.0' 24 } 'non-24 Node major rejected by release prerequisite'
Assert-True (-not (Test-NodeVersionAtLeast 'v24.18.0' 'v24.22.1')) 'older Node 24 patch is below the minimum'
Assert-True (Test-NodeVersionAtLeast 'v24.22.1' 'v24.22.1') 'the minimum Node version itself is accepted'
Assert-True (Test-NodeVersionAtLeast 'v24.100.0' 'v24.22.1') 'Node minor versions compare numerically'
Assert-Throws { Assert-NodeVersionAtLeast 'v24.18.0' 'v24.22.1' } 'vulnerable Node 24 patch rejected by release prerequisite'
Assert-Throws { Get-NodeSemVersion 'node24' } 'unparsable Node version rejected'

$prerequisiteText = Get-Content -Raw -LiteralPath (Join-Path $scriptRoot 'install-release-prerequisites.ps1')
$packageJson = Get-Content -Raw -LiteralPath (Join-Path $scriptRoot '..\apps\desktop-tauri\package.json') | ConvertFrom-Json
$expectedPnpm = [string]$packageJson.packageManager -replace '^pnpm@', ''
Assert-True ($packageJson.packageManager -match '^pnpm@\d+\.\d+\.\d+$') 'package metadata pins an exact pnpm semver'
Assert-True ($prerequisiteText -match '\$requiredNodeMajor\s*=\s*24') 'release prerequisite pins Node major 24'
Assert-True ($prerequisiteText -match '\$expectedPnpm\s*=') 'release prerequisite derives pnpm from package metadata'
Assert-True ($prerequisiteText -match 'pnpm@\$expectedPnpm') 'release prerequisite activates the derived pnpm version'
Assert-True ($prerequisiteText -notmatch [regex]::Escape("pnpm $expectedPnpm,")) 'release prerequisite does not duplicate the pnpm version in status text'

Assert-Equal (Normalize-GitHubRepository 'https://github.com/junglesub/Win-CodexBar-patched.git') 'junglesub/win-codexbar-patched' 'HTTPS canonical URL'
Assert-Equal (Normalize-GitHubRepository 'git@github.com:junglesub/Win-CodexBar-patched.git') 'junglesub/win-codexbar-patched' 'SSH canonical URL'
Assert-True (Test-CanonicalReleaseTag 'v1.2.3') 'canonical release tag accepted'
Assert-True (-not (Test-CanonicalReleaseTag 'v1.2.3-rc.1')) 'prerelease tag rejected'
Assert-True (-not (Test-CanonicalReleaseTag 'v01.2.3')) 'leading-zero tag rejected'
Assert-Equal (Get-ReleaseVersionFromTag 'v0.48.0') '0.48.0' 'version extraction'
Assert-Throws { Get-ReleaseVersionFromTag 'v0.48.0+build' } 'invalid version extraction fails'

$assetNames = Get-RequiredReleaseAssets '0.48.0'
Assert-Equal $assetNames.Count 6 'exactly six release asset names including sidecars'
Assert-Equal $assetNames[0] 'CodexBar-0.48.0-Setup.exe' 'installer name'
Assert-Equal $assetNames[3] 'CodexBar-0.48.0-portable.exe.sha256' 'portable sidecar name'
Assert-Equal $assetNames[4] 'CodexBarCLI-v0.48.0-windows-x64.zip' 'CLI archive name'
Assert-Equal $assetNames[5] 'CodexBarCLI-v0.48.0-windows-x64.zip.sha256' 'CLI sidecar name'

$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('win-codexbar-release-tests-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $testRoot | Out-Null
try {
    $asset = Join-Path $testRoot 'CodexBar-0.48.0-Setup.exe'
    [IO.File]::WriteAllText($asset, 'deterministic fixture')
    $hash = Get-AssetSha256 $asset
    [IO.File]::WriteAllText("$asset.sha256", "$hash  $(Split-Path $asset -Leaf)`n")
    Assert-Equal (Get-SidecarSha256 $asset) $hash 'sidecar parser'
    Assert-AssetMatchesSidecar $asset
    [IO.File]::WriteAllText("$asset.sha256", ('0' * 64) + "  bad`n")
    Assert-Throws { Assert-AssetMatchesSidecar $asset } 'sidecar mismatch fails'
} finally {
    if ([IO.Directory]::Exists($testRoot)) { [IO.Directory]::Delete($testRoot, $true) }
}

$builderText = Get-Content -Raw -LiteralPath (Join-Path $scriptRoot 'windows-release-build.ps1')
$legacySwitch = 'Upload' + 'Release'
Assert-True ($builderText -notmatch $legacySwitch) 'legacy upload parameter removed'

Assert-True ($builderText -match '\$env:CODEXBAR_BUILD_SHA\s*=\s*\$buildSha') 'release builder stamps compile-time build SHA'
Assert-True ($builderText -match '\$buildSha\s*=\s*if\s*\(\$env:GITHUB_SHA\)') 'release builder prefers GITHUB_SHA when present'
Assert-True (-not (Test-Path (Join-Path (Split-Path -Parent $scriptRoot) '.circleci\config.yml'))) 'CircleCI config removed'
foreach ($removedScript in @('circleci-release-build.ps1', 'emit-release-manifest.ps1', 'publish-github-release.ps1', 'release-preflight.ps1')) {
    Assert-True (-not (Test-Path (Join-Path $scriptRoot $removedScript))) "$removedScript removed"
}

Assert-True ($builderText -match '(?s)if \(-not \(Get-Command node -ErrorAction SilentlyContinue\)\) \{\s+foreach \(\$nodeRoot') 'release build adds fallback Node folders only when no Node is on PATH'

# #761: release binaries link the C runtime statically and the verifier rejects dynamic CRT imports.
Assert-True ($builderText -match [regex]::Escape('-C target-feature=+crt-static')) 'release build links the C runtime statically'
Assert-True ($builderText -match [regex]::Escape('$env:STATIC_VCRUNTIME = "false"')) 'release build keeps tauri-build from linking the UCRT dynamically'
Assert-True ($builderText -match [regex]::Escape('Push-Location -LiteralPath $desktopAppDir')) 'release build runs pnpm from the app folder so Corepack honors packageManager'
Assert-True ($builderText -match [regex]::Escape('Join-Path $env:LOCALAPPDATA ''Programs\nodejs''')) 'release build finds the per-user Node the prerequisite check accepts'
Assert-True ($prerequisiteText -match [regex]::Escape('$env:COREPACK_ENABLE_NETWORK = ''0''')) 'AssertOnly keeps Corepack offline'
$builderNodeMinimum = [regex]::Match($builderText, '\$minimumNodeVersion\s*=\s*''(v[\d.]+)''').Groups[1].Value
$prerequisiteNodeMinimum = [regex]::Match($prerequisiteText, '\$nodeFallbackVersion\s*=\s*''(v[\d.]+)''').Groups[1].Value
Assert-True ($builderNodeMinimum -and $builderNodeMinimum -eq $prerequisiteNodeMinimum) 'release build requires the same minimum Node as the prerequisites'
Assert-True ($builderText -match 'Assert-NodeMajor \$nodeVersion 24') 'release build checks the Node major before building'
Assert-True ($builderText -notmatch 'Add-PathIfPresent \(Join-Path \$env:LOCALAPPDATA ''Programs\\nodejs''\)') 'per-user Node is never prepended ahead of the validated Node'
Assert-True ($builderText -match [regex]::Escape('-WorkingDirectory $desktopAppDir')) 'release build runs the Tauri build from the app folder'
Assert-True ($builderText -notmatch '"--dir",\s*"apps\\desktop-tauri"') 'release build no longer runs pnpm from the source root'
Assert-True ($builderText -match '\$activePnpm -ne \$expectedPnpm') 'release build rejects a pnpm other than the pinned one'
Assert-True ($builderText -match [regex]::Escape('$env:CI = "true"')) 'release build keeps pnpm from prompting'
Assert-True ($prerequisiteText -match '(?s)function Add-PrerequisitePath.*?if \(\$AssertOnly\) \{\s*return') 'AssertOnly does not persist PATH changes'
$verifierText = Get-Content -Raw -LiteralPath (Join-Path $scriptRoot 'verify-windows-executables.ps1')
Assert-True ($verifierText -match 'Get-DynamicCrtImports \(Get-PeImportedDllNames') 'executable verifier rejects dynamic CRT imports'
Assert-Equal (@(Get-DynamicCrtImports @('KERNEL32.dll', 'VCRUNTIME140.dll', 'vcruntime140_1.dll', 'MSVCP140.dll', 'api-ms-win-crt-runtime-l1-1-0.dll', 'ucrtbase.dll', 'WS2_32.dll', 'api-ms-win-core-synch-l1-2-0.dll', 'msvcrt.dll', 'VCRUNTIME140D.dll', 'ucrtbased.dll')) -join ',') 'VCRUNTIME140.dll,vcruntime140_1.dll,MSVCP140.dll,api-ms-win-crt-runtime-l1-1-0.dll,ucrtbase.dll,VCRUNTIME140D.dll,ucrtbased.dll' 'dynamic CRT import classification'
Assert-Equal (@(Get-DynamicCrtImports @()).Count) 0 'no imports means no dynamic CRT'
$systemExe = Join-Path $env:SystemRoot 'System32\where.exe'
$systemImports = @(Get-PeImportedDllNames $systemExe)
Assert-True ($systemImports.Count -gt 0 -and ($systemImports | Where-Object { $_ -ieq 'KERNEL32.dll' -or $_ -like 'api-ms-win-core-*' })) "PE import reader lists the imports of $systemExe"
Assert-Throws { Get-PeImportedDllNames (Join-Path $scriptRoot 'release-pipeline-common.ps1') } 'PE import reader rejects a non-PE file'

Write-Host 'Release pipeline focused tests passed.'
