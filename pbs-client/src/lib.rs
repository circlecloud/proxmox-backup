//! Client side interface to the proxmox backup server
//!
//! This library implements the client side to access the backups
//! server using https.

#[cfg(unix)]
pub mod catalog_shell;
#[cfg(unix)]
pub mod pxar;
#[cfg(windows)]
pub mod pxar_windows;
/// Re-export so callers can use `pbs_client::pxar::*` on all platforms.
#[cfg(windows)]
pub use pxar_windows as pxar;
pub mod tools;
#[cfg(windows)]
pub mod vss;

mod merge_known_chunks;
pub mod pipe_to_stream;

mod http_client;
pub use http_client::*;

#[cfg(unix)]
mod vsock_client;
#[cfg(unix)]
pub use vsock_client::*;

mod task_log;
pub use task_log::*;

mod backup_reader;
pub use backup_reader::*;

mod backup_writer;
pub use backup_writer::*;

mod remote_chunk_reader;
pub use remote_chunk_reader::*;

#[cfg(unix)]
mod pxar_backup_stream;
#[cfg(unix)]
pub use pxar_backup_stream::*;

#[cfg(windows)]
mod pxar_backup_stream_windows;
#[cfg(windows)]
pub use pxar_backup_stream_windows::*;

mod backup_repo;
pub use backup_repo::*;

mod backup_specification;
pub use backup_specification::*;

mod chunk_stream;
pub use chunk_stream::{ChunkStream, FixedChunkStream};

pub const PROXMOX_BACKUP_TCP_KEEPALIVE_TIME: u32 = 120;
