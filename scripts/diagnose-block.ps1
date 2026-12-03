<#
.SYNOPSIS
  Diagnostica por que Windows bloquea el instalador de MinutasAI.

.DESCRIPTION
  Hay tres bloqueos distintos y cada uno se resuelve distinto:

    1. SmartScreen por reputacion (el aviso tiene "Mas informacion")
       Se resuelve con "Mas informacion -> Ejecutar de todas formas",
       o eliminos el "Mark of the Web" con Unblock-File.

    2. Smart App Control en modo de aplicacion (no hay "Ejecutar de
       todas formas" y no hay excepcion por aplicacion)
       Bloquea cualquier binario sin firmar, este o descargado.
       La unica salida es firmar el binario.

    3. Politica de empresa (AppLocker, WDAC o SmartScreen configurado
       por GPO) que bloquea el lanzador por nombre o ruta.

  Este script informa de cual de los tres es, sin cambiar nada.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts/diagnose-block.ps1
  powershell -ExecutionPolicy Bypass -File scripts/diagnose-block.ps1 -Installer .\MinutasAI_0.1.0_x64-setup.exe
#>
param(
  [string]$Installer
)

$ErrorActionPreference = "Continue"

function Section($title) {
  Write-Host ""
  Write-Host "=== $title ===" -ForegroundColor Cyan
}

Section "Smart App Control"

# 0 = apagado, 1 = evaluacion, 2 = aplicacion (forzado)
$state = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\CI\State" -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState
switch ($state) {
  0 { Write-Host "Apagado." -ForegroundColor Green }
  1 { Write-Host "En modo de evaluacion (todavia no bloquea)." -ForegroundColor Green }
  2 {
    Write-Host "EN MODO DE APLICACION: bloquea todo binario sin firmar." -ForegroundColor Red
    Write-Host "No hay excepcion por aplicacion. Hay que firmar el instalador." -ForegroundColor Yellow
  }
  default { Write-Host "No se pudo determinar (valor: $state)." }
}

Section "SmartScreen (politicas de empresa)"

$keys = @(
  "HKLM:\SOFTWARE\Policies\Microsoft\Windows\Windows Defender\SmartScreen",
  "HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender\SmartScreen"
)
foreach ($k in $keys) {
  $p = Get-ItemProperty $k -ErrorAction SilentlyContinue
  if ($p) {
    Write-Host "$k"
    $p.PSObject.Properties |
      Where-Object { $_.Name -notlike "PS*" } |
      ForEach-Object { Write-Host "  $($_.Name) = $($_.Value)" }
  }
}
if (-not ($keys | Where-Object { Test-Path $_ })) {
  Write-Host "Sin politicas de SmartScreen configuradas."
}

Section "AppLocker y WDAC"

$applocker = Get-ChildItem "HKLM:\SOFTWARE\Policies\Microsoft\Windows\SrpV2" -ErrorAction SilentlyContinue
if ($applocker) {
  Write-Host "Hay politicas de AppLocker/WDAC configuradas:" -ForegroundColor Yellow
  $applocker | ForEach-Object { Write-Host "  $($_.PSChildName)" }
  Write-Host "Consulta al equipo de TI: puede haber una regla que bloquee este instalador." -ForegroundColor Yellow
} else {
  Write-Host "Sin politicas de AppLocker/WDAC en este equipo."
}

Section "Mark of the Web del instalador"

if ($Installer) {
  if (-not (Test-Path $Installer)) {
    Write-Host "No existe: $Installer" -ForegroundColor Red
  } else {
    $motw = Get-Content $Installer -Stream Zone.Identifier -ErrorAction SilentlyContinue
    if ($motw) {
      Write-Host "El archivo downloaded lleva Mark of the Web (SmartScreen lo revisa):" -ForegroundColor Yellow
      $motw | ForEach-Object { Write-Host "  $($_.Trim())" }
      Write-Host "Se puede quitar con: Unblock-File -Path '$Installer'" -ForegroundColor Green
    } else {
      Write-Host "Sin Mark of the Web: no lo reviso por reputacion." -ForegroundColor Green
    }
  }
} else {
  Write-Host "Indica el instalador con -Installer para comprobarlo."
}

Section "Resumen"

if ($state -eq 2) {
  Write-Host "El bloqueo es Smart App Control. Firma el instalador (ver docs/FIRMA-CODIGO.md)." -ForegroundColor Yellow
} else {
  Write-Host "Se puede probar: clic derecho > Propiedades > Desbloquear, o 'Ejecutar de todas formas'." -ForegroundColor Yellow
  Write-Host "Si no alcanza, el bloqueo es Smart App Control o una politica de empresa: firma el instalador." -ForegroundColor Yellow
}
