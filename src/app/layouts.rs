//! Associação explícita `DeviceId → ControlLayout`.
//!
//! Cada dispositivo físico tem, no máximo, um layout de controles
//! associado. A associação é **explícita**: quem conhece o backend (ou a
//! CLI, quando o backend é conhecido) chama [`set`](LayoutRegistry::set).
//! Não existe fallback implícito por
//! [`DeviceKind`](crate::core::device::DeviceKind) (decisão da Fase 4,
//! ADR 0008): um dispositivo sem layout registrado produz apenas o ramo
//! físico (no-op lógico), nunca um chute.
//!
//! O registro é um **ponto de extensão** para os futuros layouts
//! personalizados e perfis por jogo (Fases 5+): nada aqui lê arquivos ou
//! conhece TOML. Tipos puramente de core — nenhuma dependência de
//! plataforma.

use std::collections::HashMap;

use crate::core::control::ControlLayout;
use crate::core::device::DeviceId;

/// Registro de layouts por dispositivo físico.
#[derive(Debug, Default)]
pub struct LayoutRegistry {
    layouts: HashMap<DeviceId, ControlLayout>,
}

impl LayoutRegistry {
    /// Cria um registro vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Associa `device` a `layout`, substituindo qualquer associação
    /// anterior. A troca de layout em si não reseta estado: o reset (e as
    /// liberações resultantes) é responsabilidade do
    /// [`Pipeline`](crate::app::pipeline::Pipeline).
    pub fn set(&mut self, device: DeviceId, layout: ControlLayout) {
        self.layouts.insert(device, layout);
    }

    /// Layout associado a `device`, se houver.
    pub fn get(&self, device: DeviceId) -> Option<&ControlLayout> {
        self.layouts.get(&device)
    }

    /// Remove a associação de `device` (chamada na desconexão). Retorna o
    /// layout removido, se existia.
    pub fn remove(&mut self, device: DeviceId) -> Option<ControlLayout> {
        self.layouts.remove(&device)
    }

    /// Quantidade de associações atuais.
    pub fn len(&self) -> usize {
        self.layouts.len()
    }

    /// Verdadeiro quando não há associações.
    pub fn is_empty(&self) -> bool {
        self.layouts.is_empty()
    }
}
