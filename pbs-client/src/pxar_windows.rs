//! Windows-specific pxar archive creation and extraction.
//!
//! Simplified implementation that works without Unix-specific metadata.

use std::collections::HashSet;
use std::ffi::CString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{bail, format_err, Error};
use bitflags::bitflags;
use pathpatterns::{MatchEntry, MatchList, MatchType};
use pxar::{Metadata, PxarVariant};

use pbs_datastore::catalog::BackupCatalogWriter;

// --- Flags ---

bitflags! {
    pub struct Flags: u64 {
        const WITH_2SEC_TIME = 0x01;
        const WITH_READ_ONLY = 0x02;
        const WITH_PERMISSIONS = 0x04;
        const WITH_OWNER = 0x08;
        const WITH_ACL = 0x10;
        const WITH_XATTRS = 0x20;
        const WITH_DEVICE_NODES = 0x40;
        const WITH_FIFOS = 0x80;
        const WITH_SOCKETS = 0x100;
        const WITH_FLAG_NODUMP = 0x200;
        const WITH_FLAG_DIRSYNC = 0x400;
        const WITH_FLAG_IMMUTABLE = 0x800;
        const WITH_FLAG_APPEND = 0x1000;
        const WITH_FLAG_NOCOMP = 0x2000;
        const WITH_FLAG_PROJINHERIT = 0x4000;
        const WITH_SUBVOLUME = 0x8000;
        const WITH_SUBVOLUME_RO = 0x10000;
        const WITH_SELINUX = 0x20000;
        const WITH_FCAPS = 0x40000;
        const WITH_QUOTA_PROJID = 0x80000;
        const WITH_FAT_ATTRS = 0x100000;
    }
}

impl Default for Flags {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Flags {
    pub const DEFAULT: Self = Self::from_bits_truncate(
        Self::WITH_2SEC_TIME.bits()
            | Self::WITH_READ_ONLY.bits()
            | Self::WITH_PERMISSIONS.bits()
            | Self::WITH_OWNER.bits()
            | Self::WITH_FAT_ATTRS.bits(),
    );
}

// --- Options and types ---

bitflags! {
    pub struct OverwriteFlags: u8 {
        const FILE = 0x01;
        const SYMLINK = 0x02;
        const HARDLINK = 0x04;
    }
}

pub type ErrorHandler = Box<dyn FnMut(Error) -> Result<(), Error> + Send>;

#[derive(Debug)]
pub enum PxarExtractContext {
    ExtractDevice,
}

impl std::fmt::Display for PxarExtractContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExtractDevice => write!(f, "extracting device node"),
        }
    }
}

impl std::error::Error for PxarExtractContext {}

#[derive(Default, Clone)]
pub struct PxarCreateOptions {
    pub device_set: Option<HashSet<u64>>,
    pub patterns: Vec<MatchEntry>,
    pub entries_max: usize,
    pub skip_lost_and_found: bool,
    pub skip_e2big_xattr: bool,
}

pub struct PxarExtractOptions<'a> {
    pub match_list: &'a [MatchEntry],
    pub extract_match_default: bool,
    pub allow_existing_dirs: bool,
    pub overwrite_flags: OverwriteFlags,
    pub on_error: Option<ErrorHandler>,
}

pub const ENCODER_MAX_ENTRIES: usize = 1024 * 1024;

// --- Archive creation ---

fn metadata_from_std(meta: &std::fs::Metadata) -> Metadata {
    // pxar::Metadata implements From<&std::fs::Metadata> which handles
    // mode, mtime, uid/gid on unix. On Windows it sets file type flags.
    Metadata::from(meta)
}

