//! The APK's assets/payload.tar (android/build.sh: server/ with conf, db, npc and the empty ragnarok.db; hud/;
//! english/data; extra-data/data) unpacked into the app's internal storage, once per payload: assets/payload.stamp
//! names it, and `<install>/STAMP` holds the one unpacked. rAthena reads its files with fopen, the client its loose
//! files by path: an asset cannot be either, so they live on disk. The save (save/ragnarok.db) is never in there.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Instant;

use winit::platform::android::activity::AndroidApp;

fn asset(app: &AndroidApp, name: &str) -> Result<impl Read, String> {
    let c = std::ffi::CString::new(name).map_err(|e| e.to_string())?;
    app.asset_manager().open(&c).ok_or_else(|| format!("no asset {name} in the APK"))
}

/// Unpacks the payload when its stamp differs from the unpacked one: what was done
pub fn unpack(app: &AndroidApp, install: &Path) -> Result<String, String> {
    let mut stamp = String::new();
    asset(app, "payload.stamp")?.read_to_string(&mut stamp).map_err(|e| e.to_string())?;
    let stamp = stamp.trim().to_string();
    let have = fs::read_to_string(install.join("STAMP")).unwrap_or_default();
    if have.trim() == stamp && install.join("server/conf").is_dir() {
        return Ok(format!("{stamp} already unpacked"));
    }
    let started = Instant::now();
    // a new payload replaces the old one whole (a script removed upstream must not linger)
    let _ = fs::remove_dir_all(install);
    fs::create_dir_all(install).map_err(|e| e.to_string())?;
    let reader = std::io::BufReader::with_capacity(1 << 20, asset(app, "payload.tar")?);
    let mut archive = tar::Archive::new(reader);
    archive.set_preserve_permissions(false);
    archive.set_preserve_mtime(false);
    let mut files = 0usize;
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        if entry.unpack_in(install).map_err(|e| e.to_string())? && entry.header().entry_type().is_file() {
            files += 1;
        }
    }
    fs::write(install.join("STAMP"), &stamp).map_err(|e| e.to_string())?;
    Ok(format!("{stamp} unpacked: {files} files in {:.1}s", started.elapsed().as_secs_f32()))
}
