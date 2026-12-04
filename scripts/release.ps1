<#
.SYNOPSIS
    Publishes a Cena version: builds the app, packs it with Velopack and uploads the
    installer and the update packages to this repository's GitHub Releases.

.DESCRIPTION
    Installed copies check those releases and update themselves. The version comes from
    crates/cena/Cargo.toml; bump it (and commit and push) before publishing.

    Needs the GitHub CLI logged in (gh auth login) and vpk with the same version as the
    velopack crate (dotnet tool install -g vpk --version <version>).

.EXAMPLE
    ./scripts/release.ps1
    Publishes the version in crates/cena/Cargo.toml.

.EXAMPLE
    ./scripts/release.ps1 -DryRun
    Builds and packs into target/velopack/releases without publishing.

.EXAMPLE
    ./scripts/release.ps1 -Notes "Per-object light settings"
#>
[CmdletBinding()]
param(
    [switch]$DryRun,
    [string]$Notes = ''
)

# Not 'Stop': Windows PowerShell turns a native tool's stderr (cargo's progress) into
# errors when the output is redirected. Native commands are checked by exit code instead,
# and cmdlets that must not fail say -ErrorAction Stop.
$ErrorActionPreference = 'Continue'

$Root = Split-Path -Parent $PSScriptRoot
$Repo = 'romulogdonadoni/cena'
$RepoUrl = "https://github.com/$Repo"
$PackId = 'Cena'

function Write-Step([string]$Message) {
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Stop-Release([string]$Message) {
    Write-Host "error: $Message" -ForegroundColor Red
    exit 1
}

function Assert-ExitCode([string]$What) {
    if ($LASTEXITCODE -ne 0) { Stop-Release "$What failed (exit code $LASTEXITCODE)" }
}

# --- Version and tools ---------------------------------------------------------------

$manifest = Get-Content (Join-Path $Root 'crates/cena/Cargo.toml') -Raw -ErrorAction Stop
if ($manifest -notmatch '(?m)^version\s*=\s*"([^"]+)"') {
    Stop-Release 'no version in crates/cena/Cargo.toml'
}
$Version = $Matches[1]
$Tag = "v$Version"
if ($manifest -notmatch '(?m)^velopack\s*=\s*"=([^"]+)"') {
    Stop-Release 'the velopack crate must be pinned (velopack = "=x.y.z") in crates/cena/Cargo.toml'
}
$VelopackVersion = $Matches[1]

Write-Step "Cena $Version -> $Repo$(if ($DryRun) { ' (dry run: nothing is published)' })"

if (-not (Get-Command vpk -ErrorAction SilentlyContinue)) {
    Stop-Release "vpk not found. Install it: dotnet tool install -g vpk --version $VelopackVersion"
}
$vpkVersion = (dotnet tool list -g | Select-String -Pattern '^\s*vpk\s+(\S+)').Matches.Groups[1].Value
if ($vpkVersion -ne $VelopackVersion) {
    Stop-Release "vpk is $vpkVersion but the velopack crate is $VelopackVersion. Run: dotnet tool update -g vpk --version $VelopackVersion"
}
gh auth status *> $null
if ($LASTEXITCODE -ne 0) { Stop-Release 'the GitHub CLI is not logged in. Run: gh auth login' }

if (-not $DryRun) {
    $dirty = git -C $Root status --porcelain
    if ($dirty) { Stop-Release 'there are uncommitted changes; commit them so the release matches a commit' }
    git -C $Root fetch origin --quiet
    Assert-ExitCode 'git fetch'
    $head = git -C $Root rev-parse HEAD
    $remote = git -C $Root rev-parse '@{u}'
    if ($head -ne $remote) { Stop-Release 'HEAD is not pushed; push it so the release matches the published source' }
    gh release view $Tag --repo $Repo --json tagName *> $null
    if ($LASTEXITCODE -eq 0) { Stop-Release "$Tag is already published; bump the version in crates/cena/Cargo.toml" }
}

# --- Build ---------------------------------------------------------------------------

Write-Step 'Building the app'
cargo build --release --locked -p cena --manifest-path (Join-Path $Root 'Cargo.toml')
Assert-ExitCode 'cargo build'

$work = Join-Path $Root 'target/velopack'
$publishDir = Join-Path $work 'publish'
$releasesDir = Join-Path $work 'releases'
Remove-Item -Recurse -Force $publishDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $publishDir, $releasesDir -ErrorAction Stop | Out-Null
Copy-Item (Join-Path $Root 'target/release/cena.exe') $publishDir -ErrorAction Stop

# --- Pack ----------------------------------------------------------------------------

$token = gh auth token

# A dry run leaves this version's packages and release lists behind, and vpk refuses to
# pack a version it already sees. Start from only the published packages.
Get-ChildItem $releasesDir -File |
    Where-Object { $_.Name -like "*-$Version-*" -or $_.Extension -in '.json', '.exe' -or $_.Name -eq 'RELEASES' } |
    Remove-Item -Force -ErrorAction Stop

Write-Step 'Fetching the latest published release (for delta updates)'
vpk download github --repoUrl $RepoUrl --token $token --outputDir $releasesDir
if ($LASTEXITCODE -ne 0) { Write-Warning 'no earlier release downloaded; this one ships without a delta' }

Write-Step 'Packing with Velopack'
$packArgs = @(
    'pack',
    '--packId', $PackId,
    '--packVersion', $Version,
    '--packDir', $publishDir,
    '--mainExe', 'cena.exe',
    '--runtime', 'win-x64',
    # Only the installer and the update packages; no portable zip.
    '--noPortable',
    '--packTitle', 'Cena',
    '--packAuthors', 'Cena',
    '--icon', (Join-Path $Root 'crates/cena/assets/cena.ico'),
    '--outputDir', $releasesDir
)
if ($Notes) {
    $notesFile = Join-Path $work 'notes.md'
    Set-Content -Path $notesFile -Value $Notes -Encoding utf8 -ErrorAction Stop
    $packArgs += @('--releaseNotes', $notesFile)
}
vpk @packArgs
Assert-ExitCode 'vpk pack'

if ($DryRun) {
    Write-Step "Dry run done: packages in $releasesDir"
    exit 0
}

# --- Publish -------------------------------------------------------------------------

# Tag the source the release is built from first, so the release attaches to it.
git -C $Root tag $Tag
Assert-ExitCode 'git tag'
git -C $Root push origin $Tag
Assert-ExitCode 'git push of the tag'

Write-Step "Publishing $Tag"
vpk upload github --repoUrl $RepoUrl --token $token --outputDir $releasesDir `
    --publish --releaseName "Cena $Version" --tag $Tag
Assert-ExitCode 'vpk upload'

Write-Step "Published: $RepoUrl/releases/tag/$Tag"
Write-Host "Installer: $RepoUrl/releases/latest/download/$PackId-win-Setup.exe"
