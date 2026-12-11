// Links the server libraries from deck/servers/build-servers.sh (NOSTALRE_SERVER_LIBS: their folder); the
// executable finds them in ../lib next to its bin/ (rpath $ORIGIN/../lib), as the iOS app finds its Frameworks/.
fn main() {
    println!("cargo:rerun-if-env-changed=NOSTALRE_SERVER_LIBS");
    let dir = std::env::var("NOSTALRE_SERVER_LIBS")
        .expect("NOSTALRE_SERVER_LIBS: the folder build-servers.sh built the libraries into");
    println!("cargo:rerun-if-changed={dir}");
    println!("cargo:rustc-link-search=native={dir}");
    for name in ["nostalre-login", "nostalre-char", "nostalre-map", "nostalre-sqlite"] {
        println!("cargo:rustc-link-lib=dylib={name}");
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/../lib");
}
