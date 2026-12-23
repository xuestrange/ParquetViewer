//! Return unused Rust heap pages promptly when large Arrow buffers are dropped.

#[cfg(target_os = "macos")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub(crate) fn configure() {
    #[cfg(target_os = "macos")]
    // Purge unused pages immediately when releasing large Arrow buffers.
    mimalloc::option_set(mimalloc::sys::mi_option_purge_delay, 0);
}
