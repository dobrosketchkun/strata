use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;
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
