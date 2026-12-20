//! Adaptadores de plataforma.
//!
//! Apenas [`null`] é implementado na Fase 0. Os módulos [`sdl`] e
//! [`linux`] são stubs gateados por feature/plataforma: a leitura real
//! chega na Fase 1 e a emulação real (uinput) em fase posterior.

pub mod null;

#[cfg(feature = "sdl")]
pub mod sdl;

#[cfg(all(feature = "linux", target_os = "linux"))]
pub mod linux;