/// Create a pxar archive from a directory (Windows version).
pub async fn create_archive<T, F>(
    source_dir: PathBuf,
    writer: T,
    _feature_flags: Flags,
    callback: F,
    catalog: Option<Arc<Mutex<dyn BackupCatalogWriter + Send>>>,
    options: PxarCreateOptions,
) -> Result<(), Error>
where
    T: pxar::encoder::SeqWrite + Send,
    F: Fn(&Path) -> Result<(), Error> + Send + Sync + 'static,
{
    let meta = std::fs::metadata(&source_dir)
        .map_err(|e| format_err!("cannot stat {:?}: {}", source_dir, e))?;
    let root_meta = metadata_from_std(&meta);

    let mut encoder = pxar::encoder::aio::Encoder::new(
        PxarVariant::Unified(writer),
        &root_meta,
        None,
    ).await?;

    encode_dir(
        &mut encoder,
        &source_dir,
        &PathBuf::new(),
        &callback,
        &catalog,
        &options,
    )
    .await?;

    encoder.finish().await?;
    encoder.close().await?;
    Ok(())
}

fn encode_dir<'a, T: pxar::encoder::SeqWrite + Send>(
    encoder: &'a mut pxar::encoder::aio::Encoder<'_, T>,
    fs_path: &'a Path,
    archive_path: &'a Path,
    callback: &'a (dyn Fn(&Path) -> Result<(), Error> + Send + Sync),
    catalog: &'a Option<Arc<Mutex<dyn BackupCatalogWriter + Send>>>,
    options: &'a PxarCreateOptions,
) -> futures::future::BoxFuture<'a, Result<(), Error>> {
    Box::pin(async move {
        let mut entries: Vec<_> = std::fs::read_dir(fs_path)
            .map_err(|e| format_err!("read_dir {:?}: {}", fs_path, e))?
            .filter_map(|e| e.ok())
            .collect();

        // pxar requires sorted entries
        entries.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

        for entry in entries {
            let file_name = entry.file_name();
            let name_str = file_name.to_string_lossy();

            if options.skip_lost_and_found && name_str == "lost+found" {
                continue;
            }

            let child_archive = archive_path.join(&file_name);

            // Check exclusion patterns — MatchList::matches takes path as AsRef<[u8]> and a GetFileMode
            let is_dir = entry.file_type().ok().map(|t| t.is_dir()).unwrap_or(false);
            let child_archive_bytes = child_archive.to_string_lossy();
            let file_mode: Option<u32> = if is_dir { Some(pxar::format::mode::IFDIR as u32) } else { None };
            let match_result = options.patterns.matches(child_archive_bytes.as_bytes(), file_mode);
            if let Ok(Some(MatchType::Exclude)) = match_result {
                continue;
            }

            let child_fs = fs_path.join(&file_name);
            let meta = match std::fs::symlink_metadata(&child_fs) {
                Ok(m) => m,
                Err(e) => {
                    log::warn!("skipping {:?}: {}", child_fs, e);
                    continue;
                }
            };

            callback(&child_archive)?;

            let pxar_meta = metadata_from_std(&meta);
            let ft = meta.file_type();

            if ft.is_dir() {
                if let Some(ref cat) = catalog {
                    let c_name = CString::new(name_str.as_bytes())?;
                    cat.lock().unwrap().start_directory(c_name.as_c_str())?;
                }

                // create_directory returns () — it pushes state onto the encoder's stack
                encoder.create_directory(name_str.as_ref() as &str, &pxar_meta).await?;
                encode_dir(encoder, &child_fs, &child_archive, callback, catalog, options).await?;
                encoder.finish().await?;

                if let Some(ref cat) = catalog {
                    cat.lock().unwrap().end_directory()?;
                }
            } else if ft.is_file() {
                let file_size = meta.len();
                if let Some(ref cat) = catalog {
                    let c_name = CString::new(name_str.as_bytes())?;
                    cat.lock().unwrap().add_file(c_name.as_c_str(), file_size, meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0))?;
                }

                match std::fs::File::open(&child_fs) {
                    Ok(file) => {
                        // create_file signature: (&mut self, metadata, file_name, file_size)
                        let mut contents = encoder.create_file(&pxar_meta, name_str.as_ref() as &str, file_size).await?;
                        let mut buf = vec![0u8; 256 * 1024];
                        let mut reader = io::BufReader::new(file);
                        loop {
                            let n = io::Read::read(&mut reader, &mut buf)?;
                            if n == 0 { break; }
                            contents.write_all(&buf[..n]).await?;
                        }
                    }
                    Err(e) => {
                        log::warn!("cannot open {:?}: {} (skipping)", child_fs, e);
                    }
                }
            } else if ft.is_symlink() {
                match std::fs::read_link(&child_fs) {
                    Ok(target) => {
                        // add_symlink signature: (&mut self, metadata, file_name: AsRef<Path>, target: AsRef<Path>)
                        encoder.add_symlink(&pxar_meta, name_str.as_ref() as &str, target.as_path()).await?;
                    }
                    Err(e) => {
                        log::warn!("cannot read symlink {:?}: {} (skipping)", child_fs, e);
                    }
                }
            } else {
                log::debug!("skipping special file {:?}", child_fs);
            }
        }
        Ok(())
    })
}

