//! nc: which build this is, for the menu's small print ("PlayRO d57g · client 1a2b3c4"). The build name comes from
//! PLAYRO_BUILD in the environment of the cargo build (the d57x build scripts export it; "dev" without), the commit
//! from the client's git tree (build.rs). Compiled in, so the same on iOS, the Mac and the Deck.

/// The build's name ("d57g"), "dev" when the build script set none
pub fn build_name() -> &'static str {
    name_or_dev(option_env!("PLAYRO_BUILD"))
}

/// The client's short commit
pub fn client_sha() -> &'static str {
    env!("PLAYRO_CLIENT_SHA")
}

/// "PlayRO d57g · client 1a2b3c4"
pub fn label() -> String {
    format_label(build_name(), client_sha())
}

fn name_or_dev(v: Option<&'static str>) -> &'static str {
    v.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("dev")
}

fn format_label(name: &str, sha: &str) -> String {
    // no "· client unknown" when the commit could not be read
    if sha == "unknown" { format!("PlayRO {name}") } else { format!("PlayRO {name} · client {sha}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_names_the_build_and_the_commit() {
        assert_eq!(format_label("d57g", "6843de1"), "PlayRO d57g · client 6843de1");
        assert_eq!(name_or_dev(None), "dev");
        assert_eq!(name_or_dev(Some(" ")), "dev");
        assert_eq!(name_or_dev(Some("d57g")), "d57g");
        assert!(label().starts_with("PlayRO "));
        assert!(!client_sha().is_empty());
    }
}
