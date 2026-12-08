//! Incrusta `assets/app.ico` en el .exe de Windows, para que el Explorador, el acceso
//! directo y la barra de tareas muestren el logo. Usa `windres` de MinGW (el mismo que
//! prepara `run.ps1`); si no está, compila igual, solo que sin ícono.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let raiz = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let salida = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico = raiz.join("assets").join("app.ico");
    let rc = salida.join("icono.rc");
    let objeto = salida.join("icono.o");
    let ruta_ico = ico.to_string_lossy().replace('\\', "/");
    std::fs::write(&rc, format!("1 ICON \"{ruta_ico}\"\n")).unwrap();

    let hecho = Command::new("windres")
        .arg("-i")
        .arg(&rc)
        .args(["-O", "coff", "-o"])
        .arg(&objeto)
        .status();
    match hecho {
        Ok(estado) if estado.success() => {
            println!("cargo:rustc-link-arg-bins={}", objeto.display());
        }
        _ => println!("cargo:warning=windres no disponible: el .exe queda sin ícono"),
    }
}
