# Logo de Easy Grid: «Teselas», en el estilo del Copista de Codex (pergamino sobre tinta, oro y
# rojo de rúbrica). Tres piezas en su sitio y la cuarta, de oro, levantada antes de encajar.
#
#     .\logos\generar_logo.ps1
#
# Escribe:
#   logos\logo.svg        logo normal (desde 36 px)
#   logos\logo-chico.svg  versión simplificada para 16-32 px: piezas más grandes, sin el hueco punteado
#   assets\logo.png       256 px, para el README, el catálogo de Codex y el ícono de la ventana
#   assets\app.ico        ícono del .exe (lo incrusta build.rs) y del instalador
#   instalador\lateral.bmp  imagen lateral del instalador
# Requiere Microsoft Edge (dibuja el SVG). No usa Python ni Pillow.

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$raiz = Split-Path $PSScriptRoot -Parent
$logos = $PSScriptRoot
$assets = Join-Path $raiz "assets"
New-Item -ItemType Directory -Force $assets | Out-Null
$edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"

$TINTA = "#16120e"; $BORDE = "#3a3128"; $PERGAMINO = "#ece2cf"; $ORO = "#c9a45c"; $RUBRICA = "#c8483a"

function Get-LogoSvg([bool]$chico) {
    if ($chico) {
        # Piezas de 136 en vez de 112 y sin hueco punteado: a 16 px solo se leen las formas grandes.
        $cuadro = "<rect x=`"8`" y=`"8`" width=`"496`" height=`"496`" rx=`"112`" fill=`"$TINTA`"/>"
        $hueco = ""
        $piezas = @"
<rect x="96" y="100" width="136" height="136" rx="16" fill="$PERGAMINO"/>
  <rect x="96" y="256" width="136" height="136" rx="16" fill="$PERGAMINO"/>
  <rect x="252" y="256" width="136" height="136" rx="16" fill="$PERGAMINO"/>
  <g transform="rotate(9 330 150)">
    <rect x="262" y="82" width="136" height="136" rx="16" fill="$ORO" stroke="$TINTA" stroke-width="10"/>
    <circle cx="330" cy="150" r="18" fill="$TINTA"/>
  </g>
"@
        $marca = "<path d=`"M150 392 V458 L164 444 L178 458 V392 Z`" fill=`"$RUBRICA`"/>"
    } else {
        $cuadro = "<rect x=`"8`" y=`"8`" width=`"496`" height=`"496`" rx=`"112`" fill=`"$TINTA`" stroke=`"$BORDE`" stroke-width=`"10`"/>"
        $hueco = "<rect x=`"256`" y=`"120`" width=`"112`" height=`"112`" rx=`"14`" fill=`"none`" stroke=`"$PERGAMINO`" stroke-opacity=`".35`" stroke-width=`"6`" stroke-dasharray=`"16 11`"/>"
        $piezas = @"
<rect x="128" y="120" width="112" height="112" rx="14" fill="$PERGAMINO"/>
  <rect x="128" y="248" width="112" height="112" rx="14" fill="$PERGAMINO"/>
  <rect x="256" y="248" width="112" height="112" rx="14" fill="$PERGAMINO"/>
  <g transform="rotate(9 334 150)">
    <rect x="278" y="94" width="112" height="112" rx="14" fill="$ORO" stroke="$TINTA" stroke-width="8"/>
    <circle cx="334" cy="150" r="14" fill="$TINTA"/>
  </g>
"@
        $marca = "<path d=`"M174 360 V416 L184 406 L194 416 V360 Z`" fill=`"$RUBRICA`"/>"
    }
    return @"
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  $cuadro
  $hueco
  $piezas
  $marca
</svg>
"@
}

