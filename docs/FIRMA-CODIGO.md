# Firma de código en Windows

Sin firmar, Windows 11 bloquea el instalador con el aviso *"Windows protected
your PC"*. En este documento se explica qué lo bloquea, cómo diagnosticarlo y
cómo firmarlo con Azure Artifact Signing (la opción recomendada si tu
organización tiene acceso a Azure).

## Resumen para Infinite

| | |
|---|---|
| **Qué hay que usar** | Azure Artifact Signing, modelo **Public Trust** |
| **Por qué Public Trust** | Es el único que Smart App Control acepta (CA del Trusted Root Program de Microsoft) |
| **Infinite encaja** | Infinite Computer Solutions es de Virginia/Illinois (EE. UU.), dentro de las regiones admitidas |
| **Región sugerida** | `eastus` → `https://eastus.codesigning.azure.net` |
| **Quién lo hace** | El equipo de Azure de Infinite (hace falta una suscripción) |
| **Cuánto tarda** | La validación de identidad la hace Microsoft: **1 a 30 días hábiles** |
| **Mientras tanto** | Instalar el portable en ZIP, que no dispara la comprobación de reputación |

El orden de los pasos:

1. Azure: crear la cuenta y el perfil → `scripts/setup-artifact-signing.ps1`
2. Portal de Azure: pedir la validación de identidad (**esto es lo que tarda**)
3. Portal de Azure: crear la App Registration con el rol *Artifact Signing
   Certificate Profile Signer*
4. GitHub: crear tres secretos y tres variables
5. Publicar un tag: el release sale firmado

## 1. Qué bloquea el instalador

No es un solo bloqueo, son tres distintos y cada uno se resuelve distinto:

| Bloqueo | Síntoma | Se resuelve con |
|---|---|---|
| **SmartScreen por reputación** | Aviso "Windows protected your PC" con el enlace *More info* | *More info → Run anyway*, o quitar el Mark of the Web |
| **Smart App Control** (modo aplicación) | Aviso igual, **sin** *Run anyway* | Firmar el instalador |
| **Política de empresa** (AppLocker / WDAC / SmartScreen por GPO) | "This app has been blocked by your system administrator" | Firmar, o que TI lo autorice |

Smart App Control es el caso más común en equipos nuevos de Windows 11: no
tiene excepciones por aplicación, así que **solo la firma lo resuelve**.

### Diagnóstico en el equipo que bloquea

En el equipo donde falla, ejecuta:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/diagnose-block.ps1 `
  -Installer .\MinutasAI_0.1.0_x64-setup.exe
```

El script informa si Smart App Control está en modo aplicación, si hay
políticas de empresa y si el instalador lleva Mark of the Web. No cambia nada.

## 2. Solución inmediata (sin firmar)

Para un desbloqueo puntual en un equipo concreto:

```powershell
Unblock-File -Path .\MinutasAI_0.1.0_x64-setup.exe
```

O bien: clic derecho en el archivo → *Propiedades* → casilla *Desbloquear* →
*Aplicar*.

**Nota sobre el ZIP portable**: Windows no propaga el Mark of the Web desde
un ZIP a los archivos extraídos (a diferencia de una descarga directa del
`.exe`). Por eso `MinutasAI-portable.zip` suele instalarse sin avisos,
mientras que el `.exe` descargado sí los dispara. Es una buena opción para
equipos donde no se puede instalar nada sin firma.

### Si el equipo tiene Smart App Control en modo aplicación

Ahí no vale ni "Ejecutar de todas formas" ni `Unblock-File`: Windows bloquea
todo binario sin firma. Las salidas, en orden de coste:

1. **El portable en ZIP**, si el bloqueo es solo de reputación.
2. **Que TI lo autorice** con una política de WDAC/AppLocker que permita la
   ruta de instalación. Funciona aunque no haya firma, pero requiere que el
   equipo de TI escriba la política.
