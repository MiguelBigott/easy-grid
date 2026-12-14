# Easy Grid

Creador de collages de escritorio, escrito 100 % en Rust (egui/eframe), inspirado en la
facilidad de Instagram Layout pero **sin límite de fotos ni de formatos**: verticales,
horizontales, cuadradas o panorámicas, todas juntas.

## Instalación

Desde [Codex](https://github.com/MiguelBigott/codex), en la sección Codex: **Instalar**. Codex
la descarga, verifica su suma SHA-256 y te avisa de las versiones nuevas.

También puedes descargar `EasyGrid-Setup-<versión>.exe` desde [Releases](../../releases/latest)
y ejecutarlo. Se instala en `C:\Program Files\Easy Grid` (o en `C:\Program Files\Codex\Easy Grid`
desde Codex) y ofrece crear un acceso directo en el escritorio.

## Qué hace

- **Añade fotos sin límite**: botón *Añadir fotos* o arrastra archivos/carpetas a la ventana.
  JPG, PNG, WEBP, GIF, BMP y TIFF; respeta la orientación EXIF de las fotos del móvil.
- **Pega con Ctrl+V**: copia una captura con *Recortes* (o una imagen del navegador) y pégala;
  cada Ctrl+V añade otra foto. Se guardan como PNG temporales para exportar a tamaño completo.
  El lienzo se adapta solo a la proporción exacta en la que todos los recortes se ven
  completos, sin cortar nada (contando espaciado y margen), y se recalcula si cambias el
  espaciado, el margen o giras una foto. Deja de ajustarse cuando eliges un formato a mano y
  vuelve a hacerlo al vaciar el collage.
- **Carrusel de diseños** (panel izquierdo): Cuadrícula, Filas, Columnas y varios
  *Mosaicos* generados automáticamente. 🎲 *Más* genera mosaicos nuevos.
  Todos los diseños buscan que cada celda tenga la forma de su foto para recortar lo mínimo.
- **Plantillas** (pestaña del panel izquierdo): 28 cuadrículas fijas, como las de Canva, de 1
  a 12 fotos y agrupadas por cantidad. La foto 1 va al primer espacio, la 2 al segundo, etc.;
  los espacios libres muestran un «+» (clic para elegir fotos, o Ctrl+V para pegar). Las que
  tienen menos espacios que fotos se ven apagadas, y si pegas más fotos de las que caben,
  vuelves solo a los diseños automáticos. Con una plantilla el lienzo no cambia de formato
  al pegar. Están definidas en `src/templates.rs`.
- **Lienzo**: 1:1, 4:5, 9:16, 16:9, 3:4, 4:3, 2:3, 3:2 o proporción personalizada.
- **Bordes**: espaciado (2 px de fábrica), margen exterior, esquinas redondeadas y color de
  fondo (o transparente para PNG). Se recuerdan tal como los dejaste la última vez.
- **Editar en el lienzo**:
  - Arrastrar una foto → moverla dentro de su espacio, como en Canva (mientras la mueves se
    ve la foto entera, translúcida). Si la sueltas sobre otra foto, se intercambian.
  - Clic derecho + arrastrar (o Ctrl + arrastrar) → solo mover, nunca intercambiar.
  - Rueda del ratón → zoom. Doble clic → reiniciar encuadre. Supr → quitar la foto.
  - Panel derecho: girar, espejo, mover antes/después, zoom, quitar.
- **Pincel** (barra superior, junto a los formatos): dibuja líneas de colores sobre el collage,
  como en *Recortes*. La flecha del botón elige color (8) y grosor; Ctrl+Z deshace el último
  trazo y el panel derecho tiene «Borrar todos los dibujos».
- **Texto** (al lado del pincel): clic en cualquier parte del collage y escribe. Opciones:
  negrita, tamaño, color y un marco sólido detrás para resaltarlo, con su propio color.
  Arrastra un texto para moverlo, doble clic para editarlo y Supr para quitarlo. La letra es
  Segoe UI, la de Windows.
- **Exportar** en PNG o JPG, y **Copiar** (botón junto a Exportar, o Ctrl+C) para pegar el
  collage en WhatsApp, Instagram web, un correo, etc. Los dos salen siempre en **máxima
  calidad**: el tamaño se calcula para que ninguna foto se achique (la de más detalle queda
  píxel por píxel), a partir de las originales a resolución completa, con un mínimo de 1080 px
  de ancho y un máximo de 8192 px por lado. El JPG va con calidad 100; el PNG no pierde nada.
  El panel derecho muestra el tamaño final. Los dibujos y textos salen igual, a esa misma calidad.

## Estilo

La interfaz sigue el estilo Apple (guía `appledesign.md`): grises de sistema de iOS/macOS,
un solo azul de acción, letra Segoe UI (o Inter si está instalada), barra superior de 48 px
con control segmentado para el formato, botones en píldora, interruptor y deslizadores de
iOS, listas agrupadas en el inspector, menú de calidad al estilo macOS con ✓ y ventana sin
marco con semáforo (minimizar, ampliar, cerrar) a la derecha. Modo oscuro estilo iPhone
(predeterminado) y claro con el botón de luna/sol. El tema y los bordes se guardan en
`%APPDATA%\EasyGrid\ajustes.txt`.

## Movimiento

Todo se mueve solo como respuesta a lo que haces, y siempre desde donde lo hiciste:

- **Cambio de tema**: el tema nuevo se abre en círculo desde el botón de luna/sol (0,46 s).
- **Cambio de diseño, mezclar, girar o pegar**: cada foto se desliza de su celda vieja a la
  nueva y el lienzo cambia de forma con ella (0,42 s); las fotos nuevas aparecen con un
  fundido. Si estás arrastrando algo, el cambio es inmediato.
- **Selección y hover**: los anillos y fondos aparecen con un fundido corto (0,2 s).
- **Avisos**: suben 12 px al entrar (0,42 s) y salen rápido (0,22 s).

Si en Windows está desactivado *Mostrar animaciones* (Accesibilidad → Efectos visuales),
la app no anima nada.

## Rendimiento

Las fotos se decodifican y se preparan en hilos aparte; la interfaz sube como mucho 4
texturas por cuadro, así que pegar 60 fotos no traba la ventana. Los diseños en mosaico se
buscan en todos los núcleos. En reposo la app no redibuja (0 % de CPU).

Para medir: `$env:EASYGRID_PERF="1"` antes de abrirla; cada segundo anota los tiempos por
cuadro en `%TEMP%\easygrid-perf.log`.

Ventana: arrastra la barra superior para moverla, doble clic para ampliarla, y los bordes
para cambiar su tamaño.

## Logo

«Teselas»: tres piezas de pergamino en su sitio y la cuarta, de oro, levantada antes de
encajar, con el marcapáginas rojo de las apps de Codex. Para regenerarlo (requiere Edge):

```powershell
.\logos\generar_logo.ps1
```

Escribe `logos\logo.svg`, una versión simplificada para 16–32 px (`logos\logo-chico.svg`),
`assets\logo.png` (256 px, para el catálogo y la ventana) y `assets\app.ico`, que `build.rs`
incrusta en el .exe.

## Cómo ejecutarlo

Requiere Rust (toolchain `stable-x86_64-pc-windows-gnu`) y MinGW-w64 (WinLibs). El script
`run.ps1` prepara el PATH automáticamente:

```powershell
.\run.ps1            # modo desarrollo
.\run.ps1 release    # versión optimizada (la recomendada para usarla)
.\run.ps1 test       # pruebas
```

El ejecutable optimizado queda en `target\release\easy_grid.exe` y se puede copiar a
cualquier carpeta.

Para armar el instalador (requiere además [NSIS](https://nsis.sourceforge.io)):

```powershell
.\instalador\compilar.ps1
```

Deja en `dist\` `EasyGrid.exe`, `EasyGrid-Setup-<versión>.exe`, las licencias y
`SHA256SUMS.txt`, que son los archivos de cada release. La versión se toma de `Cargo.toml`.

## Estructura

| Archivo | Qué contiene |
|---|---|
| `src/layout.rs` | Motor de diseños (cuadrícula, filas, columnas, mosaicos en árbol) |
| `src/templates.rs` | Plantillas de cuadrícula (espacios fijos, como las de Canva) |
| `src/photo.rs`  | Carga de fotos, EXIF, miniaturas, giros y encuadre |
| `src/marks.rs` | Dibujos del pincel y textos (modelo, colores, letra) |
| `src/export.rs` | Render a resolución completa y guardado PNG/JPG |
| `src/app.rs`    | Interfaz: barra, diseños, lienzo e inspector |
| `src/settings.rs` | Preferencias que se recuerdan (tema y bordes) |
| `src/motion.rs` | Duraciones y curvas de las animaciones; respeta *Mostrar animaciones* de Windows |
| `src/perf.rs` | Registro de tiempos por cuadro (`EASYGRID_PERF=1`) |
| `build.rs` | Incrusta `assets/app.ico` en el .exe con `windres` |
| `instalador/` | Instalador NSIS, imagen lateral y `compilar.ps1` |
| `logos/` | Logo en SVG, su generador y las propuestas que se descartaron |
| `src/theme.rs`  | Paleta clara/oscura, letra y estilo de egui |
| `src/widgets.rs`| Controles estilo Apple: íconos, píldoras, segmentado, interruptor, deslizador, semáforo |
