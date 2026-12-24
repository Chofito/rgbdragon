# Prepara esta sesión de PowerShell para compilar la app con Rust GNU, sin Visual Studio
# ni el SDK de Windows. Uso, desde la raíz del proyecto:
#   . .\scripts\entorno-gnu.ps1
#   cargo build --release --locked
# La primera vez descarga w64devkit en .tools, fuera de Git. Son 70 MB, y 750 MB en disco. No instala nada
# ni cambia la configuración del equipo.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$raiz = Split-Path $PSScriptRoot
$tools = Join-Path $raiz '.tools'
$shaders = Join-Path $tools 'shaders'
New-Item -ItemType Directory -Force $shaders | Out-Null

# 1. dlltool, as y windres, que Rust GNU no incluye. Versión fijada y verificada.
$version = '2.12.1'
$huellaKit = '4b83a2d99084cd47a63d7845cfcf6cb21423a2b941ef59f7b17d152d82e3333a'
$kit = Join-Path $tools "w64devkit-$version"
if (-not (Test-Path (Join-Path $kit 'w64devkit\bin\windres.exe'))) {
    $paquete = Join-Path $tools 'w64devkit.7z'
    Invoke-WebRequest "https://github.com/skeeto/w64devkit/releases/download/v$version/w64devkit-x64-$version.7z.exe" -OutFile $paquete
    if ((Get-FileHash $paquete -Algorithm SHA256).Hash -ne $huellaKit) {
        Remove-Item $paquete
        throw 'La descarga de w64devkit no coincide con la huella esperada.'
    }
    New-Item -ItemType Directory -Force $kit | Out-Null
    # Se extrae con tar de Windows, sin ejecutar el autoextraíble.
    & "$env:SystemRoot\System32\tar.exe" -xf $paquete -C $kit
    if ($LASTEXITCODE) { throw 'No se pudo descomprimir w64devkit.' }
    Remove-Item $paquete
    # Con este nombre a la vista, Rust dejaría de usar su propio enlazador.
    Remove-Item (Join-Path $kit 'w64devkit\bin\x86_64-w64-mingw32-gcc.exe')
}
$bin = Join-Path $kit 'w64devkit\bin'
# Al final del PATH, para no tapar otras herramientas.
if (($env:Path -split ';') -notcontains $bin) { $env:Path += ";$bin" }

# 2. Sombreadores de GPUI, compilados con la biblioteca que Windows ya incluye.
Push-Location $raiz
try {
    if ((rustc -vV | Out-String) -notmatch 'host: .*windows-gnu') {
        throw 'Este script es para la cadena GNU. Con MSVC basta con cargo build.'
    }
    cargo fetch --locked --target x86_64-pc-windows-gnu
    $datos = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-gnu | ConvertFrom-Json
    $render = $datos.packages | Where-Object name -EQ 'gpui_renderer_d3d11'
    $fuente = Join-Path (Split-Path $render.manifest_path) 'src\shaders.hlsl'
}
finally { Pop-Location }

$marca = Join-Path $shaders 'origen.txt'
$huella = (Get-FileHash $fuente).Hash
if (-not (Test-Path $marca) -or (Get-Content $marca) -ne $huella) {
    if (-not ('Rgbdragon.D3D' -as [type])) {
        Add-Type -Namespace Rgbdragon -Name D3D -MemberDefinition @'
[DllImport("d3dcompiler_47.dll", CharSet = CharSet.Unicode)]
public static extern int D3DCompileFromFile(string file, IntPtr defines, IntPtr include,
    [MarshalAs(UnmanagedType.LPStr)] string entry, [MarshalAs(UnmanagedType.LPStr)] string target,
    uint flags1, uint flags2, out IntPtr code, out IntPtr errors);
[DllImport("d3dcompiler_47.dll", CharSet = CharSet.Unicode)]
public static extern int D3DWriteBlobToFile(IntPtr blob, string file, bool overwrite);
'@
    }
    foreach ($modulo in 'quad', 'opaque_quad', 'shadow', 'path_tile', 'underline',
        'monochrome_sprite', 'subpixel_sprite', 'polychrome_sprite') {
        foreach ($etapa in @('vertex', 'vs'), @('fragment', 'ps')) {
            $codigo = [IntPtr]::Zero; $errores = [IntPtr]::Zero
            $entrada = "${modulo}_$($etapa[0])"
            # 0x8000 es el nivel de optimización 3, igual que fxc /O3.
            $r = [Rgbdragon.D3D]::D3DCompileFromFile($fuente, 0, 0, $entrada, "$($etapa[1])_4_1", 0x8000, 0, [ref]$codigo, [ref]$errores)
            if ($r -lt 0) { throw "No se pudo compilar el sombreador $entrada (0x$('{0:X8}' -f $r))." }
            $r = [Rgbdragon.D3D]::D3DWriteBlobToFile($codigo, (Join-Path $shaders "${modulo}_$($etapa[1]).cso"), $true)
            if ($r -lt 0) { throw "No se pudo guardar el sombreador $entrada." }
        }
    }
    Set-Content $marca $huella
}
$env:GPUI_SHADERS_DIR = $shaders
Write-Host 'Entorno GNU listo en esta sesión.'
