# Protocolo y técnicas de chofikeyboard

Cómo habla chofikeyboard con el Redragon UCAL K673 PRO. Está escrito para quien no conoce el proyecto y, en particular, para quien haga la versión de macOS, que **todavía no está lista**.

Si este documento contradice al código de [`src/`](../src), manda el código. El historial de pruebas está en [INVESTIGATION.md](../INVESTIGATION.md).

Cada dato lleva, cuando importa, una de estas marcas:

- **Confirmado**: observado en la unidad probada.
- **Externo**: tomado de otros proyectos, sin comprobar aquí.
- **Desconocido**: no hay evidencia suficiente.

## 1. Resumen

chofikeyboard **no es un controlador de sistema**. Es un programa normal que abre una colección HID del fabricante y habla con ella. Lee la identidad y el perfil de iluminación del teclado y le envía color temporal por cable. No escribe el perfil ni el firmware. El color dura mientras lleguen cuadros, así que un programa tiene que seguir transmitiendo. Al terminar, el teclado vuelve a su efecto. **Confirmado**: en la variante `BA`, los cuadros por USB se ven sin cambiar antes el perfil. Por 2.4 GHz solo se han probado lecturas. No hay color por radio.

Una sesión de color:

```mermaid
sequenceDiagram
    participant P as Programa
    participant T as Teclado (USB)
    P->>T: Identidad (06 82)
    T-->>P: Firma, debe terminar en BA
    Note over P: pausa 1 s
    P->>T: Leer perfil (06 84)
    T-->>P: 128 bytes, se guardan para comparar
    Note over P: pausa 1 s
    loop cerca de 10 por segundo
        P->>T: Cuadro Live (06 08)
    end
    Note over P: señal de parada, 2 s más de cuadros
    Note over P,T: 5 s de silencio
    P->>T: Identidad (06 82)
    T-->>P: Firma
    Note over P: pausa 1 s
    P->>T: Leer perfil (06 84)
    T-->>P: 128 bytes, se comparan con los de antes
```

## 2. Cómo se localiza el teclado

Código: [device.rs](../src/device.rs) y [windows.rs](../src/windows.rs).

Los tamaños son máximos en bytes **incluido el ID de informe**, tal como los cuenta Windows.

| Dato | Cable (USB) | Receptor 2.4 GHz |
| --- | --- | --- |
| VID:PID | `258A:010C` | `3554:FA09` |
| Interfaz / colección | `MI_01` / `COL06` | `MI_01` / `COL01` |
| Página:uso | `FF00:0001` | `FF02:0002` |
| Revisión USB exigida | `0x2001` | `0x0102` |
| Informe de entrada | 8 bytes, ID `06` | 20 bytes, ID `13` |
| Informe de salida | ninguno | 20 bytes, ID `13` |
| Informe Feature | **520 bytes, ID `06`** | ninguno |

Todo lo de la tabla está **confirmado** en la unidad probada.

Cosas que conviene saber:

- Por cable hay **tres** colecciones con `FF00:0001` (`COL03`, `COL05` y `COL06`). La página y el uso no bastan. La buena es la que declara Feature de 520 bytes con ID `06`.
- El receptor tiene además `COL06` (`FF04:0002`, Feature de 8 bytes con ID `06`). Es otro canal y no se usa para consultar.
- `MI_01` y `COL06` son nombres de Windows. **Desconocido**: cómo aparecen estas colecciones en macOS.
- La descripción de macOS de la referencia menciona 519 bytes por cable. Windows cuenta 520 con el ID, compatible con 519 bytes después del ID (**externo**).
- Las revisiones USB no son la versión de firmware del teclado.
- No se identificó ninguna colección Bluetooth.

La selección es estricta: debe haber **exactamente un** candidato, con el descriptor exacto. Nunca se toma el primero de varios ni se pasa de una conexión a otra.

## 3. Consultas permitidas

Código: [protocol.rs](../src/protocol.rs), [profile.rs](../src/profile.rs) y [transport.rs](../src/transport.rs). Son las únicas cinco consultas. Los bytes van en hexadecimal y los índices empiezan en 0.

