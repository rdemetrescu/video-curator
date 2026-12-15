//! O `libmpv2-sys` pede `-lmpv`, mas não diz onde procurar. No Linux o
//! `libmpv-dev` instala no caminho padrão; para Windows (cross-compiling) aponte
//! `MPV_LIB_DIR` para a pasta com `libmpv.dll.a` do pacote "mpv-dev".
fn main() {
    println!("cargo:rerun-if-env-changed=MPV_LIB_DIR");
    if let Ok(dir) = std::env::var("MPV_LIB_DIR") {
        println!("cargo:rustc-link-search=native={}", dir);
    }
}
