# Investigación del Redragon UCAL K673 PRO en Windows

**Fase 1 · 23 de diciembre de 2026 · Windows 11 Pro x64, compilación 26300**

## Dictamen

El port a Rust es viable para detectar el receptor y analizar sus capacidades. **El receptor conectado coincide con el transporte de A7ALABS.** Es razonable preparar una prueba de color de 2.4 GHz. Aún se desconoce la identidad devuelta por el teclado, si está enlazado en este momento y cómo verifica los bloques completos. No se ha cambiado el color real.

El modo Música abre otra vía. Una implementación de terceros describe cuadros RGB temporales por USB. La caché local apunta a una variante para la que otra implementación también cambia el perfil. **La temporalidad de los píxeles no garantiza que entrar al modo sea temporal.** Conviene mantener el receptor como primera vía para identificación y evaluar USB en paralelo, sin mezclar formatos.

Esta inspección solo consultó metadatos de Windows y archivos. No envió informes HID de salida ni Feature, tampoco solicitudes de estado, identidad o perfil. No abrió las colecciones de teclado, ratón o controles multimedia, no capturó pulsaciones ni audio, no inició el programa del fabricante, no instaló controladores y no hizo cambios al firmware. No se hizo una captura de bus. Estas afirmaciones se refieren a las operaciones de la investigación, no al tráfico que produzca el sistema por su cuenta.

## 1. Evidencia obtenida del equipo

Se consultaron `Get-PnpDevice -PresentOnly`, los identificadores de hardware y `DEVPKEY_Device_BusReportedDeviceDesc`. La primera consulta mostró el cable y un registro histórico del receptor con `Present=False`. Después de conectar el receptor, ambos aparecieron simultáneamente como presentes. La presencia de un receptor USB no demuestra que el teclado esté usando la radio.

