param(
    [string]$Version = "1.0.0",
    [string]$BinDir = "rust\target\release",
    [string]$OutDir = "rust\dist"
)

$ErrorActionPreference = "Stop"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Resolve-Path (Join-Path $ScriptDir "..\..")
$ResolvedBin = Resolve-Path $BinDir
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutMsi = Join-Path (Resolve-Path $OutDir) "Dictator-$Version-x86_64.msi"

if (-not (Get-Command wix -ErrorAction SilentlyContinue)) {
    Write-Host "Installing WiX Toolset v4 CLI..."
    dotnet tool install --global wix --version 5.0.2
    $env:PATH = "$env:USERPROFILE\.dotnet\tools;$env:PATH"
}

Write-Host "Building MSI: $OutMsi"
wix build `
    -arch x64 `
    -pdbtype none `
    -d "ProductVersion=$Version" `
    -d "BinDir=$ResolvedBin" `
    -d "RepoRoot=$RepoRoot" `
    -o "$OutMsi" `
    (Join-Path $ScriptDir "dictator.wxs")

Get-Item "$OutMsi" | Format-List Name, Length