// --- Archive extraction ---

/// Extract a pxar archive to a directory (Windows version).
pub fn extract_archive<T>(
    mut decoder: pxar::decoder::Decoder<T>,
    target: &Path,
    _feature_flags: Flags,
    callback: impl Fn(&Path),
    options: PxarExtractOptions,
) -> Result<(), Error>
where
    T: pxar::decoder::SeqRead,
{
    let allow_existing_dirs = options.allow_existing_dirs;
    let overwrite_flags = options.overwrite_flags;

    loop {
        let entry = match decoder.next() {
            None => break,
            Some(entry) => entry?,
        };

        let path = entry.path().to_path_buf();
        callback(&path);

        // Check match list — MatchList::matches takes path as AsRef<[u8]> and a GetFileMode
        let is_dir = matches!(entry.kind(), pxar::EntryKind::Directory);
        let path_bytes = path.to_string_lossy();
        let file_mode: Option<u32> = if is_dir { Some(pxar::format::mode::IFDIR as u32) } else { None };
        let match_result = options.match_list.matches(path_bytes.as_bytes(), file_mode);
        let dominated = match match_result {
            Ok(Some(MatchType::Exclude)) => continue,
            Ok(Some(MatchType::Include)) => false,
            Ok(None) => !options.extract_match_default,
            Err(_) => !options.extract_match_default,
        };
        if dominated {
            continue;
        }

        let full_path = target.join(&path);

        match entry.kind() {
            pxar::EntryKind::Directory => {
                match std::fs::create_dir_all(&full_path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists && allow_existing_dirs => {}
                    Err(e) => return Err(format_err!("create dir {:?}: {}", full_path, e)),
                }
            }
            pxar::EntryKind::File { size, .. } => {
                if let Some(parent) = full_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }

                let exists = full_path.exists();
                if exists && !overwrite_flags.contains(OverwriteFlags::FILE) {
                    log::warn!("skipping existing file {:?}", full_path);
                    // drain contents via decoder.contents()
                    if let Ok(Some(mut contents)) = decoder.contents() {
                        io::copy(&mut contents, &mut io::sink())?;
                    }
                    continue;
                }

                let mut file = std::fs::File::create(&full_path)
                    .map_err(|e| format_err!("create file {:?}: {}", full_path, e))?;
                if let Ok(Some(mut contents)) = decoder.contents() {
                    io::copy(&mut contents, &mut file)?;
                }

                // Try to set mtime
                if let Ok(mtime) = filetime_from_pxar(entry.metadata()) {
                    let _ = filetime::set_file_mtime(&full_path, mtime);
                }
            }
            pxar::EntryKind::Symlink(link) => {
                if let Some(parent) = full_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let target_path = link.as_os_str();
                // On Windows, creating symlinks may require elevated privileges
                #[cfg(windows)]
                {
                    let target_meta = std::fs::metadata(target_path);
                    let result = if target_meta.map(|m| m.is_dir()).unwrap_or(false) {
                        std::os::windows::fs::symlink_dir(target_path, &full_path)
                    } else {
                        std::os::windows::fs::symlink_file(target_path, &full_path)
                    };
                    if let Err(e) = result {
                        log::warn!("cannot create symlink {:?}: {}", full_path, e);
                    }
                }
                #[cfg(not(windows))]
                {
                    let _ = target_path;
                    log::debug!("skipping symlink {:?} on non-windows non-unix", full_path);
                }
            }
            pxar::EntryKind::Hardlink(_) => {
                log::debug!("skipping hardlink {:?} (not supported on Windows)", full_path);
            }
            pxar::EntryKind::Device(_) => {
                log::debug!("skipping device node {:?}", full_path);
            }
            pxar::EntryKind::Fifo => {
                log::debug!("skipping FIFO {:?}", full_path);
            }
            pxar::EntryKind::Socket => {
                log::debug!("skipping socket {:?}", full_path);
            }
            pxar::EntryKind::GoodbyeTable => {} // internal
            _ => {} // Version, Prelude, etc.
        }
    }

    Ok(())
}

