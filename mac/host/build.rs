// Links the server dylibs from mac/servers/build-servers.sh (NOSTALRE_SERVER_LIBS: their folder); the app finds them
// in PlayRO.app/Contents/Frameworks (rpath @executable_path/../Frameworks), as the iOS app finds its Frameworks/.
fn main() {
    println!("cargo:rerun-if-env-changed=NOSTALRE_SERVER_LIBS");
    let dir = std::env::var("NOSTALRE_SERVER_LIBS")
        .expect("NOSTALRE_SERVER_LIBS: the folder build-servers.sh built the dylibs into");
    println!("cargo:rerun-if-changed={dir}");
    println!("cargo:rustc-link-search=native={dir}");
    for name in ["nostalre-login", "nostalre-char", "nostalre-map", "nostalre-sqlite"] {
        println!("cargo:rustc-link-lib=dylib={name}");
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
    // the main display's size and backing scale (screen.rs)
    println!("cargo:rustc-link-lib=framework=CoreGraphics");
    // test screenshots of the game's own window (shot.rs)
    println!("cargo:rustc-link-lib=framework=ImageIO");
    println!("cargo:rustc-link-lib=framework=CoreFoundation");
}
