//! `.osk` files are zip archives. Imported ones are untrusted.
use std::{fs, io::{self, Read}, path::{Path, PathBuf}};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

/// Skin files; `json` holds osu!lazer layouts.
const KEEP: [&str; 9] = ["png", "jpg", "jpeg", "wav", "mp3", "ogg", "ini", "txt", "json"];
const MAX_TOTAL: u64 = 1 << 30;
const MAX_FILES: usize = 10_000;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Extracts into a new folder under `skins`, never into an existing one.
pub fn import(osk: &Path, skins: &Path) -> Result<PathBuf, String> {
    let mut zip = ZipArchive::new(fs::File::open(osk).map_err(err)?).map_err(|e| trf!("Not an .osk/zip: {e}", "Это не .osk/zip: {e}"))?;
    if zip.len() > MAX_FILES {
        return Err(tr!("The archive has too many files", "В архиве слишком много файлов").into());
    }
    let mut entries = Vec::new();
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(err)?;
        let Some(path) = file.enclosed_name().filter(|_| !file.is_dir()) else { continue };
        let wanted = path.extension().is_some_and(|e| KEEP.iter().any(|k| e.eq_ignore_ascii_case(k)));
        // `.editor` holds our own records; a stranger's must not drive file operations here.
        let hidden = path.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
        if wanted && !hidden && !path.to_string_lossy().contains(':') {
            entries.push((i, path));
        }
    }
    // Some archives wrap everything in one folder.
    let top = entries.first().and_then(|e| e.1.components().next()).map(|c| PathBuf::from(c.as_os_str()));
    let top = top.filter(|t| entries.iter().all(|e| e.1.starts_with(t) && e.1 != *t));
    if entries.is_empty() {
        return Err(tr!("The archive has no skin files", "В архиве нет файлов скина").into());
    }
    let name = osk.file_stem().and_then(|s| s.to_str()).map(|s| s.trim().trim_end_matches('.')).filter(|s| !s.is_empty()).unwrap_or("skin");
    fs::create_dir_all(skins).map_err(err)?;
    let dest = (1..).map(|n| skins.join(if n == 1 { name.to_string() } else { format!("{name} ({n})") })).find(|p| !p.exists()).unwrap();
    fs::create_dir(&dest).map_err(err)?;
    let extract = |zip: &mut ZipArchive<fs::File>| -> Result<(), String> {
        let mut total = 0;
        for (i, path) in &entries {
            let target = dest.join(top.as_ref().and_then(|t| path.strip_prefix(t).ok()).unwrap_or(path));
            fs::create_dir_all(target.parent().unwrap()).map_err(err)?;
            let mut out = fs::File::create(&target).map_err(err)?;
            // Counted while copying: the sizes declared in the archive can lie.
            total += io::copy(&mut zip.by_index(*i).map_err(err)?.take(MAX_TOTAL - total + 1), &mut out).map_err(err)?;
            if total > MAX_TOTAL {
                return Err(tr!("The archive is too large", "Архив слишком большой").into());
            }
        }
        Ok(())
    };
    if let Err(e) = extract(&mut zip) {
        // Only the folder created above is removed.
        let _ = fs::remove_dir_all(&dest);
        return Err(e);
    }
    Ok(dest)
}

/// Packs a skin folder, without the editor's own `.editor` data.
pub fn export(skin: &Path, osk: &Path) -> Result<(), String> {
    let partial = osk.with_extension("osk.part");
    let result = pack(skin, &partial, osk).and_then(|()| fs::rename(&partial, osk).map_err(err));
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

fn pack(skin: &Path, partial: &Path, osk: &Path) -> Result<(), String> {
    let mut zip = ZipWriter::new(fs::File::create(partial).map_err(err)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut dirs = vec![skin.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).map_err(err)? {
            let path = entry.map_err(err)?.path();
            if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) || path == partial || path == osk {
                continue;
            }
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = path.strip_prefix(skin).map_err(err)?.to_string_lossy().replace('\\', "/");
            zip.start_file(name, options).map_err(err)?;
            io::copy(&mut fs::File::open(&path).map_err(err)?, &mut zip).map_err(err)?;
        }
    }
    zip.finish().map_err(err).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn round_trip_and_hostile_entries() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-zip-{}", std::process::id()));
        let skin = root.join("src");
        fs::create_dir_all(skin.join(".editor")).unwrap();
        fs::write(skin.join("skin.ini"), "a").unwrap();
        fs::write(skin.join(".editor/x.json"), "{}").unwrap();
        export(&skin, &root.join("My.osk")).unwrap();
        assert!(export(&root.join("nowhere"), &root.join("Bad.osk")).is_err() && !root.join("Bad.osk.part").exists());
        let skins = root.join("skins");
        let first = import(&root.join("My.osk"), &skins).unwrap();
        assert!(first.join("skin.ini").is_file() && !first.join(".editor").exists());
        assert_eq!(import(&root.join("My.osk"), &skins).unwrap(), skins.join("My (2)"));

        let bad = root.join("bad.osk");
        let mut zip = ZipWriter::new(fs::File::create(&bad).unwrap());
        for name in ["pack/cursor.png", "pack/run.exe", "../escape.png", "pack/.editor/y.json"] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(b"x").unwrap();
        }
        zip.finish().unwrap();
        let out = import(&bad, &skins).unwrap();
        let names: Vec<_> = fs::read_dir(&out).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["cursor.png"]);
        assert!(!root.join("escape.png").exists() && !skins.join("escape.png").exists());
        fs::remove_dir_all(&root).unwrap();
    }
}
