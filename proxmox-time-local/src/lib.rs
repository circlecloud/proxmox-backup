#![allow(clippy::manual_range_contains)]

//! Time utilities - Windows-compatible subset.

pub(crate) mod parse_helpers;
pub(crate) mod date_time_value;

#[cfg(unix)]
mod tm_editor;
#[cfg(unix)]
pub use tm_editor::*;

mod calendar_event;
pub use calendar_event::*;

mod time_span;
pub use time_span::*;

mod week_days;
pub use week_days::*;

mod daily_duration;
pub use daily_duration::*;

#[cfg(unix)]
mod posix;
#[cfg(unix)]
pub use posix::*;

#[cfg(target_arch = "wasm32")]
mod wasm;
#[cfg(target_arch = "wasm32")]
pub use wasm::*;

#[cfg(all(not(unix), not(target_arch = "wasm32")))]
mod windows_time;
#[cfg(all(not(unix), not(target_arch = "wasm32")))]
pub use windows_time::*;

#[cfg(test)]
mod test;
