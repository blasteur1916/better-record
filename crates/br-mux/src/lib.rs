//! Pure Rust fragmented MP4 writer and reader. Fragments are flushed
//! incrementally so that a recording survives a crash.

#![forbid(unsafe_code)]
