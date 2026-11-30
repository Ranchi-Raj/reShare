use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

// Reads the user's desktop save location from the app configuration directory.
pub(super) fn load(preference: &Path) -> Option<PathBuf> {
    let folder: PathBuf = serde_json::from_slice(&fs::read(preference).ok()?).ok()?;
    folder.is_absolute().then_some(folder)
}

// Persists a usable destination before it is applied to future uploads.
pub(super) fn save(preference: &Path, folder: &Path) -> io::Result<()> {
    if !folder.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose an absolute folder path",
        ));
    }
    fs::create_dir_all(folder)?;
    let parent = preference
        .parent()
        .expect("The preference has a parent directory");
    fs::create_dir_all(parent)?;
    let suffix = getrandom::u64().map_err(|error| io::Error::other(error.to_string()))?;
    let temporary = parent.join(format!(".save-location-{suffix:x}.tmp"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        serde_json::to_writer(&mut file, folder)?;
        file.flush()?;
        drop(file);
        fs::rename(&temporary, preference)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_the_latest_destination() {
        let root = std::env::temp_dir().join(format!(
            "reshare-destination-{:x}",
            getrandom::u64().unwrap()
        ));
        let preference = root.join("config").join("save-location.json");
        let first = root.join("reShare");
        let second = root.join("Received files");
        assert_eq!(load(&preference), None);
        save(&preference, &first).unwrap();
        assert_eq!(load(&preference), Some(first));
        save(&preference, &second).unwrap();
        assert!(second.is_dir());
        assert_eq!(load(&preference), Some(second));
        fs::remove_dir_all(root).unwrap();
    }
}
