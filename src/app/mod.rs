//! Orquestração de nível de aplicação.
//!
//! Na Fase 0 este módulo contém:
//! - [`config`]: montagem dos backends disponíveis;
//! - [`registry`]: associação explícita entre dispositivos físicos
//!   (`DeviceId`) e seus pares virtuais (`VirtualHandle`), com a
//!   política de limpeza pós-desconexão.
//!
//! O loop principal de eventos chega em fase posterior.

pub mod config;
pub mod registry;
