//! O `libmpv2-sys` pede `-lmpv`, mas não diz onde procurar. No Linux o
//! `libmpv-dev` instala no caminho padrão; para Windows (cross-compiling) aponte
//! `MPV_LIB_DIR` para a pasta com `libmpv.dll.a` do pacote "mpv-dev".
//!
//! No Windows, também põe o ícone (assets/icone.ico) dentro do .exe, para o
//! Explorer e os atalhos. Compilando a partir do Linux, usa o
//! `x86_64-w64-mingw32-windres` do mingw-w64.
fn main() {
    println!("cargo:rerun-if-env-changed=MPV_LIB_DIR");
    if let Ok(dir) = std::env::var("MPV_LIB_DIR") {
        println!("cargo:rustc-link-search=native={}", dir);
    }

    // O build.rs roda no computador que compila: vale o sistema de destino
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/icone.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icone.ico");
        if let Err(e) = res.compile() {
            panic!("não deu para pôr o ícone no .exe: {e}");
        }
    }
}
