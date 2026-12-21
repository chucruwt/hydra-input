//! Orquestração de nível de aplicação.
//!
//! Este módulo contém:
//! - [`config`]: montagem dos backends (`build_source` seleciona o
//!   backend de leitura conforme as features);
//! - [`registry`]: associação explícita entre dispositivos físicos
//!   (`DeviceId`) e seus pares virtuais (`VirtualHandle`), com a
//!   política de limpeza pós-desconexão.
//! - [`states`]: mapa `DeviceId → DeviceState` com roteamento de
//!   eventos para o redutor do núcleo (Fase 2).
//! - [`logical`]: mapa `DeviceId → LogicalState` com roteamento das
//!   mudanças lógicas (Fase 4).
//! - [`layouts`]: registro explícito `DeviceId → ControlLayout` (Fase 4).
//! - [`pipeline`]: coordenação dos dois ramos (físico + lógico) a partir
//!   do mesmo `InputEvent`, com atomicidade transacional (Fase 4).
//!
//! O loop principal de eventos chega em fase posterior.

pub mod config;
pub mod layouts;
pub mod logical;
pub mod pipeline;
pub mod registry;
pub mod states;