| Consulta | Vía | Petición | Qué se exige y se lee en la respuesta |
| --- | --- | --- | --- |
| Enlace | radio, Output | `13 07 01`, 16 × `00`, `1B` | `[0..4] = 13 07 01 00`, `[4] = 01`, `[5] = 00` sin enlace o `01` con enlace, suma válida |
| Identidad | radio, Output | `13 05 01`, 16 × `00`, `19` | `[0..4] = 13 05 01 00`, `[4] = 0A`, firma en `[5..11]`, suma válida. `[13]` y `[14]` sin significado confirmado |
| Identidad | USB, Feature | `06 82 01 00 01 00 06 00`, 512 × `00` | `[0..8]` repite la cabecera, firma en `[8..14]` |
| Perfil | radio, Output | `13 44 01`, 16 × `00`, `58` | 10 informes de entrada de 20 bytes |
| Perfil | USB, Feature | `06 84 00 00 01 00 80 00`, 512 × `00` | `[0..8]` repite la cabecera, perfil en `[8..136]` |

Los intervalos `[a..b]` incluyen `a` y excluyen `b`.

**Mecánica por USB.** Se envía el informe Feature (SetFeature), se esperan 50 ms y se pide una sola respuesta (GetFeature) en un búfer nuevo de 520 bytes con `06` en el primer byte.

**Mecánica por radio.** Se escribe un informe Output y se leen informes Input. El receptor puede intercalar notificaciones propias: se omite una respuesta con `[0] = 13`, comando `07` o `0A` y distinto del pedido. Se admiten como mucho 7 lecturas de más por consulta. Antes de pedir el perfil se vacía la cola de entrada.

**Firma.** Solo se aceptan `03 00 00 00 00 73` (PRO) y `03 00 00 00 00 BA` (PRO-MAX). El nombre comercial no basta para distinguirlas. **Confirmado**: la unidad probada devolvió `BA` por las dos conexiones. El perfil y el color solo se permiten con `BA`.

**Orden.** Por radio, la identidad solo se pide si la consulta de enlace respondió `01` en la misma sesión. El perfil solo se pide después de una firma `BA`.

**Suma por radio.** Las consultas cortas llevan `[18] = 00` y `[19]` es la suma módulo 256 de `[0..18]`. En los fragmentos de perfil recibidos, la suma **incluye** `[18]` (**confirmado**). El código admite las dos fórmulas, pero la misma en todos los fragmentos. **Desconocido**: qué fórmula exige el teclado al recibir una escritura.

### Integridad del perfil por cada conexión

El perfil es un bloque de 128 bytes. En la unidad probada termina en `5A A5` por las dos conexiones.

| | USB | 2.4 GHz |
| --- | --- | --- |
| Forma | Un informe | 10 fragmentos: 9 de 14 bytes y 1 de 2 |
| Comprobaciones | Longitud 520, cabecera exacta y `5A A5` en `[134..136]` | En cada fragmento `13 44 0A`, índice `[3]` sin duplicar, longitud `[4]` exacta y suma |
| Suma de control | No hay | En `[19]` de cada fragmento |
| Datos | `[8..136]` | `[5..5+longitud]`, en la posición `índice × 14` |
| Etiqueta de integridad | `usb-5aa5` | `rx-0..18`, `rx-0..17` o `rx-undetermined` |

Para **respaldar**, se hacen dos lecturas y deben ser iguales. El respaldo es un JSON local con la conexión, la firma, los 128 bytes y su SHA-256 ([backup.rs](../src/backup.rs)). No incluye paleta, colores por tecla, macros ni asignaciones.

**Confirmado**: los perfiles de USB y radio coinciden en 127 de 128 bytes. El byte 14 vale `01` por radio y `00` por USB, y su significado es **desconocido**. Un respaldo de una conexión no debe usarse como si fuera el de la otra.

## 4. El cuadro Live por USB

Código: [live.rs](../src/live.rs), [lighting.rs](../src/lighting.rs) y [keys.rs](../src/keys.rs). Es un único informe Feature. No se lee respuesta, no se fragmenta y no lleva suma de control.