El inventario final contiene 35 nodos con identificador de instancia que empieza por `HID\`. Un mismo aparato físico puede exponer muchos nodos. Se omiten números de serie y rutas de instancia.

| VID:PID | Nodos finales | Interfaces y usos observados |
| --- | ---: | --- |
| `3554:FA09` | 7 | Receptor, MI_00 y MI_01 |
| `258A:010C` | 8 | Teclado cableado candidato, MI_00 y MI_01 |
| `046D:0893` | 1 | MI_05, FF00:0001 |
| `048D:8297` | 2 | FF89:0010 y FF89:00CC |
| `0B05:879E` | 3 | 00FF:0001, FF89:0010 y FF89:00CC |
| `1532:00C5` | 12 | MI_00 a MI_02, ratón, teclado, consumo, sistema y otros usos |
| `1B1C:0C1A` | 1 | FFC0:0001 |
| `32BB:0004` | 1 | MI_03, 000C:0001 |

El primer inventario incluía además `345F:2131` en MI_04 con uso FF00:0001. Ya no figuraba en el último. Estos cambios muestran por qué la detección debe enumerar dispositivos presentes cada vez.

### Colecciones del teclado y del receptor

Los valores de página, uso, revisión e ID están en hexadecimal. Los tamaños son máximos en bytes de Windows **incluido el ID**. Solo se analizaron los informes de las cinco colecciones de fabricante. Un guion indica ausencia de ese tipo de informe, «omitido» indica que no se abrió la colección.

| Conexión | Interfaz / colección | Página:uso | Entrada | Salida | Feature | Función observada |
| --- | --- | --- | --- | --- | --- | --- |
| 2.4 GHz | 00 | 0001:0006 | omitido | omitido | omitido | Teclado |
| 2.4 GHz | 01 / 01 | **FF02:0002** | **20 · 13** | **20 · 13** | — | Coincide con A7ALABS |
| 2.4 GHz | 01 / 02 | 000C:0001 | omitido | omitido | omitido | Multimedia |
| 2.4 GHz | 01 / 03 | 0001:0080 | omitido | omitido | omitido | Sistema |
| 2.4 GHz | 01 / 04 | 0001:0006 | omitido | omitido | omitido | Teclado |
| 2.4 GHz | 01 / 05 | 0001:0002 | omitido | omitido | omitido | Ratón |
| 2.4 GHz | 01 / 06 | FF04:0002 | — | — | 8 · 06 | Otra colección del fabricante |
| USB | 00 | 0001:0006 | omitido | omitido | omitido | Teclado |
| USB | 01 / 01 | 0001:0080 | omitido | omitido | omitido | Sistema |
| USB | 01 / 02 | 000C:0001 | omitido | omitido | omitido | Multimedia |
| USB | 01 / 03 | FF00:0001 | 4 · 03 | — | — | Fabricante |
| USB | 01 / 04 | 0001:0006 | omitido | omitido | omitido | Teclado |
| USB | 01 / 05 | FF00:0001 | — | — | 6 · 05 | Fabricante |
| USB | 01 / 06 | **FF00:0001** | 8 · 06 | — | **520 · 06** | Candidato para investigar RGB por cable |
| USB | 01 / 07 | 0001:0002 | omitido | omitido | omitido | Ratón |

El receptor se anuncia como `2.4G Wireless Receiver`, revisión USB `0102`. El cable se anuncia como `Gaming Keyboard`, revisión USB `2001`. Esas revisiones no son lecturas de versión del firmware del teclado. No se identificó una colección Bluetooth del K673.

La [implementación de Windows](src/windows.rs) enumera [interfaces presentes](https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_device_interface_listw) con Configuration Manager. Valida instancia y uso PnP antes de abrir una colección de fabricante. Solicita [acceso deseado cero](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew) con apertura compartida. Interpreta los [datos preprocesados](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/hidsdi/nf-hidsdi-hidd_getpreparseddata), las [capacidades](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/hidpi/ns-hidpi-_hidp_caps) y los ID de valores y botones. Se libera cada recurso al terminar. La CLI no contiene un transporte que pueda solicitar o enviar informes.

### ¿Es exactamente la variante del proyecto macOS?

| Evidencia | Conclusión que permite |
| --- | --- |
| Ambos VID/PID y el descriptor del receptor | La interfaz candidata coincide. Los identificadores también aparecen en otros teclados. |
| Configuraciones locales `Dev\kb\PRO\KB.ini` y `Dev\kb\PRO-MAX\KB.ini` del producto Redragon K673RGB-PRO | Ambas declaran los mismos dos pares VID/PID y `Fw=24`. El campo `Psd` de seis bytes termina en `73` para PRO y `BA` para PRO-MAX, con prefijo `03 00 00 00 00`. `Fw` es un dato de configuración del programa. |
| Caché local `BYCOMBO4` | Solo había un directorio de modelo, `K673RGB-PRO-MAX Keyboard`, con actividad anterior a la investigación el mismo día. La búsqueda puntual de las dos firmas completas en su archivo de datos no arrojó coincidencias. El nombre favorece la hipótesis BA, pero puede ser histórico. |
| [Layout.swift](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Layout.swift#L1-L15) | El propio autor atribuye el mapa a PRO-MAX. Los 82 registros de las dos configuraciones locales coinciden en campos de tecla e índice al omitir coordenadas. El conjunto de índices de Swift, incluida la rueda, también coincide. |
| [Captura independiente de identidad](https://github.com/mmaatteusz/redragon-k673-pro-protocol/blob/5875b97c0433a70697eb6c0590544ff0682cfb44/docs/protocol.md) | Un equipo etiquetado comercialmente como PRO responde con BA. El nombre comercial no basta para discriminar. |

**Resultado** — Coincidencia fuerte de transporte y posible coincidencia de variante. La unidad no se identificó activamente. Tampoco se conoce la firma que devolvía la unidad física de A7ALABS. La referencia imprime un código, sin exigir una firma concreta.

## 2. Proyecto MIT de referencia

Se clonó [A7ALABS/redragon-k673-macos](https://github.com/A7ALABS/redragon-k673-macos/tree/86ff84757449a07c5f917116f9f451380caf862e) en `.reference/redragon-k673-macos`. Revisión `86ff84757449a07c5f917116f9f451380caf862e` del 20 de septiembre de 2026. Se leyó el código y su historial sin ejecutar scripts ni binarios. El [aviso MIT](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/LICENSE) se preserva en [LICENSE](LICENSE).

[Package.swift](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Package.swift) usa Swift Tools 5.9, macOS 13 y tres destinos sin dependencias Swift externas.

| Área | Función de la referencia | Decisión para Windows |
| --- | --- | --- |
| `K673Kit/HIDTransport.swift` | IOKit, IOHIDManager, IOHIDDevice, callbacks, hilo con CFRunLoop, cola, NSCondition y permisos de Input Monitoring | El inventario usa API nativa de Windows vía `windows-sys`. Un transporte futuro con hidapi se aislaría del inventario pasivo. |
| `K673Kit/Keyboard.swift` | Paquetes, fragmentación, consultas y tipos de perfil, paleta, colores y matriz | Aislar protocolo puro de datos de iluminación. Los tamaños y posiciones se prueban en memoria. |
| `Layout.swift`, `Defaults.swift`, `KeyAction.swift` | Índices, matriz de fábrica y acciones | Reutilizar los índices como hipótesis. No escribir valores de fábrica ni extrapolar capas. |
| [Backup.swift](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Backup.swift) | Foundation, Codable, JSON y copia de cuatro bloques | Para RGB limitar el respaldo a los bloques que se tocarían, con identidad y versión de formato. No restaurar la matriz completa. |
| [k673ctl](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/k673ctl/main.swift) | Analiza argumentos y coordina solicitudes | CLI Rust. La consulta de estado de Swift sí transmite. `info` local solo analiza metadatos. |
| `K673App` | SwiftUI, AppKit, simulador, bandeja y UniformTypeIdentifiers. [KnobController](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673App/KnobController.swift) requiere accesibilidad para interceptar eventos | Sin GUI, captura de entrada, interceptación de volumen ni proceso residente. |

## 3. Protocolo del receptor

Los siguientes detalles describen [HIDTransport.swift](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/HIDTransport.swift#L28-L33) y [Keyboard.swift](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Keyboard.swift#L186-L290). En esta unidad solo se confirmaron los descriptores. Los índices de esta tabla incluyen el ID y empiezan en cero.

| Byte | Uso en Swift |
| --- | --- |
| 0 | ID `0x13`, una sola vez |
| 1 | Comando |
| 2 | Total de fragmentos en los siete bits inferiores. En respuesta de escritura, bit 7 indica rechazo |
| 3 | Índice desde cero. El bit alto tiene uso específico de matriz |
| 4 | Longitud en el nibble inferior, máximo 14. Hay bits de capa para matriz |
| 5 a 18 | Hasta 14 bytes de datos |
| 19 | Suma modular de transmisión según Swift, con una discrepancia que se detalla abajo |

| Función | Consulta decimal | Cambio decimal | Datos interpretados por la referencia |
| --- | ---: | ---: | --- |
| Enlace | 7 | — | `p[5]` distinto de cero |
| Identidad | 5 | — | `p[10]` código, `p[13..=14]` interpretado por Swift como versión |
| Perfil | 68 | 4 | 128 bytes, 10 fragmentos, último de 2 |
| Paleta | 73 | 9 | 420 bytes, 30 fragmentos |
| Colores por posición | 66 | 2 | 378 bytes en tres planos de 126 |
| Matriz base | 65 | 1 | 504 bytes, 126 acciones de 4 bytes. Excluida de la prueba RGB |

Los números de comandos de la tabla son decimales. Por ejemplo, la consulta 73 es `0x49` y no guarda relación con la firma `0x73`. Ni siquiera una consulta de estado es pasiva. Swift primero entrega un Output y espera uno o más Input. Sus lecturas por bloques se reintentan desde el inicio si hay huecos. En escritura espera respuesta por fragmento y puede reintentar. No valida la suma recibida ni comprueba por completo el índice y el contenido del acuse. No se adoptan esos reintentos de escritura en un teclado principal.

### Suma de control sin resolver

[Swift, línea 217](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Keyboard.swift#L217) suma `p[0]` hasta `p[17]` inclusive, módulo 256. El byte `p[18]` queda fuera pese a contener el último dato de un fragmento completo. La [investigación independiente para Windows](https://github.com/mmaatteusz/redragon-k673-pro-protocol/blob/5875b97c0433a70697eb6c0590544ff0682cfb44/docs/protocol.md) incluye `p[18]`.

Se examinaron los 4.062 registros de la [captura pública de otra unidad](https://github.com/mmaatteusz/redragon-k673-pro-protocol/blob/5875b97c0433a70697eb6c0590544ff0682cfb44/captures/battery-session.csv). Había 2.516 respuestas de identidad y 1.546 notificaciones, cinco tramas distintas en total. En todas, `p[18] = 0` y ambas sumas coinciden con `p[19]`. Son entradas de identidad y notificación, sin evidencia directa sobre salidas RGB.

Las [pruebas de integridad](tests/protocol_evidence.rs) demuestran la divergencia con un vector aritmético sintético. Antes de generar escrituras con ese byte distinto de cero hace falta evidencia de transmisión legítima de la misma variante y transporte que permita distinguir las fórmulas. No ensayar sumas alternativas en el dispositivo.

### Qué implicaría el color fijo

Según [Profile y Palette](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Keyboard.swift#L54-L141), el ejemplo `#FF0055` en Steady elige el efecto 1, pone el indicador personalizado del perfil en cero y coloca RGB en las posiciones 21 a 23 de la paleta. El perfil usa `[9]` para personalizado, `[10]` para el efecto, `[58]` para el brillo de Steady y el nibble bajo de `[59]` para seleccionar el color. Se conserva el nibble alto. El brillo cero requiere una decisión explícita.

