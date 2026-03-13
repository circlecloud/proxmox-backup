#![cfg_attr(docsrs, feature(doc_cfg, doc_auto_cfg))]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(unix)]
use std::os::fd::OwnedFd;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::sync::LazyLock;

#[cfg(unix)]
pub mod boot_mode;
#[cfg(unix)]
pub mod command;
#[cfg(all(unix, feature = "crypt"))]
pub mod crypt;
pub mod error;
#[cfg(unix)]
pub mod fd;
#[cfg(unix)]
pub mod fs;
#[cfg(unix)]
pub mod linux;
#[cfg(all(unix, feature = "logrotate"))]
pub mod logrotate;
pub mod macros;
#[cfg(unix)]
pub mod mmap;
#[cfg(unix)]
pub mod process_locker;
#[cfg(unix)]
pub mod systemd;

/// Returns the hosts node name (UTS node name)
#[cfg(unix)]
pub fn nodename() -> &'static str {
    static NODENAME: LazyLock<String> = LazyLock::new(|| {
        std::str::from_utf8(
            nix::sys::utsname::uname()
                .expect("failed to get nodename")
                .nodename()
                .as_bytes(),
        )
        .expect("non utf-8 nodename not supported")
        .split('.')
        .next()
        .unwrap()
        .to_owned()
    });

    &NODENAME
}

/// Returns the hostname on Windows (via COMPUTERNAME env var)
#[cfg(not(unix))]
pub fn nodename() -> &'static str {
    static NODENAME: LazyLock<String> = LazyLock::new(|| {
        std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "localhost".to_string())
    });
    &NODENAME
}

/// Wrapper for `nix::unistd::pipe2` defaulting to `O_CLOEXEC`.
#[cfg(unix)]
pub fn pipe() -> Result<(OwnedFd, OwnedFd), nix::Error> {
    nix::unistd::pipe2(nix::fcntl::OFlag::O_CLOEXEC)
}
