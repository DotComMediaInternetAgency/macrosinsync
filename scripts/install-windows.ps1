# Installs a built NSIS installer. Run only on an explicit request.
param(
    [string]$Installer = ""
)

$ErrorActionPreference = "Stop"
$processes = Get-Process -Name "macros-in-sync" -ErrorAction SilentlyContinue
if ($processes) {
    $processes | Stop-Process -Force
    foreach ($process in $processes) {
        Wait-Process -Id $process.Id -Timeout 10 -ErrorAction SilentlyContinue
    }
}

if (-not $Installer) {
    $newest = Get-ChildItem "src-tauri\target\release\bundle\nsis\*-setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1
    if (-not $newest) { throw "No installer found under src-tauri\target\release\bundle\nsis." }
    $Installer = $newest.FullName
}
$installerPath = (Resolve-Path -LiteralPath $Installer).Path

$install = Start-Process -FilePath $installerPath -ArgumentList "/S" -Wait -PassThru
if ($install.ExitCode -ne 0) {
    throw "Macros in Sync installer failed with exit code $($install.ExitCode)."
}

$installedExe = Join-Path $env:ProgramFiles "Macros in Sync\macros-in-sync.exe"
if (-not (Test-Path -LiteralPath $installedExe)) {
    throw "Macros in Sync was not found at $installedExe after installation."
}
Start-Process -FilePath $installedExe
