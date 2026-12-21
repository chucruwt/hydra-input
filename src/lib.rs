//! Hydra Input — gerenciamento de controles para jogos.
//!
//! Fase 4 (pipeline de estado lógico): tipos do núcleo, contratos
//! independentes de plataforma (ports), backend de leitura real via SDL3
//! (feature `sdl`), backend no-op, CLI de inspeção, o **redutor de
//! estado** (`DeviceState` → `StateDiff`), a **abstração lógica de
//! controles** (`LogicalButton`/`LogicalAxis`/`LogicalTrigger`,
//! `ControlLayout`, `translate`) e o **pipeline** que alimenta o ramo
//! físico e o ramo lógico a partir do mesmo `InputEvent`
//! ([`Pipeline`](crate::app::pipeline::Pipeline)). Emulação real,
//! remapeamento completo e integração com o Hydra Launcher chegam em
//! fases posteriores.
//!
//! Organização dos módulos:
//! - [`core`]: tipos puros, sem I/O e sem dependência de plataforma.
//! - [`ports`]: contratos (traits) que ligam o núcleo ao mundo externo.
//! - [`backends`]: adaptadores de plataforma (`null`, `sdl`, `linux`).
//! - [`app`]: orquestração de nível de aplicação (montagem de backends,
//!   associação `DeviceId` ↔ `VirtualHandle`, estados físico e lógico e o
//!   pipeline que os coordena).
//! - [`cli`]: interface de linha de comando.

pub mod app;
pub mod backends;
pub mod cli;
pub mod core;
pub mod ports;
