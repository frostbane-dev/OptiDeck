fn main() {
    // En Windows MSVC la pila por defecto es de solo 1 MiB, insuficiente para WebView2 + rustls + async.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/STACK:8388608");
    }
    tauri_build::build()
}
