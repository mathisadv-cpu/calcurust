# Installe Calcurust pour l'utilisateur courant (sans droits administrateur) :
#  - copie l'application dans %LOCALAPPDATA%\Programs\Calcurust
#  - ajoute un raccourci au menu Demarrer
#  - associe la touche Calculatrice du clavier a Calcurust
# Utilise l'executable voisin ou compile s'il existe, sinon telecharge la derniere version.
# Desinstallation : .\install.ps1 -Uninstall
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'

$dir = Join-Path $env:LOCALAPPDATA 'Programs\Calcurust'
$exe = Join-Path $dir 'calcurust.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Calcurust.lnk'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\AppKey\18'

# Ferme uniquement la copie installee.
Get-Process calcurust -ErrorAction SilentlyContinue | Where-Object Path -eq $exe | Stop-Process -Force
Start-Sleep -Milliseconds 300

if ($Uninstall) {
    foreach ($path in $exe, (Join-Path $dir 'calcurust.old'), $shortcut, $key) {
        if (Test-Path $path) { Remove-Item $path -Force }
    }
    if ((Test-Path $dir) -and -not (Get-ChildItem $dir)) { Remove-Item $dir }
    Write-Host 'Calcurust est desinstalle. La touche Calculatrice ouvre de nouveau celle de Windows.'
    return
}

New-Item -ItemType Directory -Force $dir | Out-Null
$local = @("$PSScriptRoot\calcurust.exe", "$PSScriptRoot\target\release\calcurust.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if ($local) {
    Copy-Item $local $exe -Force
} else {
    [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
    $url = 'https://github.com/mathisadv-cpu/calcurust/releases/latest/download/calcurust.exe'
    Invoke-WebRequest $url -OutFile $exe -UseBasicParsing
}

$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $exe
$link.Save()

New-Item -Path $key -Force | Out-Null
Set-ItemProperty -Path $key -Name ShellExecute -Value $exe

Write-Host "Calcurust est installe dans $dir"
