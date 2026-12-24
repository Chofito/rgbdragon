# chofikeyboard

Luces que siguen tu música en el Redragon UCAL K673 PRO, sin el programa de Redragon.

![La app chofikeyboard](docs/captura.png)

> **Experimental.** Se ha probado en una sola unidad, con Windows 11. Funciona solo por cable USB. Antes de apagar las luces, lee [Apagar sin sorpresas](#apagar-sin-sorpresas).

## Qué hace

chofikeyboard es una app de escritorio ligera y de código abierto. Muestra en el teclado 8 barras que se mueven con lo que suena, con los graves a la izquierda y los agudos a la derecha. El volumen de Windows marca la altura máxima.

| Modo | Colores |
| --- | --- |
| **Portada** | Los principales de la portada de lo que suena, repartidos por zonas del teclado. Sirve con Spotify u otro reproductor que Windows reconozca. |
| **Espectro** | De azul a rojo según la altura de la barra. |

Además puedes elegir:

- Que cada tecla que pulsas se encienda con un color al azar y se apague en 2 segundos.
- En el modo Portada, que las teclas donde no llegan las barras queden con un fondo tenue o apagadas del todo.

La app no escribe la configuración guardada en el teclado ni toca el firmware. El efecto dura mientras está abierta y encendida, y al apagarla vuelve el efecto normal del teclado.

## Compatibilidad

| Sistema y conexión | Estado |
| --- | --- |
| Windows 11, cable USB | Funciona. Probado en una unidad. |
| 2.4 GHz | Todavía no hay color. |
| macOS | Todavía no está lista. Otra persona trabajará en esa versión. |

Es para el **K673 PRO**. Si tu teclado es otra variante del K673 y no da la firma esperada, la app lo rechaza sin enviarle color.

## Instalar

1. Descarga el zip de la [última versión](../../releases/latest).
2. Descomprímelo.
3. Abre `chofikeyboard.exe`.

El ejecutable no está firmado, así que Windows puede mostrar un aviso de SmartScreen.

## Usar

1. Conecta el teclado con el cable USB.
2. Pon música.
3. En la app, elige el modo **Portada** o **Espectro**.
4. Ajusta a tu gusto la luz al pulsar teclas y el fondo.
5. Enciende el interruptor.

La primera vez, el audio puede tardar unos segundos en conectar.

### Apagar sin sorpresas

Cuando vuelve el efecto normal, una tecla que esté pulsada puede quedarse repitiendo alrededor de un segundo. Ocurrió una vez en las pruebas.

Suelta el teclado y la rueda antes de apagar, y espera unos 9 segundos a que termine. Cerrar la ventana también apaga las luces, y necesita el mismo tiempo antes de poder abrir la app otra vez.

## Problemas frecuentes

**El teclado no cambia de color.**
Comprueba que esté conectado por cable USB, porque por 2.4 GHz todavía no hay color. Si es otra variante del K673, puede que la app la haya rechazado.

**Las barras tardan en moverse.**
Windows puede tardar unos segundos en entregar el sonido, sobre todo la primera vez. Si pasan más de 20, la app te avisa. En ese caso apaga las luces y reinicia el equipo, porque el servicio de sonido de Windows puede haberse quedado sin responder.

**Las barras no llegan muy arriba.**
La altura máxima depende del volumen de Windows. Súbelo.

**Las luces desaparecen al cerrar la app.**
Es lo esperado. El teclado no guarda el efecto.

**Windows o el antivirus me avisan.**
El ejecutable no está firmado y, si activas la luz al pulsar, la app lee qué tecla pulsas. Puedes revisar el código y [compilarlo tú](#compilar).

## Privacidad

Nada se guarda ni se envía.

- **Sonido.** La app analiza lo que sale por los altavoces y lo descarta.
- **Portada.** La lee de los controles multimedia de Windows. No usa tu cuenta de Spotify ni internet.
- **Teclas.** Lee qué tecla del K673 pulsas solo si la opción de luz al pulsar está activa.

Un antivirus o un sistema antitrampas podría desconfiar de una app que lee el teclado. Cierra chofikeyboard antes de jugar.

## Línea de comandos

Para diagnóstico existe `chofikeyboard-cli.exe`. Sus opciones se ven con:

```powershell
.\chofikeyboard-cli.exe --help
```

## Compilar

La app está hecha en Rust con [GPUI](https://gpui.rs/), la librería de interfaz del editor Zed.

```powershell
cargo build --release --locked
```

Los requisitos y detalles están en [docs/DESARROLLO.md](docs/DESARROLLO.md).

## Cómo funciona

- [Protocolo](docs/PROTOCOLO.md): cómo se comunica la app con el teclado.
- [Investigación](INVESTIGATION.md): pruebas realizadas y límites de lo que se sabe.

## Autor y licencia

Creado por Rodolfo Robles. Licencia [MIT](LICENSE).

El mapa de teclas y parte del protocolo proceden de [K673 Control de A7ALABS](https://github.com/A7ALABS/redragon-k673-macos), © 2026 A7ALABS, licencia MIT. Las dependencias y sus avisos están en [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Proyecto independiente de Redragon, Spotify y Zed.
