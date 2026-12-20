#![forbid(unsafe_code)]
//! Contratos (traits) que ligam o núcleo puro ao mundo externo.
//!
//! As implementações concretas vivem em
//! [`backends`](crate::backends); o núcleo só conhece estas traits.
//! Assim como o núcleo, este módulo não deve referenciar crates de
//! backend (regra verificada pelo CI).

pub mod clock;
pub mod sink;
pub mod source;
pub mod store;
