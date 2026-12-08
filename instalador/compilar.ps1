# Compila EasyGrid.exe y su instalador en dist\, y escribe dist\SHA256SUMS.txt.
# Requiere: Rust (stable-x86_64-pc-windows-gnu), MinGW-w64 (WinLibs) y NSIS (makensis).
#
#     .\instalador\compilar.ps1
#
# La versión se toma de Cargo.toml.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot -Parent
Set-Location $raiz

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$makensis = 'C:\Program Files (x86)\NSIS\makensis.exe'
$toolchain = Join-Path $env:USERPROFILE '.rustup\toolchains\stable-x86_64-pc-windows-gnu'
Write-Host "Easy Grid $version"

# Mismo entorno que run.ps1: MinGW (windres y el enlazador) y cargo.
$mingw = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Directory -Filter "BrechtSanders.WinLibs*" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($mingw) { $env:Path = "$($mingw.FullName)\mingw64\bin;$env:Path" }
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

cargo build --release --locked
if ($LASTEXITCODE) { throw 'cargo build falló' }

$dist = Join-Path $raiz 'dist'
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory $dist | Out-Null
Copy-Item target\release\easy_grid.exe (Join-Path $dist 'EasyGrid.exe')

# ---------- Licencias ----------
# LICENSE.txt es la licencia MIT de la app. LICENCIAS-TERCEROS.txt junta las de todo lo que va
# dentro del .exe (la biblioteca estándar de Rust, los crates y las tipografías de egui).
Copy-Item LICENSE (Join-Path $dist 'LICENSE.txt')
$terceros = @("Licencias de terceros incluidas en EasyGrid.exe.")
$rust = Join-Path $toolchain 'share\doc\rust\licenses'
if (Test-Path $rust) {
    Get-ChildItem $rust -File | ForEach-Object {
        $terceros += "==== Rust: licencias de la distribución, con su biblioteca estándar ($($_.Name)) ====`n" + (Get-Content -Raw $_.FullName)
    }
}
$meta = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-gnu | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'cargo metadata falló' }
# Solo los crates que entran al .exe: los del árbol de dependencias normales del paquete.
$nodos = @{}; foreach ($n in $meta.resolve.nodes) { $nodos[$n.id] = $n }
$usados = @{}; $pendientes = [System.Collections.Generic.Queue[string]]::new(); $pendientes.Enqueue($meta.resolve.root)
while ($pendientes.Count) {
    $id = $pendientes.Dequeue()
    foreach ($d in $nodos[$id].deps) {
        if (($d.dep_kinds | Where-Object { $null -eq $_.kind }) -and -not $usados.ContainsKey($d.pkg)) {
            $usados[$d.pkg] = $true; $pendientes.Enqueue($d.pkg)
        }
    }
}
$meta.packages | Where-Object { $usados.ContainsKey($_.id) } | Sort-Object name, version | ForEach-Object {
    $paquete = $_
    $dir = Split-Path $paquete.manifest_path -Parent
    $archivos = Get-ChildItem $dir -Recurse -Depth 2 -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|OFL|UFL)' }
    if ($archivos) {
        foreach ($a in $archivos) {
            $terceros += "==== $($paquete.name) $($paquete.version) ($($a.FullName.Substring($dir.Length + 1))) ====`n" + (Get-Content -Raw $a.FullName)
        }
    } else {
        $terceros += "==== $($paquete.name) $($paquete.version) ====`nLicencia: $($paquete.license)"
    }
}
Set-Content (Join-Path $dist 'LICENCIAS-TERCEROS.txt') ($terceros -join "`n`n") -Encoding utf8

# El .nsi está en UTF-8 sin BOM: sin /INPUTCHARSET, makensis lo lee como ANSI y rompe las tildes.
& $makensis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" instalador\instalador.nsi
if ($LASTEXITCODE) { throw 'makensis falló' }

# Suma SHA-256 con el formato de sha256sum, que Codex verifica antes de instalar.
$setup = "EasyGrid-Setup-$version.exe"
$suma = (Get-FileHash -Algorithm SHA256 (Join-Path $dist $setup)).Hash.ToLower()
Set-Content (Join-Path $dist 'SHA256SUMS.txt') "$suma *$setup" -Encoding ascii -NoNewline

Get-ChildItem $dist -File | Format-Table Name, @{n = 'MB'; e = { [math]::Round($_.Length / 1MB, 2) } }
