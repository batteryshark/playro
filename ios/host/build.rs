// Links the server frameworks from ios/scripts/build-servers.sh (NOSTALRE_SERVER_FRAMEWORKS: their folder for the
// target being built); the app finds them in its Frameworks/ folder.
fn main() {
    println!("cargo:rerun-if-env-changed=NOSTALRE_SERVER_FRAMEWORKS");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "ios" {
        return;
    }
    let dir = std::env::var("NOSTALRE_SERVER_FRAMEWORKS")
        .expect("NOSTALRE_SERVER_FRAMEWORKS: the folder build-servers.sh built the frameworks into");
    println!("cargo:rerun-if-changed={dir}");
    println!("cargo:rustc-link-search=framework={dir}");
    for name in ["NostalreLogin", "NostalreChar", "NostalreMap", "RASQLite"] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/Frameworks");
    // d18: GCController (src/pad.rs)
    println!("cargo:rustc-link-lib=framework=GameController");
    println!("cargo:rustc-link-lib=framework=CoreHaptics");
    // d28: UTType for the save import's document picker (src/save_picker.rs)
    println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
}