La simulación parte de datos ficticios y muestra las diferencias. Se eligió Steady para tener un resultado uniforme incluso si el efecto actual no admite color. La CLI Swift `color` conserva el efecto activo. Su comando `effect` permite elegir Steady. El flujo de referencia escribe primero la paleta y después el perfil. Cambiar ambos supone hasta 40 fragmentos de datos sin contar consultas ni acuses. No es atómico. Una interrupción puede dejar un estado intermedio. Nunca usar el ejemplo ficticio como base real.

Para los efectos 1 a 18, el brillo se almacena en `56 + 2 × id` y la velocidad en el nibble alto del byte siguiente. Los niveles van de 0 a 4. El efecto personalizado 19 usa brillo en `[117]` según la última corrección de Swift. En el archivo local de Redragon aparece también el valor 21 en una opción de iluminación. No se supone equivalencia entre ese campo, Custom de Swift y un modo temporal por USB. El ID 0 representa apagado en Swift. La conversión desde porcentajes y la recuperación del efecto anterior al encender quedan pendientes.

## 4. Música y color temporal por USB

**Sí hay un modo Música en la instalación examinada.** El usuario informa que lo ha usado por cable y a 2.4 GHz, con mejor resultado por cable. En `Text\Spanish\text.xml` aparecen las opciones Música, ganancia, sonido del sistema, color único o mezclado, suavidad y efectos. Los archivos locales `Dev\kb\PRO\ET\audiobar.txt` y `Dev\kb\PRO-MAX\ET\audiobar.txt` son idénticos y agrupan teclas por barras. Son indicios de que el PC genera la animación. No establecen qué tráfico envía la aplicación oficial ni si guarda cambios.