3. **Firmar el instalador** (sección 3), que es la solución de fondo.
4. **Desactivar Smart App Control** en ese equipo:
   *Configuración → Privacidad y seguridad → Seguridad de Windows →
   Control de aplicaciones y navegador → Control de aplicaciones inteligente →
   Desactivar*. Es irreversible sin reinstalar Windows, así que conviene
   reservarlo para pruebas.

## 3. Firmar con Azure Artifact Signing

Azure Artifact Signing (antes *Trusted Signing*) es el servicio de Microsoft
que permite firmar sin tener el certificado en el equipo: la clave privada
vive en Azure y solo se usa a través del servicio. El certificado resultante
lo emite una CA del Trusted Root Program de Microsoft, así que Windows lo
acepta sin avisos y Smart App Control lo permite.

### 3.1 Requisitos de la organización

- Suscripción de Azure y un tenant de Entra ID.
- La validación de identidad la hace Microsoft **a mano**: tarda de **1 a 30
  días hábiles** y hay que enviar documentación de la empresa (registro,
  factura con la razón social, etc.).
- **Restricción geográfica**: los certificados *Public Trust* solo se emiten a
  organizaciones en Estados Unidos, Canadá, UE, Reino Unido, Australia, Nueva
  Zelanda, Japón, Corea del Sur, Singapur, Suiza, Noruega e Israel. Infinite
  Computer Solutions tiene su sede en Virginia e Illinois, así que **cabe en
  Public Trust**.
- Rol *Artifact Signing Certificate Profile Signer* para la identidad que
  firma.

