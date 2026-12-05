param(
  [string]$Version = "",
  [string]$BinPath = "",
  [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir = (Resolve-Path (Join-Path $ScriptDir "..\..")).Path

if ([string]::IsNullOrWhiteSpace($Version)) {
  $CargoToml = Get-Content (Join-Path $RootDir "desktop-gpui\Cargo.toml") -Raw
  if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
  } else {
    throw "Could not determine version from desktop-gpui/Cargo.toml"
  }
}

if ([string]::IsNullOrWhiteSpace($BinPath)) {
  $WorkspaceBin = Join-Path $RootDir "target\release\eigna-bots-desktop.exe"
  if (Test-Path $WorkspaceBin) {
    $BinPath = $WorkspaceBin
  } else {
    $BinPath = Join-Path $RootDir "desktop-gpui\target\release\eigna-bots-desktop.exe"
  }
}
if ([string]::IsNullOrWhiteSpace($OutDir)) {
  $OutDir = Join-Path $RootDir "desktop-gpui\dist"
}

if (-not (Test-Path $BinPath)) {
  throw "Release binary not found at $BinPath"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$OutFile = Join-Path $OutDir "Eigna-Bots-$Version-windows-x64-setup.exe"
$IconPath = Join-Path $RootDir "desktop-gpui\assets\icon.ico"
if (-not (Test-Path $IconPath)) {
  $IconPath = Join-Path $RootDir "desktop\src-tauri\icons\icon.ico"
}
$NsiPath = Join-Path $ScriptDir "eigna-bots.nsi"

$Makensis = Get-Command makensis -ErrorAction SilentlyContinue
if (-not $Makensis) {
  $Candidate = "C:\Program Files (x86)\NSIS\makensis.exe"
  if (Test-Path $Candidate) {
    $MakensisExe = $Candidate
  } else {
    throw "makensis not found on PATH or at $Candidate"
  }
} else {
  $MakensisExe = $Makensis.Source
}

& $MakensisExe `
  "/DVERSION=$Version" `
  "/DBIN_PATH=$BinPath" `
  "/DICON_PATH=$IconPath" `
  "/DOUT_FILE=$OutFile" `
  $NsiPath

if ($LASTEXITCODE -ne 0) {
  throw "makensis failed with exit code $LASTEXITCODE"
}

$Hash = (Get-FileHash -Algorithm SHA256 $OutFile).Hash.ToLower()
Write-Output "$Hash  $(Split-Path -Leaf $OutFile)"
Write-Output "Packaged: $OutFile"
