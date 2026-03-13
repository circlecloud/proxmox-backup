#![cfg_attr(docsrs, feature(doc_cfg, doc_auto_cfg))]

use std::mem::MaybeUninit;

use anyhow::Error;

// On Unix, include the full implementation
#[cfg(unix)]
mod unix_impl;
#[cfg(unix)]
pub use unix_impl::*;

// Re-export shared_mutex types (Unix-only internals, but types are always available)
#[cfg(unix)]
mod raw_shared_mutex;
#[cfg(unix)]
mod shared_mutex;
#[cfg(unix)]
pub use shared_mutex::*;

/// Data inside SharedMemory need to implement this trait
///
/// IMPORTANT: Please use #[repr(C)] for all types implementing this
pub trait Init: Sized {
    /// Make sure the data structure is initialized. This is called
    /// after mapping into shared memory. The caller makes sure that
    /// no other process run this at the same time.
    fn initialize(this: &mut MaybeUninit<Self>);

    /// Check if the data has the correct format
    fn check_type_magic(_this: &MaybeUninit<Self>) -> Result<(), Error> {
        Ok(())
    }
}

/// Helper to initialize nested data
///
/// # Safety
///
/// This calls `Init::initialize`, it is up to the user to ensure this is safe. The value should
/// not have been initialized at this point.
pub unsafe fn initialize_subtype<T: Init>(this: &mut T) {
    let data: &mut MaybeUninit<T> = unsafe { std::mem::transmute(this) };
    Init::initialize(data);
}

/// Helper to call 'check_type_magic' for nested data
///
/// # Safety
///
/// This calls `Init::check_type_magic`, it is up to the user to ensure this is safe.
pub unsafe fn check_subtype<T: Init>(this: &T) -> Result<(), Error> {
    let data: &MaybeUninit<T> = unsafe { std::mem::transmute(this) };
    Init::check_type_magic(data)
}

// Stub types for non-Unix platforms
#[cfg(not(unix))]
mod stubs {
    use std::marker::PhantomData;
    use anyhow::Error;

    /// Stub SharedMemory - not functional on non-Unix platforms
    pub struct SharedMemory<T> {
        _phantom: PhantomData<T>,
    }

    /// Stub SharedMutex - not functional on non-Unix platforms
    #[derive(Debug)]
    #[repr(C)]
    pub struct SharedMutex<T: ?Sized> {
        _phantom: PhantomData<T>,
    }

    unsafe impl<T: ?Sized + Send> Send for SharedMutex<T> {}
    unsafe impl<T: ?Sized + Send> Sync for SharedMutex<T> {}

    /// Stub SharedMutexGuard
    pub struct SharedMutexGuard<'a, T: ?Sized + 'a> {
        _phantom: PhantomData<&'a T>,
    }

    impl<T: ?Sized> std::ops::Deref for SharedMutexGuard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            unimplemented!("SharedMutexGuard not available on this platform")
        }
    }

    impl<T: ?Sized> std::ops::DerefMut for SharedMutexGuard<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            unimplemented!("SharedMutexGuard not available on this platform")
        }
    }

    pub const PROXMOX_SHARED_MUTEX_MAGIC_1_0: [u8; 8] = [124, 229, 154, 62, 248, 0, 154, 55];

    impl<T: super::Init> super::Init for SharedMutex<T> {
        fn initialize(_this: &mut std::mem::MaybeUninit<SharedMutex<T>>) {
            unimplemented!("SharedMutex not available on this platform")
        }

        fn check_type_magic(_this: &std::mem::MaybeUninit<Self>) -> Result<(), Error> {
            unimplemented!("SharedMutex not available on this platform")
        }
    }
}

#[cfg(not(unix))]
pub use stubs::*;