> **Public Trust es el único modelo que resuelve el bloqueo.** Smart App
> Control solo acepta certificados emitidos por una CA del *Microsoft Root
> Certificate Program*: un certificado de confianza privada, aunque esté
> instalado en el equipo, no sirve ([confirmado por Microsoft](https://learn.microsoft.com/en-us/answers/questions/6071318/smart-app-control-sac-blocks-my-locally-developed)).
> Private Trust está pensado para políticas de WDAC/App Control, no para
> SmartScreen ni Smart App Control.

#### Regiones con soporte

Artifact Signing solo funciona en estas regiones. El **endpoint tiene que
coincidir** con la región de la cuenta y del perfil; si no, la firma falla
con un 403:

| Región | Endpoint |
|---|---|
| Brazil South | `https://brazilsouth.codesigning.azure.net` |
| Central US | `https://centralus.codesigning.azure.net` |
| East US | `https://eastus.codesigning.azure.net` |
| Japan East | `https://japaneast.codesigning.azure.net` |
| Korea Central | `https://koreacentral.codesigning.azure.net` |
| North Central US | `https://northcentralus.codesigning.azure.net` |
| North Europe | `https://northeurope.codesigning.azure.net` |
| Poland Central | `https://polandcentral.codesigning.azure.net` |
| South Central US | `https://southcentralus.codesigning.azure.net` |
| Switzerland North | `https://switzerlandnorth.codesigning.azure.net` |
| West Central US | `https://westcentralus.codesigning.azure.net` |
| West Europe | `https://westeurope.codesigning.azure.net` |
| West US | `https://westus.codesigning.azure.net` |
| West US 2 | `https://westus2.codesigning.azure.net` |
| West US 3 | `https://westus3.codesigning.azure.net` |

Para una empresa de Virginia o Illinois serving, `eastus` es la opción más
cómoda (misma región que el resto de recursos de Azure).

### 3.2 Crear los recursos en Azure

El script `scripts/setup-artifact-signing.ps1` hace todo lo automatizable
(proveedor de recursos, extensión de la CLI, grupo de recursos, cuenta y
perfil de certificado). La validación de identidad es el único paso que
tiene que hacerse en el portal.

```powershell
# La primera vez: indica la region. El endpoint tiene que coincidir con ella.
./scripts/setup-artifact-signing.ps1 -Region eastus `
  -Account minutasaisigning -Profile minutasai
```

El script se detiene en el paso de la validación de identidad, que es el
único que no tiene CLI. En el portal de Azure:

1. **Artifact Signing Accounts** → `minutasaisigning` → **Identity
   validations** → **New Identity** → *Organization* → *Public* → **New
   organization validation**.
2. Rellenar con los datos de **Infinite Computer Solutions**:
   - *Organization Name*: Infinite Computer Solutions
   - *Website url*: https://infinite.com
   - *Primary Email*: el de una persona con dominio `infinite.com`
   - *Business Identifier*: el número de constitución de la empresa
   - *Street, City, State/Province, Postal code*: la dirección registrada
     (Virginia o Illinois)
3. Microsoft valida en 1 a 30 días hábiles. Cuando pase a *Completed*,
   copiar el **Identity validation Id** y volver a ejecutar el script con:

```powershell
$env:ARTIFACT_SIGNING_IDENTITY_VALIDATION_ID = "<id>"
./scripts/setup-artifact-signing.ps1 -Region eastus `
  -Account minutasaisigning -Profile minutasai
```

Los comandos que hace el script, por si se prefers hacerlos a mano:

```bash
# 1. Registrar el proveedor de recursos
az provider register --namespace Microsoft.CodeSigning

# 2. Crear el grupo de recursos y la cuenta (la region importa)
az group create --name minutasai-signing --location eastus
az artifact-signing create -n minutasaisigning -l eastus -g minutasai-signing --sku Basic

# 3. Crear el perfil de certificado
az artifact-signing certificate-profile create \
  -g minutasai-signing --account-name minutasaisigning \
  -n minutasai --profile-type PublicTrust \
  --identity-validation-id <ID-DE-VALIDACION>
```

### 3.3 Identidad que firma (App Registration)

Crea una App Registration en Entra ID con un secreto y asígnale el rol
*Artifact Signing Certificate Profile Signer*. Guarda como secretos de GitHub:

| Secreto de GitHub | Valor |
|---|---|
| `AZURE_CLIENT_ID` | Client ID de la App Registration |
| `AZURE_TENANT_ID` | Tenant ID |
| `AZURE_CLIENT_SECRET` | Secreto de la App Registration |

Y como **variables** de GitHub (no son secretas):

| Variable | Valor | Ejemplo |
|---|---|---|
| `ARTIFACT_SIGNING_ENDPOINT` | Endpoint regional | `https://eastus.codesigning.azure.net` |
| `AZURE_ARTIFACT_SIGNING_ACCOUNT` | Nombre de la cuenta | `minutasaisigning` |
| `AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE` | Nombre del perfil | `minutasai` |

> El endpoint tiene que coincidir **exactamente** con la región donde se
> crearon la cuenta y el perfil. Si no, la firma falla con un 403.

El script `scripts/setup-github-secrets.ps1` crea los seis de una vez, leyendo
los valores del entorno para que no queden en el historial del shell:

```powershell
$env:AZURE_CLIENT_ID = "<client-id>"
$env:AZURE_TENANT_ID = "<tenant-id>"
$env:AZURE_CLIENT_SECRET = "<secreto>"
./scripts/setup-github-secrets.ps1 -Endpoint https://eastus.codesigning.azure.net
```

### 3.4 Firmar en la compilación

`scripts/sign.ps1` envuelve `artifact-signing-cli`, que es la herramienta que
recomienda la propia documentación de Tauri para firmar con Artifact Signing.

Instala la herramienta en el equipo que compila:

```bash
cargo install artifact-signing-cli
```

También hace falta `signtool.exe`, que viene con el Windows SDK. Si el equipo
no lo tiene, el paquete NuGet `Microsoft.Windows.SDK.BuildTools` lo trae y se
puede instalar sin permisos de administrador:

```powershell
$dest = "$env:LOCALAPPDATA\Programs\windows-sdk-signtool"
Invoke-WebRequest "https://www.nuget.org/api/v2/package/Microsoft.Windows.SDK.BuildTools" -OutFile "$env:TEMP\sdk.zip"
Expand-Archive "$env:TEMP\sdk.zip" "$env:TEMP\sdk" -Force
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item "$env:TEMP\sdk\bin\*\x64\*" $dest -Recurse -Force
```

`scripts/sign.ps1` busca `signtool.exe` en el SDK instalado, en
`%LOCALAPPDATA%\Programs\windows-sdk-signtool` y en la variable
`SIGNTOOL_PATH`.

Con las variables de entorno anteriores definidas, firma a mano cualquier
binario:

```powershell
./scripts/sign.ps1 -Path src-tauri/target/release/minutasai.exe
```

Para que **Tauri** firme solo lo que hay que firmar (el `.exe` de la app, el
instalador NSIS, el MSI y los DLL que se empaquetan), hay que pasar el
comando de firma en la configuración. Tauri lo invoca una vez por archivo,
así que el comando debe aceptar la ruta del archivo:

```json
{
  "bundle": {
    "windows": {
      "signCommand": {
        "cmd": "powershell",
        "args": ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "../scripts/sign.ps1", "-Path", "%1"]
      }
    }
  }
}
```

Tauri resuelve las rutas relativas al directorio desde el que corre, por eso
`../scripts/sign.ps1` (desde `src-tauri/`).

**Importante**: esta configuración solo debe activarse cuando las variables
de Azure están presentes. Si no, la firma falla y la compilación se cae. Por
eso el repositorio la mantiene desactivada por defecto
(`src-tauri/tauri.conf.json` no firma nada) y el flujo de release la activa
con `src-tauri/tauri.signing.json`.

Tauri **restaura el binario sin firmar** después de empaquetar (lo parchea
entre el MSI y el NSIS), así que el portable hay que firmarlo aparte. De eso
se encarga `scripts/make-portable.ps1`, que ya llama a `scripts/sign.ps1`
cuando detecta `ARTIFACT_SIGNING_ENDPOINT`.

## 4. Firmado en GitHub Actions

El flujo de release firma los instaladores antes de publicarlos. Los pasos
que se añaden a `.github/workflows/release.yml` son:

```yaml
      - name: Instalar artifact-signing-cli
        if: vars.ARTIFACT_SIGNING_ENDPOINT != ''
        shell: pwsh
        run: |
          $dir = "$env:RUNNER_TEMP\artifact-signing-cli"
          New-Item -ItemType Directory -Force $dir | Out-Null
          Invoke-WebRequest -Uri "https://github.com/Levminer/artifact-signing-cli/releases/download/0.12.0/artifact-signing-cli.exe" -OutFile "$dir\artifact-signing-cli.exe"
          Add-Content -Path $env:GITHUB_PATH -Value "$dir"
          Write-Host "artifact-signing-cli=$dir\artifact-signing-cli.exe" >> $env:GITHUB_ENV

      - name: Azure login
        if: vars.ARTIFACT_SIGNING_ENDPOINT != ''
        uses: azure/login@v3
        with:
          client-id: ${{ secrets.AZURE_CLIENT_ID }}
          tenant-id: ${{ secrets.AZURE_TENANT_ID }}
          subscription-id: ${{ secrets.AZURE_SUBSCRIPTION_ID }}

      - uses: tauri-apps/tauri-action@v0
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
          AZURE_CLIENT_ID: ${{ secrets.AZURE_CLIENT_ID }}
          AZURE_TENANT_ID: ${{ secrets.AZURE_TENANT_ID }}
          AZURE_CLIENT_SECRET: ${{ secrets.AZURE_CLIENT_SECRET }}
          ARTIFACT_SIGNING_ENDPOINT: ${{ vars.ARTIFACT_SIGNING_ENDPOINT }}
          AZURE_ARTIFACT_SIGNING_ACCOUNT: ${{ vars.AZURE_ARTIFACT_SIGNING_ACCOUNT }}
          AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE: ${{ vars.AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE }}
        with:
          tagName: ${{ github.ref_name }}
          releaseName: "MinutasAI ${{ github.ref_name }}"
          releaseDraft: false
          prerelease: false
          config: ${{ vars.ARTIFACT_SIGNING_ENDPOINT != '' && 'src-tauri/tauri.signing.json' || '' }}
```

El parámetro `config` de `tauri-action` es lo que activa la firma: Tauri
firma el `.exe` de la app, el instalador NSIS, el MSI y los DLL que se
empaquetan, en el orden correcto.

Los pasos de firma están condicionados a que exista
`ARTIFACT_SIGNING_ENDPOINT`. Si no está configurada, el release sale sin
firmar y el flujo sigue funcionando.

### Alternativa con la action oficial de Azure

La action `azure/artifact-signing-action` gestiona el SDK y el timestamp por
su cuenta, pero firma los archivos **después** de compilar, así que el
`.exe` que va dentro del instalador queda sin firmar. Para el instalador que
descarga el usuario final es suficiente:

```yaml
      - uses: azure/artifact-signing-action@v2
        with:
          endpoint: ${{ vars.ARTIFACT_SIGNING_ENDPOINT }}
          signing-account-name: ${{ vars.AZURE_ARTIFACT_SIGNING_ACCOUNT }}
          certificate-profile-name: ${{ vars.AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE }}
          files: |
            src-tauri/target/release/bundle/nsis/MinutasAI_0.1.0_x64-setup.exe
            src-tauri/target/release/bundle/msi/MinutasAI_0.1.0_x64_en-US.msi
          file-digest: SHA256
          timestamp-rfc3161: http://timestamp.acs.microsoft.com
          timestamp-digest: SHA256
```

## 5. Alternativa: certificado de una CA comercial

Si Artifact Signing no encaja (fuera de las regiones admitidas, o sin
suscripción), se puede usar un certificado OV de una CA (DigiCert, Sectigo,
GlobalSign...). Desde junio de 2023 la clave privada debe estar en un
dispositivo físico (token o HSM en la nube), no en un `.pfx`.

En ese caso, Tauri puede firmar con el certificado instalado en el almacén
de Windows:

```json
{
  "bundle": {
    "windows": {
      "certificateThumbprint": "<HUELLA SHA1>",
      "digestAlgorithm": "sha256",
      "timestampUrl": "http://timestamp.digicert.com"
    }
  }
}
```

Y en GitHub Actions, importando el `.pfx` antes de compilar:

```yaml
      - name: Importar el certificado
        shell: pwsh
        env:
          WINDOWS_CERTIFICATE: ${{ secrets.WINDOWS_CERTIFICATE }}
          WINDOWS_CERTIFICATE_PASSWORD: ${{ secrets.WINDOWS_CERTIFICATE_PASSWORD }}
        run: |
          New-Item -ItemType Directory -Path certificate
          Set-Content -Path certificate/tempCert.txt -Value $env:WINDOWS_CERTIFICATE
          certutil -decode certificate/tempCert.txt certificate/certificate.pfx
          Remove-Item certificate/tempCert.txt
          Import-PfxCertificate -FilePath certificate/certificate.pfx -CertStoreLocation Cert:\CurrentUser\My -Password (ConvertTo-SecureString -String $env:WINDOWS_CERTIFICATE_PASSWORD -Force -AsPlainText)
```

## 6. Nota sobre la reputación de SmartScreen

Firmar evita el aviso, pero SmartScreen también juzga la **reputación del
archivo** (cuántas veces se ha descargado). Un binario recién firmado y
publicado por primera vez puede seguir mostrando aviso hasta que acumule
descargas. Opciones para acelerar:

- Publicar el instalador en el Microsoft Store o en winget.
- Enviar el archivo a revisión manual:
  <https://www.microsoft.com/en-us/wdsi/filesubmission/>
- Distribuir el portable en ZIP (no dispara la comprobación de reputación).

## Referencias

- [Firma en Windows con Tauri](https://v2.tauri.app/distribute/sign/windows/)
- [Azure Artifact Signing: guía de inicio](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)
- [Modelos de confianza de Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/concept-trust-models)
- [Smart App Control](https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/overview)