# Dibuja el SVG a 1024 px con fondo transparente.
function ConvertTo-Png([string]$svgPath, [string]$destino) {
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("easygrid-logo-" + [guid]::NewGuid())
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        $url = "file:///" + ($svgPath -replace "\\", "/")
        $html = Join-Path $tmp "p.html"
        Set-Content $html "<html><body style=`"margin:0;background:transparent`"><img src=`"$url`" width=`"1024`" height=`"1024`" style=`"display:block`"></body></html>" -Encoding UTF8
        & $edge --headless --disable-gpu --hide-scrollbars --allow-file-access-from-files "--user-data-dir=$tmp\perfil" `
            "--default-background-color=00000000" "--window-size=1024,1024" "--virtual-time-budget=3000" `
            "--screenshot=$destino" ("file:///" + ($html -replace "\\", "/")) 2>&1 | Out-Null
        for ($i = 0; $i -lt 50 -and -not (Test-Path $destino); $i++) { Start-Sleep -Milliseconds 100 }
        if (-not (Test-Path $destino)) { throw "Edge no generó $destino" }
    } finally {
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# Achica con buen filtro y devuelve los bytes PNG.
function Get-PngBytes([System.Drawing.Image]$origen, [int]$lado) {
    $bmp = New-Object System.Drawing.Bitmap $lado, $lado, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $attr = New-Object System.Drawing.Imaging.ImageAttributes
    $attr.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $g.DrawImage($origen, (New-Object System.Drawing.Rectangle 0, 0, $lado, $lado), 0, 0, $origen.Width, $origen.Height, [System.Drawing.GraphicsUnit]::Pixel, $attr)
    $g.Dispose()
    $ms = New-Object IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return , $ms.ToArray()
}

$svgNormal = Join-Path $logos "logo.svg"
$svgChico = Join-Path $logos "logo-chico.svg"
$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText($svgNormal, (Get-LogoSvg $false), $utf8)
[IO.File]::WriteAllText($svgChico, (Get-LogoSvg $true), $utf8)

$tmpPng = Join-Path ([IO.Path]::GetTempPath()) "easygrid-logo-png"
New-Item -ItemType Directory -Force $tmpPng | Out-Null
$pngNormal = Join-Path $tmpPng "normal.png"; $pngChico = Join-Path $tmpPng "chico.png"
Remove-Item $pngNormal, $pngChico -ErrorAction SilentlyContinue
ConvertTo-Png $svgNormal $pngNormal
ConvertTo-Png $svgChico $pngChico
$normal = [System.Drawing.Image]::FromFile($pngNormal)
$chico = [System.Drawing.Image]::FromFile($pngChico)

try {
    [IO.File]::WriteAllBytes((Join-Path $assets "logo.png"), (Get-PngBytes $normal 256))

    # .ico con una imagen PNG por tamaño (Windows Vista en adelante las lee todas).
    $tam = 16, 20, 24, 30, 32, 36, 40, 48, 64, 128, 256
    $imagenes = foreach ($s in $tam) { , (Get-PngBytes ($(if ($s -le 32) { $chico } else { $normal })) $s) }
    $ms = New-Object IO.MemoryStream
    $w = New-Object IO.BinaryWriter $ms
    $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$tam.Count)
    $offset = 6 + 16 * $tam.Count
    for ($i = 0; $i -lt $tam.Count; $i++) {
        $s = $tam[$i]; $lado = if ($s -ge 256) { 0 } else { $s }
        $w.Write([byte]$lado); $w.Write([byte]$lado); $w.Write([byte]0); $w.Write([byte]0)
        $w.Write([uint16]1); $w.Write([uint16]32)
        $w.Write([uint32]$imagenes[$i].Length); $w.Write([uint32]$offset)
        $offset += $imagenes[$i].Length
    }
    foreach ($b in $imagenes) { $w.Write($b) }
    $w.Flush()
    [IO.File]::WriteAllBytes((Join-Path $assets "app.ico"), $ms.ToArray())
} finally {
    $normal.Dispose(); $chico.Dispose()
}

# Imagen lateral del instalador (al doble de tamaño, para pantallas con escala), como la de
# ClipVault: el logo y el nombre sobre la tinta, con «Grid» en rojo de rúbrica.
$inter = Join-Path (Split-Path $raiz -Parent) "codex\web\fonts\inter-latin-600-normal.woff2"
$fuente = if (Test-Path $inter) { "src: url(`"file:///$($inter -replace '\\', '/')`");" } else { "src: local(`"Segoe UI Semibold`");" }
$logoUrl = "file:///" + ((Join-Path $assets "logo.png") -replace "\\", "/")
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("easygrid-lateral-" + [guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null
try {
    $html = Join-Path $tmp "lateral.html"
    $png = Join-Path $tmp "lateral.png"
    Set-Content $html @"
<html><head><style>
@font-face { font-family: Titulo; $fuente font-weight: 600; }
html, body { margin: 0; width: 328px; height: 628px; overflow: hidden; background: $TINTA; }
body { display: flex; flex-direction: column; align-items: center; color: $PERGAMINO; }
img { width: 200px; height: 200px; margin-top: 150px; }
h1 { margin: 30px 0 0; font-family: Titulo, "Segoe UI", sans-serif; font-weight: 600; font-size: 46px; letter-spacing: -.03em; }
h1 span { color: $RUBRICA; }
</style></head><body><img src="$logoUrl"><h1>Easy <span>Grid</span></h1></body></html>
"@ -Encoding UTF8
    & $edge --headless --disable-gpu --hide-scrollbars --allow-file-access-from-files "--user-data-dir=$tmp\perfil" `
        "--window-size=328,628" "--virtual-time-budget=3000" "--screenshot=$png" ("file:///" + ($html -replace "\\", "/")) 2>&1 | Out-Null
    for ($i = 0; $i -lt 50 -and -not (Test-Path $png); $i++) { Start-Sleep -Milliseconds 100 }
    $img = [System.Drawing.Image]::FromFile($png)
    $bmp = New-Object System.Drawing.Bitmap $img.Width, $img.Height, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.DrawImage($img, 0, 0, $img.Width, $img.Height); $g.Dispose(); $img.Dispose()
    $bmp.Save((Join-Path $raiz "instalador\lateral.bmp"), [System.Drawing.Imaging.ImageFormat]::Bmp); $bmp.Dispose()
} finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Output "logo generado"
