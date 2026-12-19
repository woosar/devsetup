use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

use crate::system::files::remove_existing;

/// Extracts the single entry whose path ends with `entry_suffix` from a `.tar.gz`.
pub fn extract_tar_gz_entry(archive: &Path, entry_suffix: &str, destination: &Path) -> Result<()> {
    let file = File::open(archive).with_context(|| format!("cannot open {}", archive.display()))?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_string_lossy().into_owned();
        if path == entry_suffix || path.ends_with(&format!("/{entry_suffix}")) {
            let mut output = File::create(destination)
                .with_context(|| format!("cannot create {}", destination.display()))?;
            io::copy(&mut entry, &mut output)?;
            return Ok(());
        }
    }
    bail!("'{entry_suffix}' not found in {}", archive.display())
}

/// Extracts every zip entry for which `pick` returns a relative output path.
pub fn extract_zip(
    archive: &Path,
    destination: &Path,
    pick: impl Fn(&str) -> Option<PathBuf>,
) -> Result<usize> {
    let file = File::open(archive).with_context(|| format!("cannot open {}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .with_context(|| format!("{} is not a zip archive", archive.display()))?;
    let mut extracted = 0;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        if entry.is_dir() {
            continue;
        }
        let Some(safe_name) = entry.enclosed_name() else {
            continue;
        };
        let Some(relative) = pick(&safe_name.to_string_lossy().replace('\\', "/")) else {
            continue;
        };
        let target = destination.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        remove_existing(&target)?;
        let mut output =
            File::create(&target).with_context(|| format!("cannot create {}", target.display()))?;
        io::copy(&mut entry, &mut output)?;
        extracted += 1;
    }
    Ok(extracted)
}
