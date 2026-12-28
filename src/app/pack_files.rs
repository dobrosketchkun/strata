use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;
pub(super) fn save_json(
    root: &Path,
    name: &str,
    doc: &serde_json::Value,
    original: &mut Option<String>,
) -> Result<(), String> {
    let path = root.join(name);
    if &read(&path)? != original {
        return Err(format!(
            "{name} changed on disk. Reopen the editor before saving."
        ));
    }
    let data = serde_json::to_string_pretty(doc).unwrap() + "\n";
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = staged(root, &data).map_err(|e| e.to_string())?;
    if let Some(old) = original.as_ref() {
        staged(root, old)
            .map_err(|e| e.to_string())?
            .persist(path.with_extension("json.bak"))
            .map_err(|e| format!("Backup failed / {e}"))?;
    }
    tmp.persist(&path).map_err(|e| e.to_string())?;
    *original = Some(data);
    Ok(())
}
pub(super) fn read(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} / {e}", path.display())),
    }
}
pub(super) fn staged(root: &Path, data: &str) -> io::Result<NamedTempFile> {
    let mut tmp = NamedTempFile::new_in(root)?;
    tmp.write_all(data.as_bytes())?;
    tmp.as_file().sync_all()?;
    Ok(tmp)
}
