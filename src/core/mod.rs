#![forbid(unsafe_code)]
//! Núcleo puro: tipos e regras que não dependem de I/O nem de plataforma.
//!
//! Este módulo não deve referenciar crates de backend de plataforma
//! (leitura ou emulação); a regra é verificada pelo CI
//! (ver `.github/workflows/ci.yml`).

pub mod control;
pub mod device;
pub mod error;
pub mod event;
pub mod input;
pub mod logical;
pub mod mapping;
pub mod profile;
pub mod state;
