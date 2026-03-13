use std::collections::HashMap;
use std::path::PathBuf;

#[cfg(unix)]
use nix::dir::Dir;
#[cfg(unix)]
use nix::fcntl::{AtFlags, OFlag};
#[cfg(unix)]
use nix::sys::stat::{fstatat, Mode};

#[cfg(unix)]
pub fn complete_file_name(arg: &str, _param: &HashMap<String, String>) -> Vec<String> {
    let mut result = vec![];

    let mut dirname = PathBuf::from(if arg.is_empty() { "./" } else { arg });

    let is_dir = match fstatat(Some(libc::AT_FDCWD), &dirname, AtFlags::empty()) {
        Ok(stat) => (stat.st_mode & libc::S_IFMT) == libc::S_IFDIR,
        Err(_) => false,
    };

    if !is_dir {
        if let Some(parent) = dirname.parent() {
            dirname = parent.to_owned();
        }
    }

    let mut dir = match Dir::openat(
        Some(libc::AT_FDCWD),
        &dirname,
        OFlag::O_DIRECTORY,
        Mode::empty(),
    ) {
        Ok(d) => d,
        Err(_) => return result,
    };

    for entry in dir.iter().flatten() {
        if let Ok(name) = entry.file_name().to_str() {
            if name == "." || name == ".." {
                continue;
            }
            let mut newpath = dirname.clone();
            newpath.push(name);

            if let Ok(stat) = fstatat(Some(libc::AT_FDCWD), &newpath, AtFlags::empty()) {
                if (stat.st_mode & libc::S_IFMT) == libc::S_IFDIR {
                    newpath.push("");
                    if let Some(newpath) = newpath.to_str() {
                        result.push(newpath.to_owned());
                    }
                    continue;
                }
            }
            if let Some(newpath) = newpath.to_str() {
                result.push(newpath.to_owned());
            }
        }
    }

    result
}

#[cfg(not(unix))]
pub fn complete_file_name(arg: &str, _param: &HashMap<String, String>) -> Vec<String> {
    let mut result = vec![];

    let dirname = PathBuf::from(if arg.is_empty() { "./" } else { arg });

    let search_dir = if dirname.is_dir() {
        dirname.clone()
    } else {
        dirname.parent().map(|p| p.to_owned()).unwrap_or_else(|| PathBuf::from("./"))
    };

    let entries = match std::fs::read_dir(&search_dir) {
        Ok(e) => e,
        Err(_) => return result,
    };

    for entry in entries.flatten() {
        let mut newpath = entry.path();
        if newpath.is_dir() {
            newpath.push("");
        }
        if let Some(newpath) = newpath.to_str() {
            result.push(newpath.to_owned());
        }
    }

    result
}
