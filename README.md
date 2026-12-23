# chofikeyboard

CLI experimental en Rust para investigar el Redragon UCAL K673 PRO en Windows 11. El [informe de la Fase 1](INVESTIGATION.md) reúne el inventario, los protocolos conocidos y los límites de la evidencia.

**Esta versión solo inspecciona descriptores y simula colores en memoria.** No puede enviar informes HID, cambiar el color real, leer el perfil, capturar pulsaciones o audio ni actualizar el firmware. Funciona sin abrir la aplicación de Redragon. No requiere Python ni una interfaz gráfica.

## Uso en PowerShell

Desde la raíz del proyecto, después de compilar o con el ejecutable local ya generado, ejecuta cualquiera de estos comandos.

```powershell
.\target\release\chofikeyboard.exe devices
.\target\release\chofikeyboard.exe info
.\target\release\chofikeyboard.exe color "#FF0055" --dry-run
.\target\release\chofikeyboard.exe color "#FF0055" --dry-run --live
```

| Comando | Resultado |
| --- | --- |
| `devices` | Colecciones de fabricante conocidas presentes. Muestra VID/PID, interfaz, colección, página, uso, longitudes máximas en bytes e identificadores en hexadecimal. `-` indica ausencia de ese tipo de informe. |
| `info` | Busca un único receptor con el descriptor esperado. Termina con error si falta, es ambiguo o difiere. No comprueba el enlace por radio. |
| `color … --dry-run` | Simula pasar de Rainbow a Steady en un perfil ficticio y muestra los bytes que cambiarían. |
| `color … --dry-run --live` | Calcula un cuadro RGB temporal USB hipotético para la variante `0x73`. No transmite, no consulta el perfil y no escucha música. |

En PowerShell usa comillas para que `#` no inicie un comentario. La simulación también acepta `FF0055`. Sin `--dry-run` se rechaza cualquier comando de color. No hay opción para habilitar escrituras. La simulación funciona incluso sin teclado.

## Compilar y probar

Con [Rust estable](https://rust-lang.org/tools/install/) para Windows x64 y soporte para la edición 2024, abre PowerShell en la raíz del repositorio. Si acabas de instalar Rust, reinicia el editor para que detecte Cargo.

Si usas MSVC con las herramientas de compilación C++ de Visual Studio y el SDK de Windows, puedes pasar directamente a la compilación. Si falta el enlazador de Microsoft o Cargo encuentra el `link.exe` de Coreutils, puedes usar GNU para este proyecto. Ejecuta una sola vez en la carpeta del repositorio.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal --component rustfmt --component clippy
rustup override set stable-x86_64-pc-windows-gnu
rustup show active-toolchain
```

La [selección por directorio de rustup](https://rust-lang.github.io/rustup/overrides.html) conserva la configuración predeterminada de los demás proyectos. Se revierte con `rustup override unset` desde esta carpeta.

### Compilación y pruebas

```powershell
cargo build --locked --release
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

Las pruebas no necesitan hardware. Las carpetas `.reference` y `target` quedan fuera de Git. El ejecutable de desarrollo no está firmado ni validado en otros equipos.

## Organización

- [src/main.rs](src/main.rs) interpreta los argumentos y separa simulación e inspección.
- [src/device.rs](src/device.rs) define las identidades candidatas y las reglas de selección.
- [src/windows.rs](src/windows.rs) enumera dispositivos presentes con Configuration Manager y analiza descriptores con el parser HID de Windows.
- [src/lighting.rs](src/lighting.rs) calcula cambios de iluminación sobre datos ficticios y píxeles en RAM.
- [tests/protocol_evidence.rs](tests/protocol_evidence.rs) reproduce los límites de la evidencia sobre integridad y fragmentación.

La aplicación no admite comandos arbitrarios. Un futuro transporte activo requerirá una etapa independiente y autorización del propietario.

## Licencia y atribución

[MIT](LICENSE). La estructura del perfil, la paleta y los índices de iluminación proceden de [K673 Control de A7ALABS](https://github.com/A7ALABS/redragon-k673-macos/tree/86ff84757449a07c5f917116f9f451380caf862e), © 2026 A7ALABS. Se conserva su aviso MIT y el de las [dependencias de Windows](THIRD_PARTY_NOTICES.md). Las demás fuentes se usaron como referencias técnicas. No se incluyen archivos del fabricante, capturas externas ni código de plugins de terceros. Proyecto independiente de Redragon.