Para mostrar un color fijo bastaría repetir un mismo cuadro **si** la variante admite este flujo sin cambiar el perfil. En ese caso se puede prescindir del análisis de audio y de la aplicación de Redragon. Sigue siendo comunicación HID activa mientras dura el efecto. El beneficio sería evitar escrituras de configuración y que el efecto anterior se recupere al terminar.

| Fuente externa | Qué aporta | Límite |
| --- | --- | --- |
| [Steammaker212, K673RGB-PRO](https://github.com/Steammaker212/signalrgb-redragon-k673rgb-pro/blob/b69be69acacdf5b06447a065d19beac2211fcbce/Redragon_K673RGB_Pro_Controller.js) | Documenta USB `0x73`, colección 06, Feature de 520 bytes con ID `0x06`, operación `0x08` y datos RGB intercalados. El [autor informa](https://github.com/Steammaker212/signalrgb-redragon-k673rgb-pro/blob/b69be69acacdf5b06447a065d19beac2211fcbce/README.md) que usó 10 cuadros/s y al detener el envío volvió la iluminación previa. | Corresponde a su teclado. La comprobación de modelo del plugin tolera fallos, política inadecuada aquí. La tasa y la ausencia de persistencia no están validadas en esta unidad. |
| [Nicx-ARG/k673-tray, protocolo Rust](https://github.com/Nicx-ARG/k673-tray/blob/9d343f75470cf76a41299674dd0db4ca073e7364/src/proto.rs) y [sesión](https://github.com/Nicx-ARG/k673-tray/blob/9d343f75470cf76a41299674dd0db4ca073e7364/src/session.rs) | Para un K673SP con firma BA por cable, transmite cuadros de 378 bytes. Antes modifica tres campos del perfil y escribe el bloque. Intenta restaurarlo al terminar. | Demuestra que esta implementación escribe configuración. No demuestra que toda unidad BA necesite hacerlo o que la aplicación oficial utilice el mismo procedimiento. |
| [jandrozdz/K673_SRGB](https://github.com/jandrozdz/K673_SRGB/blob/ca58737402bdffea1729a0bdfabe79bde22a861a/RedragonUCALPro.js) | Otro ejemplo de streaming USB en la misma colección. | Basado en una familia genérica, sin discriminación suficiente de variante. |
| [thursc, K673RGB-M](https://github.com/thursc/signalrgb-redragon-ucal-k673) | Plugin para una versión magnética de 8 kHz. | Otro modelo. No trasladar sus comandos. |

**519 frente a 520 bytes.** La descripción de macOS menciona 519 para cable. Windows cuenta 520 con ID incluido, compatible con 519 bytes tras el ID. Esto no valida la semántica. La colección por cable no declara Output. El Feature de 8 bytes del receptor también usa ID `06` y es un canal distinto.

La [simulación Live](src/lighting.rs) solo calcula en RAM 126 tripletas, 378 bytes. El conjunto de 82 índices de Swift, incluida la rueda, coincide con el de las dos configuraciones locales y con el del plugin de Steammaker212. Están comprendidos entre 0 y 95. Se dejan en negro 14 huecos y los índices 96 a 125. La coincidencia de conjuntos no prueba que cada etiqueta se corresponda físicamente con la misma luz. No se forma una cabecera ni se transmite. En particular, estos datos intercalados no son los tres planos de color del efecto personalizado de A7ALABS.

**Recomendación.** Si evidencia independiente para la unidad confirma que acepta cuadros sin cambios previos de configuración, priorizar una demostración USB temporal de un color, con duración acotada, parada inmediata y verificación de que vuelve el efecto previo. Si requiere escribir un perfil, tratarlo como una operación persistente potencial y pedir una decisión distinta. No trasladar este flujo a 2.4 GHz o Bluetooth.

## 5. Estado de otras alternativas

- [OpenRGB, solicitud 4898](https://gitlab.com/CalcProgrammer1/OpenRGB/-/issues/4898). La versión original indexada mencionaba K673 y M690. La ficha y la API actuales describen un ratón Mirage M690-PRO, `258A:002E`. Sus capturas no son aptas para el K673.
- No se halló una entrada explícita K673 o UCAL en las listas consultadas de [OpenRGB 1.1](https://openrgb.org/devices_1.1.html) y [desarrollo](https://openrgb.org/devices_pipeline.html). El [CSV de desarrollo](https://openrgb.org/data/supported_devices_pipeline.csv) contiene entradas genéricas Sinowealth para `258A:010C`. No certifican esta unidad. Hay además un [antecedente de riesgo con otros teclados Sinowealth](https://gitlab.com/CalcProgrammer1/OpenRGB/-/merge_requests/665). No se probó un detector genérico.
- [mmaatteusz/redragon-k673-pro-protocol](https://github.com/mmaatteusz/redragon-k673-pro-protocol/tree/5875b97c0433a70697eb6c0590544ff0682cfb44) aporta evidencia de identidad y batería en Windows por receptor. No controla la iluminación.
- [Redragon](https://redragon.es/products/best-seller/ucal-pro-k673/) anuncia las tres conexiones. Bluetooth como transporte para configurar iluminación sigue sin evidencia suficiente.

## 6. Viabilidad por función

| Función | Dónde se ejecutaría | Situación |
| --- | --- | --- |
| Efectos incorporados, brillo, velocidad, color, apagado y reposo | Firmware, tras configurar los bloques | Implementados en Swift por receptor. Validación local pendiente. |
| Iluminación individual y remapeo base | Tablas del firmware | Hay precedente en Swift. Excluir remapeo y Fn de la primera prueba. |
| Macros y capa Fn | Sin determinar | Las opciones comerciales no definen el formato ni su persistencia. |
| Rueda | Funciones nativas de volumen y brillo, clic configurable según modo. Otras acciones del giro requieren software residente en la referencia | Evitar interceptar teclas o eventos del sistema. |
| Música, pantalla y animaciones propias | PC generando cuadros, mientras el enlace admita streaming | USB es el candidato con más evidencia. Confirmar primero el modo temporal. La sincronización con pantalla y audio requeriría permisos y procesamiento adicionales. |
| Perfiles JSON y previsualización | PC | Posibles sin tocar el hardware. La aplicación de cada perfil sería una operación aparte. |
| OpenRGB | Integración en el PC | Un complemento o controlador futuro necesita identificación específica y un protocolo validado. |

## 7. Criterios para avanzar

1. **Límite actual.** Solo inspección y simulación. El binario no tiene ruta de envío. Ningún parámetro habilita cambios. No se cambia de modo el teclado principal.
2. **Primera autorización, consultas activas.** Explicar para qué se solicita enviar Output aun al consultar. Con aprobación y en un momento elegido por el propietario, validar un único receptor presente, enlace y firma de identidad. Evitar dos configuradores simultáneos y disponer de entrada alternativa si se cambia de conexión. Abortar ante ambigüedad o desconexión. El cable necesitaría su propia autorización y secuencia verificada.
3. **Evidencia antes de escritura.** Para perfiles, comprobar tamaños, ID, comando, cuenta, índice, longitud y suma con evidencia adecuada al sentido del tráfico. Probar en simulador pérdidas, duplicados incompatibles, desorden, NAK, tiempo agotado y desconexión en cada fragmento. Dos lecturas completas iguales y una copia íntegra local de los bloques necesarios permitirían preparar un cambio. No asumir que una interrupción se revierte sola.
4. **Segunda autorización, color real.** Presentar el destino, el color, la duración o persistencia posible y el plan de recuperación. Elegir solo un mecanismo con evidencia para la variante. Si requiere guardar bloques, partir del respaldo fresco, preservar bytes ajenos, omitir bloques iguales y detenerse ante un acuse dudoso. No hacer reintentos ciegos ni restauraciones automáticas. Verificar el resultado visual y releer cuando proceda.
5. **Registro y arquitectura.** Un transporte activo futuro se separará del inventario y del protocolo. Registrar únicamente paquetes de configuración autorizados, sentido, tiempos y resultados en una ubicación local excluida de Git. No registrar otras colecciones. Sin comandos arbitrarios, actualizaciones, restablecimientos de fábrica ni fuerza bruta. GUI aplazada hasta demostrar un cambio de color real.

## 8. Reproducción y comprobaciones

Los comandos de compilación y uso están en [README.md](README.md). El siguiente inventario adicional de PowerShell solo pide a Windows nodos presentes. La salida elimina la parte de la instancia que podría contener un número de serie.

```powershell
Get-PnpDevice -PresentOnly |
    Where-Object { $_.InstanceId -like 'HID\*' } |
    Sort-Object InstanceId |
    Select-Object Status, Class,
        @{Name='Dispositivo'; Expression={ ($_.InstanceId -split '\\')[1] }},
        @{Name='Uso'; Expression={ $_.HardwareID -match '^HID_DEVICE_UP:' }}
```

Se ejecutaron la compilación optimizada, `cargo fmt --check`, Clippy con avisos como errores y 11 pruebas sin dispositivo. Se probaron `devices` e `info` en Windows con cable y receptor, ambas simulaciones en RAM y el rechazo de comandos de aplicación. Las revisiones de Gemini Neon Extra y Claude Opus 5.6 High se limitaron al texto suministrado y señalaron la ambigüedad del dispositivo, las consultas activas y el riesgo de estados parciales. Las comprobaciones de esta fase no equivalen a una prueba funcional de color.
