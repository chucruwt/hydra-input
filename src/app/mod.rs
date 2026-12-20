//! Orquestração de nível de aplicação.
//!
//! Este módulo contém:
//! - [`config`]: montagem dos backends (`build_source` seleciona o
//!   backend de leitura conforme as features);
//! - [`registry`]: associação explícita entre dispositivos físicos
//!   (`DeviceId`) e seus pares virtuais (`VirtualHandle`), com a
//!   política de limpeza pós-desconexão.
//!
//! O loop principal de eventos chega em fase posterior.

pub mod config;
pub mod registry;
