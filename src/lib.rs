//! Hydra Input — gerenciamento de controles para jogos.
//!
//! Fase 1 (leitura via SDL3): tipos do núcleo, contratos independentes
//! de plataforma (ports), backend de leitura real via SDL3 (feature
//! `sdl`), backend no-op e CLI de inspeção. Emulação real, remapeamento
//! e redução de eventos chegam em fases posteriores.
//!
//! Organização dos módulos:
//! - [`core`]: tipos puros, sem I/O e sem dependência de plataforma.
//! - [`ports`]: contratos (traits) que ligam o núcleo ao mundo externo.
//! - [`backends`]: adaptadores de plataforma (`null`, `sdl`, `linux`).
//! - [`app`]: orquestração de nível de aplicação (montagem de backends,
//!   associação `DeviceId` ↔ `VirtualHandle`).
//! - [`cli`]: interface de linha de comando.

pub mod app;
pub mod backends;
pub mod cli;
pub mod core;
pub mod ports;
