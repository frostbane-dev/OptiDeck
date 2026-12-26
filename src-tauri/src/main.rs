// Evita abrir una ventana de consola adicional en Windows en builds de release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    optideck_lib::crash::install_panic_hook();
    optideck_lib::run();
}
