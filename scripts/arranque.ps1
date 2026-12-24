# Arranque con Windows: acceso directo en la carpeta Inicio, y abre la burbuja.
# Para quitarlo: scripts\arranque.ps1 -Quitar
param([switch]$Quitar)
$ErrorActionPreference = 'Stop'
$acceso = Join-Path ([Environment]::GetFolderPath('Startup')) 'Burbuja de Tokens.lnk'
if ($Quitar) {
    if (Test-Path -LiteralPath $acceso) { Remove-Item -LiteralPath $acceso }
    "Quitado: $acceso"
    return
}
$programa = Join-Path $env:USERPROFILE '.burbuja\bin\burbuja.exe'
if (-not (Test-Path -LiteralPath $programa)) { throw "Falta $programa" }
$enlace = (New-Object -ComObject WScript.Shell).CreateShortcut($acceso)
$enlace.TargetPath = $programa
$enlace.Arguments = '--hidden'
$enlace.WorkingDirectory = Split-Path $programa
$enlace.Description = 'Burbuja de Tokens'
$enlace.Save()
# El Explorador la abre igual que al iniciar Windows.
explorer.exe "$acceso"
"Creado: $acceso"
