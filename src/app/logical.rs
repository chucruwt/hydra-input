//! Mapa de estados lógicos por dispositivo e roteamento lógico.
//!
//! Espelho da camada de aplicação do estado físico
//! ([`DeviceStates`](crate::app::states::DeviceStates)): cada
//! [`DeviceId`](crate::core::device::DeviceId) tem seu próprio
//! [`LogicalState`](crate::core::logical::LogicalState) — não existe
//! estado global achatado (paridade com a decisão D1 da Fase 2).
//!
//! # Política de roteamento
//!
//! - Cada mudança é roteada para o estado do dispositivo informado; a
//!   mudança não carrega o `DeviceId` (decisão da Fase 3:
//!   [`ControlChange`](crate::core::control::ControlChange) é puro), logo
//!   o dispositivo é passado explicitamente por quem roteia (o
//!   [`Pipeline`](crate::app::pipeline::Pipeline)).
//! - Um dispositivo ainda não registrado recebe um estado neutro antes de
//!   aplicar (defensivo; documentado, não silencioso).
//! - A desconexão é tratada pelo
//!   [`Pipeline`](crate::app::pipeline::Pipeline): remove a entrada e
//!   reporta as liberações lógicas.

use std::collections::HashMap;

use crate::core::control::ControlChange;
use crate::core::device::DeviceId;
use crate::core::error::CoreError;
use crate::core::logical::{LogicalDiff, LogicalState};

/// Mapa `DeviceId → LogicalState` com roteamento de mudanças lógicas.
#[derive(Debug, Default)]
pub struct LogicalStates {
    states: HashMap<DeviceId, LogicalState>,
}

impl LogicalStates {
    /// Cria um registro vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Roteia `change` para o estado lógico do `device` e retorna o diff
    /// de transições reais.
    ///
    /// Erros: [`CoreError::InvalidLogicalAxisValue`] /
    /// [`CoreError::InvalidLogicalTriggerValue`] quando o valor está fora
    /// da faixa — rejeição explícita, estado inalterado. Um
    /// [`ControlChange`](crate::core::control::ControlChange) pré-validado
    /// (ver [`LogicalState::validate`](crate::core::logical::LogicalState::validate))
    /// nunca falha aqui — é essa garantia que o pipeline usa para a
    /// atomicidade transacional.
    pub fn route(
        &mut self,
        device: DeviceId,
        change: &ControlChange,
    ) -> Result<LogicalDiff, CoreError> {
        let state = self
            .states
            .entry(device)
            .or_insert_with(|| LogicalState::neutral(device));
        state.apply(change)
    }

    /// Estado lógico do dispositivo, se já registrado.
    pub fn get(&self, device: DeviceId) -> Option<&LogicalState> {
        self.states.get(&device)
    }

    /// Remove e retorna o estado lógico de `device` (sem aplicar nada).
    pub fn remove(&mut self, device: DeviceId) -> Option<LogicalState> {
        self.states.remove(&device)
    }

    /// Reseta o estado lógico de `device` ao neutro e retorna as
    /// liberações. Se o dispositivo não tem estado registrado, cria um
    /// neutro e retorna um diff vazio (comportamento idempotente).
    pub fn reset(&mut self, device: DeviceId) -> LogicalDiff {
        let state = self
            .states
            .entry(device)
            .or_insert_with(|| LogicalState::neutral(device));
        state.reset()
    }

    /// Quantidade de dispositivos rastreados.
    pub fn len(&self) -> usize {
        self.states.len()
    }

    /// Verdadeiro quando nenhum dispositivo é rastreado.
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }
}
