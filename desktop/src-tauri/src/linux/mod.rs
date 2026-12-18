//! Linux-only code for LAAB.
//!
//! This folder holds the parts of the app that run only on Linux.
//! The module is compiled only when `target_os = "linux"`. It has one
//! submodule: `config`, which reads the LAAB config file.

pub mod config;
pub mod dialog;
pub mod instance;
pub mod keyring;
