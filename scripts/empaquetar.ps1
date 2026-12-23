# Reúne los ejecutables ya compilados y la documentación en target\paquete, con su SHA-256.
# Uso, después de cargo build --release: .\scripts\empaquetar.ps1
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
$version = (Select-String -Path "$raiz\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$nombre = "chofikeyboard-$version-windows-x64"
$salida = "$raiz\target\paquete"
if (Test-Path $salida) { Remove-Item -Recurse -Force $salida }
$carpeta = New-Item -ItemType Directory -Force "$salida\$nombre"

$archivos = 'target\release\chofikeyboard.exe', 'target\release\chofikeyboard-cli.exe',
    'README.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'INVESTIGATION.md', 'docs'
foreach ($archivo in $archivos) { Copy-Item -Recurse "$raiz\$archivo" $carpeta }

$zip = "$salida\$nombre.zip"
Compress-Archive -Path $carpeta -DestinationPath $zip
Remove-Item -Recurse -Force $carpeta
$huella = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"$huella  $nombre.zip" | Set-Content -Encoding ascii "$zip.sha256"
Get-Item "$zip*" | Select-Object Name, Length
