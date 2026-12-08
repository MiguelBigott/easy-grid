# Prepara el entorno (Rust GNU + MinGW) y ejecuta cargo.
# Uso:  .\run.ps1            -> compila y abre Easy Grid (modo rápido de desarrollo)
#       .\run.ps1 release    -> compila la versión optimizada y la abre
#       .\run.ps1 test       -> ejecuta las pruebas
param([string]$mode = "run")

$mingw = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Directory -Filter "BrechtSanders.WinLibs*" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($mingw) { $env:Path = "$($mingw.FullName)\mingw64\bin;$env:Path" }
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

Set-Location $PSScriptRoot
switch ($mode) {
    "release" { cargo run --release }
    "test"    { cargo test }
    "build"   { cargo build --release }
    default   { cargo run }
}