fn filetime_from_pxar(meta: &Metadata) -> Result<filetime::FileTime, Error> {
    let secs = meta.stat.mtime.secs;
    let nsecs = meta.stat.mtime.nanos;
    Ok(filetime::FileTime::from_unix_time(secs, nsecs))
}

// --- Stub functions for API compatibility ---

/// Create a tar archive from a pxar stream (stub for Windows).
pub async fn create_tar<T, W>(
    output: W,
    accessor: pxar::accessor::aio::Accessor<T>,
    path: PathBuf,
    verbose: bool,
) -> Result<(), Error>
where
    T: Clone + pxar::accessor::ReadAt + Send + Sync + 'static,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    bail!("tar creation from pxar is not yet supported on Windows");
}

/// Create a zip archive from a pxar stream (stub for Windows).
pub async fn create_zip<T, W>(
    output: W,
    accessor: pxar::accessor::aio::Accessor<T>,
    path: PathBuf,
    verbose: bool,
) -> Result<(), Error>
where
    T: Clone + pxar::accessor::ReadAt + Send + Sync + 'static,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    bail!("zip creation from pxar is not yet supported on Windows");
}

/// Extract a sub-directory from a pxar accessor (stub for Windows).
pub async fn extract_sub_dir<T>(
    _target: &Path,
    _accessor: pxar::accessor::aio::Accessor<T>,
    _path: PathBuf,
    _feature_flags: Flags,
    _options: PxarExtractOptions<'_>,
) -> Result<(), Error>
where
    T: Clone + pxar::accessor::ReadAt + Send + Sync + 'static,
{
    bail!("sub-directory extraction is not yet supported on Windows");
}

/// Extract a sub-directory from a pxar decoder (stub for Windows).
pub async fn extract_sub_dir_seq<T>(
    _target: &Path,
    _decoder: pxar::decoder::aio::Decoder<T>,
    _path: PathBuf,
    _feature_flags: Flags,
    _options: PxarExtractOptions<'_>,
) -> Result<(), Error>
where
    T: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    bail!("sub-directory extraction is not yet supported on Windows");
}

// --- Formatting helpers ---

pub fn format_single_line_entry(entry: &pxar::Entry) -> String {
    let path = entry.path();
    let kind = match entry.kind() {
        pxar::EntryKind::Directory => "d",
        pxar::EntryKind::File { .. } => "f",
        pxar::EntryKind::Symlink(_) => "l",
        pxar::EntryKind::Hardlink(_) => "h",
        pxar::EntryKind::Device(_) => "dev",
        pxar::EntryKind::Fifo => "fifo",
        pxar::EntryKind::Socket => "sock",
        pxar::EntryKind::GoodbyeTable => "bye",
        _ => "?",
    };
    format!("{} {:?}", kind, path)
}

pub fn format_multi_line_entry(entry: &pxar::Entry) -> String {
    format_single_line_entry(entry)
}
