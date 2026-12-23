# chofikeyboard

CLI experimental en Rust para investigar el Redragon UCAL K673 PRO en Windows 11. El [informe](INVESTIGATION.md) reúne el inventario, los protocolos conocidos y los límites de la evidencia.

**La versión 0.6 puede identificar el teclado, respaldar su perfil de iluminación y enviar color temporal por USB, fijo o según la música que suena, la portada del disco y las teclas que pulsas.** Cada operación requiere consentimiento explícito. La CLI no puede escribir ni restaurar perfiles ni actualizar el firmware. Tampoco guarda audio, portadas ni pulsaciones. Funciona sin abrir el programa de Redragon.

En la [unidad probada](INVESTIGATION.md#fase-2a), USB y 2.4 GHz devolvieron la misma firma `03 00 00 00 00 BA`. Corresponde a la entrada PRO-MAX de los archivos locales de Redragon. El [perfil de 128 bytes](INVESTIGATION.md#fase-2b) se leyó completo por ambas conexiones. El color temporal por USB [funcionó sin cambiar el perfil](INVESTIGATION.md#fase-2c), con un incidente de teclado pendiente de aclarar.

## Uso en PowerShell

Desde la raíz del proyecto, después de compilar o con el ejecutable local ya generado, ejecuta cualquiera de estos comandos.

```powershell
.\target\release\chofikeyboard.exe devices
.\target\release\chofikeyboard.exe info
.\target\release\chofikeyboard.exe identify usb --dry-run
.\target\release\chofikeyboard.exe identify 2.4g --dry-run
.\target\release\chofikeyboard.exe profile usb --dry-run
.\target\release\chofikeyboard.exe profile 2.4g --dry-run
.\target\release\chofikeyboard.exe color "#FF0055" --dry-run
.\target\release\chofikeyboard.exe live "#FF0055" --dry-run
.\target\release\chofikeyboard.exe pulse volumen --dry-run
.\target\release\chofikeyboard.exe music portada --dry-run
```

| Comando | Resultado |
| --- | --- |
| `devices` | Colecciones de fabricante conocidas presentes. Muestra VID/PID, interfaz, colección, página, uso, longitudes máximas en bytes e identificadores en hexadecimal. `-` indica ausencia de ese tipo de informe. |
| `info` | Busca un único receptor con el descriptor esperado. Termina con error si falta, es ambiguo o difiere. No comprueba el enlace por radio. |
| `color … --dry-run` | Simula pasar de Rainbow a Steady en un perfil ficticio y muestra los bytes que cambiarían. |
| `live … --dry-run` | Construye en memoria el cuadro de color temporal por USB. No transmite ni consulta el perfil. |
| `pulse … --dry-run` | Muestra durante 10 segundos el volumen, el pico de audio y el color que les corresponde. No abre el teclado. |
| `music … --dry-run` | Dibuja el efecto en la consola durante 15 segundos con el audio y la portada reales. Las pulsaciones son ficticias y no abre el teclado. |

En PowerShell usa comillas para que `#` no inicie un comentario. La simulación también acepta `FF0055`. El comando `color` solo existe como simulación. Las simulaciones funcionan incluso sin teclado.

## Identificación por conexión

Elige una sola ruta. `probe`, `identify` y `profile` simulan por defecto, sin abrir dispositivos. Agregar `--confirm` autoriza exclusivamente la operación indicada en esa invocación. Antes de una consulta activa, cierra cualquier otro programa que controle el teclado. No cambies la conexión durante la consulta.

| Operación solicitada | Comportamiento con `--confirm` |
| --- | --- |
| `probe usb` | Comprueba el descriptor USB local sin enviar informes. No se conoce una consulta de enlace por cable equivalente al comando de radio. |
| `identify usb` | Solicita la firma con un Feature de 520 bytes y lee la respuesta. Es una operación activa aunque su finalidad sea consultar. |
| `probe 2.4g` | Pregunta una vez por el estado de enlace al receptor. |
| `identify 2.4g` | Comprueba el enlace en la misma sesión. Si está activo, espera un segundo y pide la firma. No es necesario ejecutar `probe` antes. |
| `profile usb` o `profile 2.4g` | Identifica primero el teclado y continúa solo si la firma es `0xBA`. Lee el perfil dos veces y guarda un JSON si ambas lecturas son válidas e iguales. |

Por ejemplo, `cargo run --release -- identify usb --confirm` ejecuta la consulta real por cable. Para identificar por radio, con el teclado ya enlazado al receptor, la invocación independiente es `cargo run --release -- identify 2.4g --confirm`.

La CLI exige una sola colección candidata y las características observadas en este equipo. Al abrirla verifica de nuevo VID, PID, revisión USB y capacidades. Las revisiones permitidas son `2001` para el cable y `0102` para el receptor. No sustituye un transporte por otro ni repite envíos. Ante una respuesta inesperada, guarda el diagnóstico y revisa el motivo antes de volver a consultar.

Las consultas activas tienen tres segundos de plazo, ocho en el caso de `profile`, y hasta 250 ms adicionales para cancelar E/S pendiente. La CLI usa un mutex local y abre sin compartir únicamente la colección de fabricante elegida durante la consulta. Las colecciones de escritura de texto, ratón y controles multimedia permanecen fuera de la operación. Si Windows informa de una infracción de uso compartido, no se envía nada.

La consola muestra los informes de diagnóstico por stderr. En USB se resume el relleno del envío y se muestra solo el inicio de cada respuesta. La CLI no guarda archivos de registro automáticamente. Una firma coincidente no prueba que sea seguro escribir RGB.

## Respaldo del perfil

`profile` crea la carpeta `backups` en el directorio desde el que se ejecuta y comprueba que pueda escribir en ella antes de abrir el teclado. Nunca sobrescribe un archivo existente. La carpeta queda fuera de Git.

```powershell
cargo run --release -- profile usb --confirm
cargo run --release -- verify backups\ARCHIVO.json
cargo run --release -- compare backups\PRIMERO.json backups\SEGUNDO.json
```

`verify` y `compare` trabajan solo con archivos, sin abrir el teclado. `verify` valida el formato, la firma y el SHA-256, y muestra el efecto, el brillo, la velocidad y el tiempo de reposo según los campos documentados por A7ALABS. `compare` enumera los bytes que difieren.

El respaldo contiene los 128 bytes del perfil. **No incluye la paleta, los colores por tecla, las macros ni las asignaciones de teclas.** Todavía no hay un comando para restaurarlo. Conserva un respaldo por conexión, porque en la unidad probada difieren en un byte de significado desconocido.

## Color temporal por USB

```powershell
cargo run --release -- live "#FF0055" backups\RESPALDO-USB.json --confirm
```

> **No escribas hasta que termine el comando.** En la primera ejecución real el color se vio bien, pero una tecla se quedó repitiendo cuando se apagó y volvió el efecto normal. La causa no está confirmada. Los detalles están en la [Fase 2C](INVESTIGATION.md#fase-2c).

El comando exige la firma `0xBA` y un perfil actual idéntico al respaldo USB indicado. Si algo difiere, no envía color. Después transmite el mismo cuadro hasta 30 veces en 3 segundos, sin superar 10 por segundo, espera 5 segundos sin tráfico y vuelve a leer el perfil. No reintenta un envío fallido ni escribe el perfil, y avisa si algún byte cambió.

Que Windows acepte los cuadros no demuestra que el color se vea.

### Color según el audio

```powershell
.\target\release\chofikeyboard.exe pulse volumen backups\RESPALDO-USB.json --confirm
```

El color pasa de azul con el volumen a 0, a verde a la mitad y a rojo al máximo. `volumen` sigue el control de volumen de Windows aunque no suene nada. `nivel` sigue la intensidad de lo que está sonando. Aplica las mismas comprobaciones que `live` y tampoco supera 10 cuadros por segundo.

**Pulsa Enter para terminar y no toques el teclado ni la rueda hasta que aparezca el resultado.** El color sigue 2 segundos más para que Enter ya esté suelto cuando vuelva el efecto normal. Con Ctrl+C también vuelve el efecto, pero sin esa espera ni la relectura del perfil. Si nadie pulsa Enter, termina a los 30 minutos sin aviso previo. También termina si el envío se detiene más de un segundo, por ejemplo al suspender el equipo.

La CLI consulta el volumen y el pico de la salida de audio que era la predeterminada al empezar. Si esa salida desaparece, pasa a la nueva. No graba sonido ni cambia el volumen.

### Música, portada y teclas

```powershell
.\target\release\chofikeyboard.exe music espectro backups\RESPALDO-USB.json --confirm
.\target\release\chofikeyboard.exe music portada backups\RESPALDO-USB.json --confirm
```

- **`espectro`** muestra un ecualizador, con los graves a la izquierda y los agudos a la derecha. Son 8 barras de dos columnas que suben de azul a rojo con la fuerza del sonido. El volumen de Windows marca hasta dónde llegan. Al 10 % alcanzan como mucho la fila de la Y y al 100 % la fila de Esc.
- **`portada`** reparte por el teclado los colores principales de la portada, según la zona donde aparecen. Se ven tenues y ganan brillo donde llega el ecualizador. El negro de la portada no se usa. Si no hay portada, usa los colores de `espectro`.
- **Las teclas** se encienden en ambos modos con un color al azar y se apagan en 2 segundos. Si repites una tecla, cambia de color y vuelve a empezar.

Se termina con Enter, igual que `pulse`, pero no tiene límite de tiempo. Cerrar la ventana o suspender el equipo también lo detiene, y el teclado vuelve a su efecto. El sonido puede tardar hasta 15 segundos en conectarse al empezar. Mientras tanto funcionan las teclas y la portada.

**Qué lee del equipo.** El sonido que sale por los altavoces, incluidas llamadas y vídeos, se convierte en 8 niveles y se descarta. La portada viene de los controles multimedia de Windows, sin usar la cuenta de Spotify ni internet, y no modifica el reproductor. Las teclas se leen solo del K673 conectado por cable, para saber qué luz encender. Windows entrega una copia del evento, así que la escritura no pasa por este programa. Nada de esto se guarda ni se envía. Las teclas no se encienden mientras escribes en ventanas abiertas como administrador, y un antivirus o el sistema antitrampas de un juego podría desconfiar de un programa que lee el teclado.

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
- [src/protocol.rs](src/protocol.rs) valida las cinco consultas cerradas, sus respuestas y el orden de cada sesión, con pruebas simuladas.
- [src/profile.rs](src/profile.rs) reensambla, valida, interpreta y compara el perfil de 128 bytes.
- [src/backup.rs](src/backup.rs) guarda y verifica los respaldos JSON.
- [src/transport.rs](src/transport.rs) ejecuta el intercambio autorizado en la colección elegida y limita el tiempo de espera.
- [src/lighting.rs](src/lighting.rs) calcula cambios de iluminación sobre datos ficticios y píxeles en RAM.
- [src/live.rs](src/live.rs) define el único cuadro de color admitido, su ritmo y la comprobación del perfil antes y después.
- [src/audio.rs](src/audio.rs) consulta el volumen y el pico de la salida de Windows y los convierte en color.
- [src/spectrum.rs](src/spectrum.rs) reparte en 8 barras el sonido que se está reproduciendo y ajusta su altura al volumen.
- [src/cover.rs](src/cover.rs) obtiene los colores principales de la portada y los reparte por zonas.
- [src/typing.rs](src/typing.rs) avisa de qué luz encender al pulsar una tecla.
- [src/keys.rs](src/keys.rs) relaciona cada luz con su posición y su tecla.
- [src/show.rs](src/show.rs) mezcla sonido, portada y teclas en un color por luz.
- [tests/protocol_evidence.rs](tests/protocol_evidence.rs) reproduce los límites de la evidencia sobre integridad y fragmentación.

La aplicación no admite comandos arbitrarios. Escribir el perfil del teclado requerirá una autorización independiente del propietario.

## Licencia y atribución

[MIT](LICENSE). La estructura del perfil, la paleta, y los índices y posiciones de iluminación proceden de [K673 Control de A7ALABS](https://github.com/A7ALABS/redragon-k673-macos/tree/86ff84757449a07c5f917116f9f451380caf862e), © 2026 A7ALABS. Se conserva su aviso MIT y el de las [dependencias](THIRD_PARTY_NOTICES.md). Las demás fuentes se usaron como referencias técnicas. No se incluyen archivos del fabricante, capturas externas ni código de plugins de terceros. Proyecto independiente de Redragon.
