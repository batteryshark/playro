// Links the server libraries from android/servers/build-servers.sh (NOSTALRE_SERVER_LIBS: their folder); the APK
// carries them in lib/arm64-v8a beside libplayro.so, where Android's linker finds them.
fn main() {
    println!("cargo:rerun-if-env-changed=NOSTALRE_SERVER_LIBS");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    let dir = std::env::var("NOSTALRE_SERVER_LIBS")
        .expect("NOSTALRE_SERVER_LIBS: the folder android/servers/build-servers.sh built the libraries into");
    println!("cargo:rerun-if-changed={dir}");
    println!("cargo:rustc-link-search=native={dir}");
    for name in ["nostalre-login", "nostalre-char", "nostalre-map", "nostalre-sqlite"] {
        println!("cargo:rustc-link-lib=dylib={name}");
    }
    println!("cargo:rustc-link-lib=log");
}
