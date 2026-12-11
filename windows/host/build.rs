// Links the server DLLs' import libraries from windows/servers/build-servers.sh (NOSTALRE_SERVER_LIBS: their folder);
// the game finds the DLLs beside PlayRO.exe (Windows' DLL search starts in the executable's folder). With
// NOSTALRE_WIN_RES (a resource object windres made: the icon and version info, windows/build.sh) it is linked in.
fn main() {
    println!("cargo:rerun-if-env-changed=NOSTALRE_SERVER_LIBS");
    println!("cargo:rerun-if-env-changed=NOSTALRE_WIN_RES");
    let dir = std::env::var("NOSTALRE_SERVER_LIBS")
        .expect("NOSTALRE_SERVER_LIBS: the folder build-servers.sh built the DLLs and their import libraries into");
    println!("cargo:rerun-if-changed={dir}");
    println!("cargo:rustc-link-search=native={dir}");
    for name in ["nostalre-login", "nostalre-char", "nostalre-map", "nostalre-sqlite"] {
        println!("cargo:rustc-link-lib=dylib={name}");
    }
    if let Ok(res) = std::env::var("NOSTALRE_WIN_RES") {
        println!("cargo:rerun-if-changed={res}");
        println!("cargo:rustc-link-arg-bins={res}");
    }
    // no MinGW runtime DLL beside the game (libgcc_s_seh-1, libwinpthread-1): linked in
    println!("cargo:rustc-link-arg-bins=-static-libgcc");
    println!("cargo:rustc-link-arg-bins=-Wl,-Bstatic");
    println!("cargo:rustc-link-arg-bins=-lwinpthread");
    println!("cargo:rustc-link-arg-bins=-Wl,-Bdynamic");
}
