// Removable media hygiene helpers.

use crate::types::GhostCleanResult;
use std::path::Path;

pub(super) fn clean_camera_dir(
    dir: &std::fs::File,
    path: &Path,
    dev: u64,
    level: usize,
    metadata_tree: bool,
    result: &mut GhostCleanResult,
) -> anyhow::Result<()> {
    use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
    use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
    anyhow::ensure!(level < 256, "Directory nesting limit exceeded");
    if dir.metadata()?.dev() != dev {
        return Ok(());
    }
    for entry in fs::Dir::read_from(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let bytes = name.to_bytes();
        if matches!(bytes, b"." | b"..")
            || bytes.eq_ignore_ascii_case(b".Trashes")
            || bytes.eq_ignore_ascii_case(b".TemporaryItems")
        {
            continue;
        }
        let stat = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if stat.st_dev as u64 != dev {
            continue;
        }
        let child_path = path.join(std::ffi::OsStr::from_bytes(bytes));
        match FileType::from_raw_mode(stat.st_mode) {
            FileType::Directory => {
                let child = std::fs::File::from(fs::openat(
                    dir,
                    name,
                    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                )?);
                let owned = child.metadata()?;
                if owned.dev() != dev || owned.ino() != stat.st_ino {
                    continue;
                }
                let junk = metadata_tree
                    || (level == 0 && matches!(bytes, b".Spotlight-V100" | b".fseventsd"));
                clean_camera_dir(&child, &child_path, dev, level + 1, junk, result)?;
                if junk {
                    let current = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
                    if current.st_dev == stat.st_dev && current.st_ino == stat.st_ino {
                        match fs::unlinkat(dir, name, AtFlags::REMOVEDIR) {
                            Ok(()) => result.directories_removed += 1,
                            Err(_) => result.failed_removals += 1,
                        }
                    }
                }
            }
            FileType::RegularFile
                if metadata_tree || bytes.starts_with(b"._") || bytes == b".DS_Store" =>
            {
                if fs::unlinkat(dir, name, AtFlags::empty()).is_err() {
                    result.failed_removals += 1;
                    continue;
                }
                result.files_removed += 1;
                result.bytes_freed += stat.st_size as u64;
                if result.cleaned_paths.len() < 50 {
                    result.cleaned_paths.push(child_path.display().to_string());
                }
            }
            _ => (),
        }
    }
    Ok(())
}
