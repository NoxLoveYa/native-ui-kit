//! User theme folder: discovery, size caps, persisted selection. Placeholder: WP2 fills this module.
//!
//! The hooks in `theme/mod.rs` (`hook_user_dir`, `hook_initial_scan`, `hook_read_persisted`,
//! `hook_write_persisted`, `hook_rescan`) call into it. `super::SCHEMA_JSON` is the text to copy into the
//! user folder as `schema.json`.
