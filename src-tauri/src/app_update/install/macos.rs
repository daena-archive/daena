//! Tauri has already verified the signed bytes. Stage on the destination
//! volume so a single exchange can replace the bundle without a rename gap.
use std::{fs, io, os::unix::fs::MetadataExt, path::Path, process::Command};

use flate2::read::GzDecoder;
use rustix::fs::{renameat_with, RenameFlags, CWD};

pub(crate) fn install(current: &Path, bytes: &[u8]) -> io::Result<()> {
    replace(current, bytes, |staged| {
        let status = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(staged)
            .status()?;
        if !status.success() {
            return Err(io::Error::other("Invalid application seal"));
        }
        Ok(())
    })
}

fn replace(
    current: &Path,
    bytes: &[u8],
    verify: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let parent = current.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let original = current.symlink_metadata()?;
    if !original.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let work = tempfile::Builder::new()
        .prefix(".daena-update-")
        .tempdir_in(parent)?;
    let mut archive = tar::Archive::new(GzDecoder::new(bytes));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) || !entry.unpack_in(work.path())? {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    let mut roots = fs::read_dir(work.path())?;
    let staged = roots.next().ok_or(io::ErrorKind::InvalidData)??.path();
    if roots.next().is_some()
        || !staged.extension().is_some_and(|ext| ext == "app")
        || !staged.join("Contents/MacOS/daena").is_file()
        || !staged.join("Contents/Info.plist").is_file()
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    verify(&staged)?;
    // Another installer or Finder may have moved the bundle while we unpacked.
    let live = current.symlink_metadata()?;
    if (live.dev(), live.ino()) != (original.dev(), original.ino()) {
        return Err(io::Error::other("Installed app changed during staging"));
    }
    // Never fall back to removing the live app. If the volume does not
    // support RENAME_SWAP, cleanup removes only the staged update.
    renameat_with(CWD, &staged, CWD, current, RenameFlags::EXCHANGE)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};

    #[test]
    fn app_update_only_replaces_the_live_bundle_on_successful_exchange() {
        let root = tempfile::tempdir().unwrap();
        let current = root.path().join("Renamed.app");
        fs::create_dir(&current).unwrap();
        let original = current.join("old");
        fs::write(&original, "original").unwrap();
        let source = tempfile::tempdir().unwrap();
        fs::create_dir_all(source.path().join("Contents/MacOS")).unwrap();
        fs::write(source.path().join("Contents/MacOS/daena"), "new").unwrap();
        fs::write(source.path().join("Contents/Info.plist"), "info").unwrap();
        let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        archive
            .append_dir_all("Daena Archive.app", source.path())
            .unwrap();
        let bytes = archive.into_inner().unwrap().finish().unwrap();
        assert!(replace(&current, b"bad archive", |_| panic!()).is_err());
        assert!(install(&current, &bytes).is_err(), "unsigned bundle");
        // Force the real exchange syscall to fail after successful staging.
        assert!(replace(&current, &bytes, |staged| fs::remove_dir_all(staged)).is_err());
        assert_eq!(fs::read_to_string(original).unwrap(), "original");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        let moved = root.path().join("Moved.app");
        assert!(replace(&current, &bytes, |_| {
            fs::rename(&current, &moved)?;
            fs::create_dir(&current)?;
            fs::write(current.join("other"), "other")
        })
        .is_err());
        assert!(current.join("other").exists());
        assert!(moved.join("old").exists());
        fs::remove_dir_all(&current).unwrap();
        fs::rename(moved, &current).unwrap();
        replace(&current, &bytes, |_| Ok(())).unwrap();
        assert_eq!(
            fs::read(current.join("Contents/MacOS/daena")).unwrap(),
            b"new"
        );
        assert!(!current.join("old").exists());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}
