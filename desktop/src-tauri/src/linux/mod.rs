//! Linux-only code for LAAB.
//!
//! This folder holds the parts of the app that run only on Linux.
//! The module is compiled only when `target_os = "linux"`.

pub mod chrome;
pub mod config;
pub mod dialog;
pub mod instance;
pub mod liff;
pub mod keyring;
pub mod notify;
pub mod heic;
pub mod image_probe;
pub mod ffmpeg;
pub mod scan;
pub mod launch;
pub mod locale;