| Bytes | Contenido |
| --- | --- |
| `[0..8]` | Cabecera fija `06 08 00 00 01 00 7A 01`. `7A 01` es 378 en little endian |
| `[8..296]` | 96 posiciones de 3 bytes, en orden **R, G, B** |
| `[296..386]` | Posiciones 96 a 125, siempre a cero |
| `[386..520]` | Relleno a cero |

El color de la posición `i` empieza en el byte `8 + 3 × i`.

Hay **82 luces**, incluida la de la rueda. Las 14 posiciones sin luz van a cero: 6, 23, 29, 41, 47, 70, 71, 75, 76, 77, 84, 85, 86 y 87.

Ejemplo con todo en `#FF0055`:

```text
[0]   06 08 00 00 01 00 7A 01     cabecera
[8]   FF 00 55                    posición 0, Esc
[11]  FF 00 55                    posición 1, `
...
[26]  00 00 00                    posición 6, hueco
...
[278] FF 00 55                    posición 90, rueda
...
[296] 00 00 00 ... hasta el byte 519
```

### Tabla de posiciones

Cada entrada es `tecla índice`. Los nombres corresponden a la distribución que usa el código.

| Fila | Teclas, de izquierda a derecha |
| --- | --- |
| 0 | Esc 0, F1 12, F2 18, F3 24, F4 30, F5 36, F6 42, F7 48, F8 54, F9 60, F10 66, F11 72, F12 78, Rueda 90 |
| 1 | \` 1, 1 7, 2 13, 3 19, 4 25, 5 31, 6 37, 7 43, 8 49, 9 55, 0 61, - 67, = 73, Retroceso 79, Insert 91 |
| 2 | Tab 2, Q 8, W 14, E 20, R 26, T 32, Y 38, U 44, I 50, O 56, P 62, [ 68, ] 74, \\ 80, Supr 92 |
| 3 | BloqMayús 3, A 9, S 15, D 21, F 27, G 33, H 39, J 45, K 51, L 57, ; 63, ' 69, Enter 81, RePág 93 |
| 4 | Mayús izq 4, Z 10, X 16, C 22, V 28, B 34, N 40, M 46, , 52, . 58, / 64, Mayús der 82, Arriba 88, AvPág 94 |
| 5 | Ctrl izq 5, Win 11, Alt izq 17, Espacio 35, Alt der 53, FN 59, Ctrl der 65, Izquierda 83, Abajo 89, Derecha 95 |

[keys.rs](../src/keys.rs) guarda además la columna (0 a 15) de cada luz para dibujar los efectos. Ahí K y L comparten la columna 9.

Los índices y coordenadas vienen de A7ALABS (**externo**). Una foto de la unidad coincidía con el reparto de colores, pero **no se ha comprobado tecla por tecla**.

## 5. Ritmo y final de sesión

Código: [live.rs](../src/live.rs) y [transport.rs](../src/transport.rs). Todo esto debe ser igual en cualquier sistema.

### Ritmo

| Tiempo | Valor | Para qué |
| --- | --- | --- |
| Periodo | 100 ms | Unos 10 cuadros por segundo. Se descuenta lo que tardó preparar y enviar el cuadro |
| Pausa mínima | 70 ms | No acelerar para recuperar retrasos. Una variante cercana dejó de mostrar color por encima de unos 15 cuadros/s (**externo**) |
| Asentamiento | 1 s | Entre la lectura del perfil y el primer cuadro |
| Corte por atasco | más de 1 s | Si pasa más de 1 s entre cuadros, por ejemplo al suspender el equipo, no se reanuda. Evita otro cambio de efecto sin aviso |
| Margen de soltado | 2 s | Tras la señal de parada se sigue enviando color, para que la tecla usada para parar ya esté suelta |
| Silencio | 5 s | Sin consultas tras el último cuadro, mientras vuelve el efecto normal |

### Duración de una sesión

| Tipo de color | Límite |
| --- | --- |
| Fijo | 30 cuadros o 3 s |
| Según volumen o nivel | 18 000 cuadros o 30 minutos |
| Espectro o portada | Sin límite |

Las dos últimas admiten una señal de parada, que es el interruptor o el cierre de la app, o Enter en la línea de comandos. Si la señal llega antes del primer cuadro, no se envía color.

### Otras pausas y plazos

| Tiempo | Valor |
| --- | --- |
| Entre SetFeature y GetFeature | 50 ms |
| Antes de la identidad por radio y de cada lectura de perfil | 1 s |
| Plazo de una consulta de identidad o enlace | 3 s |
| Plazo de una sesión de perfil | 8 s |
| Plazo de una sesión de color | 13 s, renovado con cada cuadro aceptado |
| Espera para cancelar E/S al vencer el plazo | hasta 250 ms |

Sobre la pausa de 1 s por radio: un primer intento con 80 ms agotó el plazo y el segundo, con 1 s, funcionó. Eso **no demuestra** que la pausa corta fuera la causa ni fija el intervalo mínimo.

### Incidente de la tecla repetida

**Observado** (una sola vez, en la primera prueba de color, el 23 de diciembre de 2026):

- Al escribir «color», el teclado se quedó escribiendo `llllllll` y se recuperó solo.
- Según quien lo usaba, ocurrió **cuando se apagó el color y volvía el efecto normal**, no mientras se veía.
- El programa ya no enviaba cuadros. Según las pausas de entonces, la consulta de identidad salió unos 1,1 s después del último cuadro y la de perfil, unos 2,1 s después.
- No hay registro con tiempos.

**Hipótesis principal, sin demostrar:** al volver a su efecto, el teclado está ocupado un instante y atiende tarde el aviso de tecla soltada, así que Windows repite la letra.

**Alternativa sin descartar:** que influyera la consulta de identidad, si coincidió con el cambio.

De ahí salen el margen de 2 s, el silencio de 5 s y el aviso de no tocar teclado ni rueda al terminar. Reducen el riesgo, pero **no está probado que lo eliminen**. Si la sesión se corta por un error, un atasco o el cierre del proceso, **no hay margen de 2 s**. La rueda de volumen también es una tecla: si se repitiera, el volumen podría seguir cambiando.

## 6. Reglas de seguridad

Una versión para otro sistema debe conservarlas.

**La aplicación nunca:**

- Envía bytes arbitrarios. El transporte solo acepta las cinco consultas cerradas y el cuadro Live.
- Escribe ni restaura el perfil, la paleta, los colores, la matriz o las macros.
- Actualiza el firmware ni cambia el emparejamiento.
- Reintenta un envío fallido o parcial.
- Cambia de conexión por su cuenta.
- Envía color por radio.

**Antes de enviar comprueba:**

1. Que hay un único candidato con la interfaz, colección, página, uso, tamaños e ID esperados.
2. Sobre el **mismo handle** que va a usar: VID, PID, revisión USB y descriptor.
3. Que la consulta es byte a byte la constante permitida y va por su conexión.
4. Para el perfil: firma `BA`.
5. Para el color: firma `BA` y un perfil válido. La línea de comandos exige además un respaldo tomado por USB, **idéntico** al perfil actual en los 128 bytes. La app no pide respaldo. En ambos casos el perfil se vuelve a leer al final y se compara con el del principio.
6. En los modos de volumen o nivel: que hay salida de audio.
7. Antes de **cada** cuadro: cabecera exacta, relleno a cero desde el byte 296 y plazo vigente.

**Además:**

- La colección elegida se abre sin compartir durante la consulta. Las de teclado, ratón y multimedia no se tocan.
- Solo una instancia a la vez puede consultar el teclado.
- Cada operación activa se elige de forma explícita.
- Si vence el plazo, no se reenvía y el estado se considera desconocido. Cancelar la E/S no garantiza que la petición no llegara.
- Tras el color, también si falló un envío, se intenta releer el perfil. Si cambió, se avisa y **no se restaura**.
- Que el sistema acepte un cuadro no demuestra que el color se vea.

## 7. Efectos

Los colores se calculan en el equipo. Los cuadros Live sustituyen la iluminación propia del teclado, así que sus efectos no se combinan con estos.

### Color según volumen o nivel

[audio.rs](../src/audio.rs). Todo el teclado con un color: azul en 0, verde en 0,5 y rojo en 1. El modo de volumen usa el volumen maestro (silenciado cuenta como 0). El de nivel usa volumen × pico, sube al instante y baja multiplicando por 0,75 en cada cuadro.

### Sonido en 8 barras

[spectrum.rs](../src/spectrum.rs).

1. Se capta la mezcla de salida en mono a 48 kHz.
2. Cada 30 ms se analiza una ventana de 2048 muestras con ventana de Hann y FFT.
3. Se suman las potencias en 8 bandas geométricas entre 40 Hz y 14 kHz, con una compensación de +2,4 dB por banda hacia los agudos.
4. Cada barra se estira entre su mínimo y máximo recientes (margen de 10 a 30 dB), sube al instante y baja rápido. Por debajo de −55 dB no se amplifica.
5. El volumen limita la altura: al 10 % llega a la cuarta fila desde abajo y al 100 % a la de Esc.

Cada barra ocupa dos columnas.

### Portada en colores principales

[cover.rs](../src/cover.rs).

1. Cada 2 s se pide la miniatura de lo que suena, dando preferencia a Spotify.
2. Se reduce a 64 × 24 píxeles.
3. Se agrupan en 12 tonos más blanco. El negro no pesa.
4. Se toman hasta 4 colores que pesen al menos un 6 %, a pleno brillo y con menos blanco.
5. Cada zona recibe sobre todo el color que tiene más cerca en la imagen.

No usa la cuenta del reproductor ni la red.

### Pulsación en luz

[typing.rs](../src/typing.rs) detecta la tecla y [show.rs](../src/show.rs) la pinta. Se puede desactivar, y entonces no se leen las teclas. Solo cuenta el K673 por cable. Cada pulsación toma un tono al azar alejado del anterior, se ve a pleno color 500 ms y se apaga a los 2 s. La repetición automática conserva el color. FN y la rueda no tienen código de tecla y no se encienden.

### Mezcla

[show.rs](../src/show.rs). En el espectro, los colores van de azul abajo a rojo arriba. Con portada, el fondo queda al 5 %, o apagado si se elige así, y las barras lo iluminan. Los cambios de portada se funden poco a poco. Sonido, portada y teclas corren en hilos separados para no frenar los cuadros.

El audio, las portadas y las pulsaciones se procesan en memoria. No se guardan ni se envían.

## 8. Portar a macOS

**La versión de macOS todavía no está lista.**

**Igual en cualquier sistema:** VID/PID, tamaños e ID de informe, bytes de consultas y cuadro, validaciones, tiempos, reglas de seguridad, tabla de posiciones y cálculo de efectos. La lógica vive sobre todo en [protocol.rs](../src/protocol.rs), [profile.rs](../src/profile.rs), [live.rs](../src/live.rs), [lighting.rs](../src/lighting.rs) y en las partes puras de los efectos. No se ha verificado compilándolo en macOS.

**Propio de Windows:**

| Hay que reimplementar | Cómo se hace hoy | Archivo |
| --- | --- | --- |
| Enumerar colecciones HID | Configuration Manager e identificadores PnP | [windows.rs](../src/windows.rs) |
| Leer descriptor, revisión y tamaños | Funciones `HidD_*` y `HidP_*` | [windows.rs](../src/windows.rs) |
| Abrir sin compartir | `CreateFileW` | [windows.rs](../src/windows.rs) |
| Enviar y pedir informes Feature | `HidD_SetFeature`, `HidD_GetFeature` | [transport.rs](../src/transport.rs) |
| Output e Input por radio | Escritura y lectura síncronas, `HidD_FlushQueue` | [transport.rs](../src/transport.rs) |
| Plazos y cancelación | `CancelSynchronousIo` | [transport.rs](../src/transport.rs) |
| Instancia única | Mutex con nombre | [transport.rs](../src/transport.rs) |
| Volumen, silencio y pico | EndpointVolume | [audio.rs](../src/audio.rs) |
| Captar el sonido de salida | WASAPI en bucle | [spectrum.rs](../src/spectrum.rs) |
| Portada | Controles multimedia de Windows y `BitmapDecoder` | [cover.rs](../src/cover.rs) |
| Detectar teclas | Raw Input, que entrega copia sin frenar la escritura | [typing.rs](../src/typing.rs) |
| Códigos de tecla | Códigos físicos de Windows (set 1) | [keys.rs](../src/keys.rs) |

Para HID, el proyecto de A7ALABS usa en macOS IOKit con IOHIDManager e IOHIDDevice, y pide permiso de Input Monitoring (**externo**, no probado aquí). Sirve de referencia para el acceso, no para la política de envío: reintenta escrituras, cosa que chofikeyboard no hace.

## 9. Qué no se sabe todavía

- La causa de la tecla repetida y si puede volver a pasar.
- Cuánto dura el color después del último cuadro.
- Si los cuadros Live cambian otras zonas de la memoria. Solo se ha releído el perfil.
- El ritmo máximo que aguanta la unidad probada.
- Si cada índice corresponde físicamente a la tecla indicada.
- El significado del byte 14 del perfil.
- La fórmula de suma que exige el teclado en una escritura por radio.
- Si existe color temporal por 2.4 GHz o por Bluetooth.
- La versión de firmware y el significado de los bytes 13 y 14 de la identidad por radio.
- Cómo se comporta la variante `73` con este programa. Solo se ha probado `BA`.
- En macOS: cómo se exponen las colecciones, si la tecla repetida ocurre y cómo resolver audio, portada y teclas.

## 10. Créditos

**[A7ALABS/redragon-k673-macos](https://github.com/A7ALABS/redragon-k673-macos)** (MIT, © 2026 A7ALABS), consultado en la revisión [`86ff847`](https://github.com/A7ALABS/redragon-k673-macos/tree/86ff84757449a07c5f917116f9f451380caf862e). De ahí proceden las consultas por radio, la estructura del perfil y los índices y posiciones de las luces. Licencia del proyecto: [LICENSE](../LICENSE).

| Referencia | Qué aporta |
| --- | --- |
| [Steammaker212/signalrgb-redragon-k673rgb-pro](https://github.com/Steammaker212/signalrgb-redragon-k673rgb-pro/tree/b69be69acacdf5b06447a065d19beac2211fcbce) | Identidad y cuadros RGB por USB en la variante `73` |
| [Nicx-ARG/k673-tray](https://github.com/Nicx-ARG/k673-tray/tree/9d343f75470cf76a41299674dd0db4ca073e7364) | Identidad y cuadros Live en `BA`. No declara licencia y cita a HIDra (GPL-3.0). Se usan datos del protocolo, sin copiar código |
| [mmaatteusz/redragon-k673-pro-protocol](https://github.com/mmaatteusz/redragon-k673-pro-protocol/tree/5875b97c0433a70697eb6c0590544ff0682cfb44) | Identidad y batería por receptor en Windows, y capturas para contrastar |
| [jandrozdz/K673_SRGB](https://github.com/jandrozdz/K673_SRGB/blob/ca58737402bdffea1729a0bdfabe79bde22a861a/RedragonUCALPro.js) | Otro ejemplo de envío por USB |
| [thursc/signalrgb-redragon-ucal-k673](https://github.com/thursc/signalrgb-redragon-ucal-k673) | Plugin de otro modelo (magnético). Sus comandos no se trasladan |
| [OpenRGB, solicitud 4898](https://gitlab.com/CalcProgrammer1/OpenRGB/-/issues/4898) y [antecedente Sinowealth](https://gitlab.com/CalcProgrammer1/OpenRGB/-/merge_requests/665) | Revisados. No certifican soporte para esta unidad |
| [Foro de SignalRGB, Redragon K580](https://forum.signalrgb.com/t/redragon-k580-vata-is-not-working-properly-the-keys-are-sticking/9575) | Precedente de teclas pegadas en otro modelo |
| [Redragon, página del producto](https://redragon.es/products/best-seller/ucal-pro-k673/) | Anuncia las tres conexiones |

Proyecto independiente de Redragon.
