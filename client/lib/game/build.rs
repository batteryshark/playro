//! nc: the build's name for the menu (`build_info`): PLAYRO_BUILD from the build script's environment ("d57g"), and
//! the client's short commit from git (PLAYRO_CLIENT_SHA; "unknown" outside a git tree)
use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let dir = std::env::var("CARGO_MANIFEST_DIR").ok()?;
    let out = Command::new("git").args(args).current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

fn main() {
    println!("cargo:rerun-if-env-changed=PLAYRO_BUILD");
    println!("cargo:rerun-if-changed=build.rs");
    // a new commit (HEAD, the branch it names, packed refs) builds again
    for p in [git(&["rev-parse", "--git-path", "HEAD"]), git(&["rev-parse", "--git-path", "packed-refs"])].into_iter().flatten() {
        if Path::new(&p).is_absolute() || Path::new(&p).exists() {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    if let Some(r) = git(&["symbolic-ref", "-q", "HEAD"]).and_then(|r| git(&["rev-parse", "--git-path", &r])) {
        println!("cargo:rerun-if-changed={r}");
    }
    // a build in a container (the Linux lane) sees no git tree: the lane passes the commit in
    println!("cargo:rerun-if-env-changed=PLAYRO_CLIENT_SHA");
    let sha = std::env::var("PLAYRO_CLIENT_SHA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| git(&["rev-parse", "--short=7", "HEAD"]))
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=PLAYRO_CLIENT_SHA={sha}");
}
