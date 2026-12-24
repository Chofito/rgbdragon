# Investigación del Redragon UCAL K673 PRO en Windows

**Windows 11 Pro x64, compilación 26300 · 23 de diciembre de 2026**

**Resultado actual.** USB y 2.4 GHz devolvieron la misma firma `03 00 00 00 00 BA`, identificada como PRO-MAX en los archivos del fabricante. El perfil de iluminación se leyó y respaldó por ambas conexiones. Un color temporal por USB se vio en el teclado sin escribir el perfil, pero una tecla se quedó repitiendo cuando volvió el efecto normal. **Falta aclarar ese cambio de efecto antes de usar Live mientras se escribe.** No se ha escrito ningún ajuste. Las secciones 1 a 8 conservan el diagnóstico histórico de la versión 0.1. La [Fase 2A](#fase-2a) documenta la identificación, la [Fase 2B](#fase-2b), el perfil, y la [Fase 2C](#fase-2c), el primer color real.

## Dictamen de la Fase 1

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

*Actualización. La [Fase 2B](#suma-de-recepción-resuelta) resolvió el sentido de recepción. El de transmisión sigue abierto.*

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

## Fase 2A

### Alcance y transporte

El propietario autorizó la identificación por las dos conexiones. Se mantienen fuera de alcance la configuración, la iluminación real, la matriz, el emparejamiento y el firmware. Las operaciones se seleccionan explícitamente por transporte. La presencia por USB puede comprobarse sin enviar comandos. No se ha documentado un equivalente USB del estado del receptor.

- **Cable.** Se aisló la operación de identidad documentada por [Nicx-ARG](https://github.com/Nicx-ARG/k673-tray/blob/9d343f75470cf76a41299674dd0db4ca073e7364/src/proto.rs) y [Steammaker212](https://github.com/Steammaker212/signalrgb-redragon-k673rgb-pro/blob/b69be69acacdf5b06447a065d19beac2211fcbce/Redragon_K673RGB_Pro_Controller.js). Se usa exclusivamente `MI_01 COL06` con un Feature de 520 bytes, ID 06. La petición tiene ocho bytes `06 82 01 00 01 00 06 00` y 512 ceros. Después de 50 ms se pide una sola respuesta de ID 06. Se exige la cabecera completa reflejada y una firma de seis bytes desde el índice 8. [HidD_SetFeature](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/hidsdi/nf-hidsdi-hidd_setfeature) y [HidD_GetFeature](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/hidsdi/nf-hidsdi-hidd_getfeature) reciben el tamaño declarado en el descriptor. GetFeature indica éxito o error, sin entregar un contador independiente de bytes transferidos. La firma debe aparecer en un búfer nuevo.
- **Radio.** Siguiendo [A7ALABS](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Keyboard.swift#L261-L276), el Output 07 consulta el enlace y el 05 consulta la identidad. Son informes de ID 13, de 20 bytes, con sumas respectivas 1B y 19. En modo `identify` solo se autoriza el segundo envío tras una respuesta de estado válida con enlace en esa misma sesión. Se lee por la misma colección y se omiten notificaciones ajenas conocidas dentro de un límite de ocho lecturas por solicitud. No existe un identificador de transacción que permita distinguir con certeza una notificación espontánea de estado idéntica a la respuesta. Se verifica integridad de los informes solicitados y se rechaza la identidad si difiere del formato de 10 bytes de datos de la captura pública.
- **Windows.** Se conservó la API HID nativa mediante `windows-sys` para inspeccionar y usar el mismo handle sin enumerar otras colecciones en un backend adicional. El transporte usa E/S síncrona para [Output e Input](https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/sending-hid-reports) y funciones HidD para Feature. Cada sesión limita la espera a tres segundos. Al agotar el plazo se solicita [cancelación de la E/S del hilo privado](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelsynchronousio). La cancelación no garantiza que una petición ya enviada no haya llegado al dispositivo.
- **Protecciones.** Se selecciona una única ruta por VID, PID, interfaz, colección y uso. Al reabrir se comprueban esos datos, revisión, tipo, tamaños e ID de los informes. Solo la colección de fabricante elegida se abre sin compartir durante la consulta activa. La inspección pasiva sigue compartiendo lectura y escritura. Un mutex coordina instancias de esta CLI en la misma sesión de Windows. El hilo privado conserva los recursos y comprueba la cancelación antes de cada operación de informes. El cierre admite hasta 250 ms adicionales de espera tras agotar el plazo. No hay reintentos automáticos ni cambio de transporte. Las trazas no incluyen rutas de instancia ni el resto del búfer Feature.

### Resultados en la unidad del propietario

Se verificó que el servicio de OpenRGB estuviera detenido y que no quedaran procesos visibles del instalador ni del configurador de Redragon. Las pruebas reales se ejecutaron de una en una, fuera del conjunto de pruebas automatizadas.

**USB por cable, identificación confirmada.** Un único intercambio en `258A:010C MI_01 COL06` devolvió los siguientes 14 bytes iniciales. El resto de la memoria de respuesta no se registró.

```text
TX  06 82 01 00 01 00 06 00  (+ 512 ceros)
RX  06 82 01 00 01 00 06 00  03 00 00 00 00 BA
```

La cabecera coincide byte por byte. La firma de la unidad es `03 00 00 00 00 BA`. Corresponde a la entrada PRO-MAX de las configuraciones locales y concuerda con la caché. Identifica la variante de protocolo sin determinar cómo se comercializó la unidad. No se consultó la versión de firmware por cable. El ejemplo Live para `0x73` sigue siendo una simulación de otra variante. La implementación para BA que se estudió altera ajustes antes de transmitir. No se probó esa operación.

**Receptor de 2.4 GHz, enlace e identidad confirmados.** El propietario verificó que escribía en modo 2.4 GHz. La primera ejecución obtuvo respuesta positiva de estado. Tras una pausa de 80 ms se solicitó la identidad y se agotó el plazo de tres segundos sin recibir la respuesta esperada. La CLI solicitó cancelar la E/S y salió sin reenvío. El propietario autorizó una segunda ejecución manual con una pausa de un segundo entre solicitudes. En esta segunda ejecución Windows completó ambas salidas y recibimos ambas respuestas.

```text
TX  13 07 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 1B
RX  13 07 01 00 01 01 00 00 00 00 00 00 00 00 00 00 00 00 00 1D

TX  13 05 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 19
RX  13 05 01 00 0A 03 00 00 00 00 BA 00 00 10 00 00 00 00 00 F0
```

La respuesta 07 declaró un byte con valor 01. La versión 0.2 restringe ahora el estado a un byte de valor 00 o 01. Un estado diferente detiene la secuencia. La respuesta 05 declaró diez bytes de datos y coincidió exactamente con la [captura independiente](https://github.com/mmaatteusz/redragon-k673-pro-protocol/blob/5875b97c0433a70697eb6c0590544ff0682cfb44/captures/battery-session.csv). Los bytes 5 a 10 coinciden con la firma USB. Los bytes 13 y 14 son `10 00`, que [A7ALABS](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Keyboard.swift#L273-L276) muestra como `1000`. Su significado exacto y la versión comercial del firmware siguen sin confirmar.

Un éxito con la pausa larga no demuestra que la pausa corta causara el primer fallo ni determina el intervalo mínimo. La CLI conserva un segundo de separación sin reenvíos automáticos. Los cuatro informes de la segunda ejecución tienen `p[18] = 0` y sumas válidas. La discrepancia para fragmentos completos de configuración sigue abierta.

### Verificación y límites

Las tramas anteriores se registraron en la aplicación, no en una captura física del bus. Los [ensayos de protocolo](src/protocol.rs) reproducen el enlace activo, las dos respuestas de identidad y el primer tiempo agotado. El ensayo USB rellena con ceros los bytes no registrados. Los ensayos no abren dispositivos. Las revisiones textuales de Neon Extra y Opus 5.6 High precedieron a las consultas. Se reforzó el aislamiento de la colección y se añadió cancelación con comprobación de plazo antes de cada envío y lectura.

No se solicitó ni se escribió el perfil, la paleta, los píxeles, la matriz, las macros ni el firmware. El siguiente hito sería una lectura controlada del perfil BA y la comprobación de que se puede respaldar íntegramente, con autorización aparte. No se deduce de la firma común que sean intercambiables los comandos entre cable y radio ni que el modo Música sea temporal.

## Fase 2B

### Lectura y respaldo del perfil

El propietario autorizó consultar el perfil. Se añadieron dos solicitudes a la lista cerrada, una por conexión. Cada sesión confirma antes la firma `0xBA`, hace dos lecturas separadas por un segundo y guarda un JSON solo si ambas son válidas e iguales. Un fallo detiene la sesión sin reenvíos. El 23 de diciembre de 2026 se ejecutó una sesión por radio y otra por cable, ambas correctas al primer intento.

```text
2.4 GHz  TX  13 44 01 (+ 16 ceros) 58     RX  10 fragmentos, 9 de 14 bytes y 1 de 2
USB      TX  06 84 00 00 01 00 80 00 (+ 512 ceros)
         RX  06 84 00 00 01 00 80 00 (+ 128 bytes de perfil)
```

En ambas conexiones el perfil termina en `5A A5`. [A7ALABS](https://github.com/A7ALABS/redragon-k673-macos/blob/86ff84757449a07c5f917116f9f451380caf862e/Sources/K673Kit/Keyboard.swift#L53-L118) documenta estos campos para el receptor. Los valores leídos fueron los mismos por cable.

| Posición | Valor | Interpretación |
| --- | --- | --- |
| 9 | `00` | Sin colores personalizados |
| 10 | `0C` | Efecto 12, Reaction |
| 24 | `06` | Reposo a los 180 segundos |
| 80 | `04` | Brillo 4 de 4 para Reaction |
| 81 | `47` | Velocidad 4 de 4 y selector multicolor |

La interpretación no se contrastó con el programa de Redragon. **Los dos perfiles coinciden en 127 de 128 bytes.** La posición 14 vale `01` por radio y `00` por USB. No aparece documentada en las fuentes consultadas. Podría depender de la conexión, pero solo hay una muestra de cada una. Hasta aclararlo, un respaldo tomado por una conexión no debe escribirse por la otra.

El respaldo cubre solo este bloque. No se leyeron la paleta, los colores por posición, la matriz ni las macros.

### Suma de recepción resuelta

Cinco de los diez fragmentos recibidos por radio llevan un valor distinto de cero en `p[18]` y permiten distinguir las dos fórmulas.

| Fragmento | `p[18]` | Suma recibida | Suma de `p[0]` a `p[17]` | Suma de `p[0]` a `p[18]` |
| ---: | --- | --- | --- | --- |
| 4 | `47` | `33` | `EC` | `33` |
| 5 | `47` | `81` | `3A` | `81` |
| 6 | `47` | `82` | `3B` | `82` |
| 7 | `44` | `89` | `45` | `89` |
| 8 | `04` | `35` | `31` | `35` |

**En recepción, la suma incluye `p[18]`.** Las dos lecturas dieron los mismos valores, que quedan como [prueba de regresión](tests/protocol_evidence.rs). El resultado coincide con la investigación independiente para Windows y no con la fórmula que Swift usa al transmitir. No demuestra qué fórmula exige el teclado en una escritura por radio, ni si la comprueba. Todas las solicitudes enviadas hasta ahora tienen `p[18] = 0`.

### Modo Live en la variante BA

Se compararon las dos implementaciones con más evidencia. Ambas envían el mismo Feature de 520 bytes por `MI_01 COL06`, con cabecera `06 08 00 00 01 00 7A 01` y 378 bytes RGB intercalados.

| | [Steammaker212](https://github.com/Steammaker212/signalrgb-redragon-k673rgb-pro/blob/b69be69acacdf5b06447a065d19beac2211fcbce/README.md), `0x73` | [Nicx-ARG](https://github.com/Nicx-ARG/k673-tray/blob/9d343f75470cf76a41299674dd0db4ca073e7364/src/proto.rs), `0xBA` |
| --- | --- | --- |
| Antes de transmitir | Nada | Escribe el perfil con `[9] = 01`, `[10] = 15` y `[59] = 47`, en hexadecimal |
| Al terminar | Deja de enviar y vuelve el efecto anterior | Escribe el perfil original y lo relee |
| Persistencia del cuadro | Su autor afirma que no se guarda en la memoria flash | El código lo describe como volátil |
| Ritmo | 10 cuadros por segundo. Por encima de unos 15 su teclado dejó de mostrarlos | 30 por defecto. Su autor no ha medido el rendimiento a 45 o 60 |

En esta unidad `[59]` ya vale `47`, así que el cambio de Nicx-ARG afectaría a dos bytes, 9 y 10. **No se encontró evidencia de qué hace un teclado `0xBA` al recibir cuadros sin ese cambio previo.** Nicx-ARG siempre modifica el perfil y no explica si es imprescindible.

Su repositorio no declara una licencia y cita como fuente del protocolo a HIDra, con GPL-3.0. Se usan los datos del protocolo como referencia, sin copiar código.

### Siguiente prueba propuesta

Conviene hacer la primera prueba de color por USB. Cada cuadro cabe en un solo informe, sin fragmentos ni suma de control, así que no depende de la duda pendiente en la transmisión por radio. Cada etapa requiere autorización independiente.

1. **Cuadros temporales sin tocar el perfil.** Leer el perfil y compararlo con el respaldo USB, enviar un color uniforme a 10 cuadros por segundo durante tres segundos, detenerse y volver a leerlo. Si el color no aparece, terminar ahí. Si el perfil cambia, avisar y no escribir nada más.
2. **Solo si la etapa 1 no muestra color.** Preparar el cambio de los bytes 9 y 10 con un respaldo USB reciente, restauración verificada y un plan para una desconexión a mitad de la prueba. Es una escritura de configuración que podría persistir.

### Verificación y límites de la Fase 2B

Neon Extra y Opus 5.6 High revisaron el texto del código antes de las consultas, sin ejecutar comandos. La comparación de respaldos se añadió después de esa revisión y no accede al teclado. Las pruebas automatizadas tampoco abren dispositivos. Las trazas proceden de la aplicación, no de una captura del bus. No se escribió el perfil, la paleta, los colores, la matriz, las macros ni el firmware.

## Fase 2C

### Primer color real por USB

El propietario autorizó una ejecución de la primera etapa propuesta. La CLI comprobó la firma `0xBA` y que el perfil fuera idéntico al respaldo USB. Después envió 30 cuadros iguales de `#FF0055` y volvió a leer el perfil.

```text
TX  06 08 00 00 01 00 7A 01  FF 00 55 …   (520 bytes, 30 veces)
```

| Medida | Resultado |
| --- | --- |
| Cuadros aceptados por Windows | 30 de 30 en 3.009 ms |
| Separación entre envíos | De 100 a 101 ms |
| Duración de cada envío | De 11 a 12 ms |
| Perfil antes y después | 128 de 128 bytes iguales |
| Color visto por el propietario | Fucsia o rosa |
| Iluminación al terminar | Volvió su efecto normal, sin intervención |

**La variante `0xBA` muestra los cuadros Live sin cambiar antes el perfil.** El cambio previo que hace Nicx-ARG no fue necesario en esta unidad. Solo se releyó el perfil, así que no se puede afirmar nada sobre otras zonas de la memoria. Tampoco se comprobó tecla por tecla que el color fuera uniforme.

### Incidente, tecla repetida

El propietario contó que, al escribir «color», el teclado se quedó escribiendo `llllllll`. Se recuperó solo y después escribía con normalidad. Precisó que ocurrió **cuando se apagó el rosa y volvía el efecto normal, no mientras se veía el color**.

- **Lo observado.** Una repetición en una sola prueba, situada por el propietario en el cambio de efecto. No hay un registro con tiempos. La CLI no abrió las colecciones de teclado.
- **Qué enviaba la CLI entonces.** Ya no mandaba cuadros. Según las pausas del código, la consulta de identidad salió 1,1 segundos después del último cuadro y la de perfil, unos 2,1 segundos después.
- **Hipótesis principal.** Al volver a su efecto, el teclado está ocupado un instante y atiende tarde el aviso de tecla soltada, así que Windows repite la letra. Encaja con Nicx-ARG, que espera 400 ms tras cambiar el perfil porque «el teclado repinta al cambiar de modo».
- **Alternativa sin descartar.** Que influyera la consulta de identidad, si coincidió con el cambio. Se desconoce cuánto dura el color tras el último cuadro.
- **Qué debilita.** La idea inicial de que el envío continuo de cuadros retrasaba las teclas. Una sola prueba no basta para descartarla.
- **Precedente.** En un [Redragon K580](https://forum.signalrgb.com/t/redragon-k580-vata-is-not-working-properly-the-keys-are-sticking/9575) con SignalRGB se pegaban las teclas. Su dueño lo resolvió con paquetes más pequeños y más pausa entre ellos, y lo atribuyó a un microcontrolador poco potente. Es otro modelo y otro protocolo, y allí ocurría durante el envío.
- **Sin otros casos.** No se encontraron informes similares en los repositorios consultados para el K673.

La CLI muestra ahora un aviso antes de transmitir. No se repitió la prueba.

### Opciones siguientes

1. **Medir el cambio de efecto.** Repetir los 3 segundos de color y no enviar ninguna consulta hasta 5 segundos después del último cuadro. Mientras tanto, la CLI anotaría cuándo se pulsa, se repite y se suelta una tecla, solo en su propia ventana y sin guardar qué tecla es. Eso separaría las dos hipótesis. Conviene hacerlo primero, porque las otras opciones también cambian de efecto.
2. **Color fijo con el efecto Steady del teclado.** Se escribiría la configuración una vez y el teclado mantendría el color sin tráfico continuo. Es una escritura persistente. Antes hay que leer y respaldar la paleta por USB, contrastar su formato y preparar una restauración verificada.
3. **Live para música, animaciones y pantalla.** Si el problema está solo en el cambio de efecto, bastaría con no cortar la transmisión mientras haya teclas pulsadas. También habría que evitar pausas que devuelvan el efecto normal a mitad de uso.

Cada opción requiere autorización.

### Verificación de la Fase 2C

Neon Extra revisó solo el texto del código y aprobó una ejecución sin encontrar bloqueos. Su revisión no anticipó un efecto sobre la escritura, y tampoco lo hizo la revisión propia. Después se amplió el plazo de la sesión de 10 a 12 segundos por recomendación suya. Las pruebas automatizadas no abren dispositivos y no pueden detectar este tipo de incidente.

## Fase 2D

### Color según el volumen

El propietario pidió un comando que siga el volumen del equipo y termine cuando pulse Enter. **Lo ejecutó él y contó que funcionó de maravilla.** No se conservan tiempos ni la duración de esa prueba. Usa el mismo cuadro y el mismo ritmo de la Fase 2C, sin consultas ni escrituras nuevas.

- **Audio.** Consulta el volumen maestro, el silencio y el pico de la salida predeterminada con [EndpointVolume](https://learn.microsoft.com/en-us/windows/win32/coreaudio/endpointvolume-api). No captura sonido.
- **Final.** Tras Enter sigue enviando color 2 segundos, para que no haya una tecla pulsada cuando vuelva el efecto normal. Después pasa 5 segundos sin tráfico antes de releer el perfil. Eso reduce el riesgo de repetir una tecla, pero no demuestra la causa del incidente.
- **Límites.** Termina a los 30 minutos aunque nadie pulse Enter. Sin entrada de consola no llega a enviar color. Si el envío se detiene más de un segundo, no lo reanuda, para no añadir otro cambio de efecto. En esos cortes no hay margen de 2 segundos. Si un envío queda bloqueado, el plazo vence 13 segundos después del último cuadro aceptado.
- **Riesgo conocido.** La rueda de volumen también es una tecla. Si se repitiera al volver el efecto, podría seguir subiendo el volumen, así que conviene soltarla antes de terminar.
- **Revisión.** Neon Extra revisó solo el texto y aprobó con cambios. De ahí salieron el arranque sin envío, la parada tras una interrupción y el cambio de salida de audio.

## Fase 2E

### Música, portada y luz por tecla

**El propietario ejecutó el modo `portada` de la versión 0.6.0 y le gustó el resultado.** Su foto muestra morado arriba y rosa abajo, como la vista previa, y contó que la tomó escribiendo. No mencionó teclas repetidas. El cuadro, la cabecera y el ritmo son los de la Fase 2C. Lo nuevo es que cada luz lleva su propio color y que no hay límite de tiempo.

- **Por qué no se combina con el efecto del teclado.** Los cuadros Live sustituyen a la iluminación propia, así que Reaction deja de verse mientras se transmite. La luz al pulsar se reproduce desde el equipo.
- **Por qué no puede quedarse fijo.** El color Live dura mientras lleguen cuadros. No se conoce una forma de guardarlo en el teclado. Para que sea permanente, un programa tiene que seguir transmitiendo.
- **Posiciones.** Las 82 luces se llevaron a 16 columnas y 6 filas a partir de las coordenadas de A7ALABS para PRO-MAX. La foto coincide con ese reparto, aunque no se ha comprobado tecla por tecla.
- **Sonido.** [Captura en bucle](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) de la salida predeterminada. Abrirla tardó entre 2 y 15 segundos la primera vez y unos 6 ms después. La espera ocurre dentro de Windows, en un hilo aparte que no detiene los cuadros.
- **Portada.** [Controles multimedia de Windows](https://learn.microsoft.com/en-us/uwp/api/windows.media.control), solo lectura. Spotify entregó una imagen de 300 × 300 sin marco.
- **Teclas.** [Raw Input](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input) filtrado por el VID y PID del cable. No usa un gancho global, que sí podría retrasar la escritura.
- **Comprobado sin teclado.** La vista previa siguió música real y los colores de la portada. Windows aceptó la suscripción de teclas.
- **Revisión.** Neon Extra revisó solo el texto y aprobó con cambios. De ahí salió la protección ante paquetes de audio vacíos. Un corte repentino mientras se escribe, por ejemplo por un error USB, no tiene los 2 segundos de margen y podría repetir una tecla.
- **Ajuste de la 0.6.1.** Las barras apenas se distinguían en la foto. Pasaron de 16 a 8, cada una se estira entre su mínimo y su máximo recientes, el fondo bajó del 20 % al 5 % y el volumen de Windows limita la altura. No cambia nada de lo que se envía por HID, salvo los colores.

## Fase 2F

### App con ventana

La versión 0.7.0 añade una ventana con interruptor. **Probada en el teclado real por cable USB** el 23 de diciembre de 2026: su dueño informó de que todo funcionaba bien. El cuadro, la cabecera, el ritmo y las consultas son los de las fases anteriores. No hay operaciones HID nuevas.

- **Sin respaldo previo.** La app exige la firma `0xBA` y un perfil válido, pero no lo compara con un archivo. Al apagar vuelve a leerlo y avisa si cambió algún byte. La línea de comandos conserva la comparación con el respaldo.
- **Ajustes en marcha.** El modo, el fondo y la luz por tecla se pueden cambiar con las luces encendidas. Con la luz por tecla desactivada, el programa retira su suscripción a Raw Input y deja de recibir teclas.
- **Fin ordenado.** Tanto el interruptor como el cierre de la ventana siguen los pasos conocidos, con 2 segundos más de color, 5 de silencio y relectura. Al cerrar, la ventana desaparece y el proceso termina unos 9 segundos después.
- **Vista previa.** La ventana dibuja las 82 luces con el último cuadro que aceptó el teclado. Con las luces apagadas muestra el efecto con música inventada, que nunca se envía.
- **Primera revisión.** Neon Extra revisó solo el texto y la bloqueó antes de cualquier prueba real. Un fallo durante el apagado podía mostrarse como un final normal, y abrir o cerrar la escucha de teclas podía detener el envío. Se corrigieron sus seis hallazgos.
- **Segunda revisión.** Neon Extra dio por resueltos los seis y aprobó con cambios. La escucha de teclas seguía abierta unos 6 segundos después del último color, y podía quedar abierta si Windows no devolvía una llamada al teclado. Ahora termina con el último cuadro o, como máximo, 100 ms después de acabar la sesión. También se corrigieron tres mensajes que podían perderse y el margen de 2 segundos al llegar al tope de 30 minutos de `pulse`.
- **Sonido sin respuesta.** El 23 de diciembre de 2026, en las pruebas simuladas de la ventana, `IAudioClient::Initialize` en modo de captura en bucle no volvió en más de 60 segundos. Los pasos anteriores tardaron 8 ms en total. A las 17:59:35 Windows cerró su servicio de sonido por no responder (`AppHangXProcB1`) y lo reinició, y la siguiente captura volvió a quedarse esperando. No se conoce la causa. Se cerraron varias simulaciones mientras Windows abría la captura, y eso pudo contribuir. Desde entonces solo se abre una captura a la vez y la app avisa a los 20 segundos.
- **Riesgo conocido.** Una tecla pulsada al volver el efecto normal todavía puede repetirse cerca de un segundo. La ventana lo advierte.
