//! Mapa de estados por dispositivo e roteamento de eventos.
//!
//! Decide (Fase 2, D1): o mapa `DeviceId → DeviceState` vive **aqui**,
//! na camada de aplicação; o núcleo (`core::state`) contém apenas o
//! redutor puro, sem I/O e sem agregados.
//!
//! # Política de roteamento
//!
//! - Cada evento é roteado pelo seu [`DeviceId`]; o redutor rejeita
//!   eventos de outro dispositivo ([`CoreError::DeviceMismatch`]).
//! - `Connected` garante a entrada (estado neutro) e o redutor a
//!   reseta — reconexão nunca herda estado preso.
//! - `Disconnected`/`Lost`: o redutor limpa completamente o estado e
//!   reporta as liberações; a entrada é então **removida** do mapa
//!   (limpeza total pós-desconexão). A limpeza do par virtual
//!   correspondente é decisão de [`registry`](crate::app::registry).
//! - Outros eventos para um dispositivo ainda não registrado criam um
//!   estado neutro antes de aplicar (defensivo; documentado, não
//!   silencioso — o diff resultante é o do próprio evento).
//!
//! O loop principal de eventos chega em fase posterior.

use std::collections::HashMap;

use crate::core::device::DeviceId;
use crate::core::error::CoreError;
use crate::core::event::InputEvent;
use crate::core::state::{DeviceState, StateDiff};

/// Mapa `DeviceId → DeviceState` com roteamento de eventos.
#[derive(Debug, Default)]
pub struct DeviceStates {
    states: HashMap<DeviceId, DeviceState>,
}

impl DeviceStates {
    /// Cria um registro vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Roteia `event` para o estado do dispositivo de origem e retorna o
    /// diff resultante.
    ///
    /// Erros: [`CoreError::DeviceMismatch`] quando o estado existente
    /// pertence a outro dispositivo (não deve ocorrer com roteamento
    /// correto — indica bug de programação).
    pub fn route(&mut self, event: &InputEvent) -> Result<StateDiff, CoreError> {
        let device = event.device();
        match event {
            InputEvent::Disconnected { .. } | InputEvent::Lost { .. } => {
                let state = self.entry(device);
                let diff = state.apply(event)?;
                // Limpeza total: remove a entrada após o reset.
                self.states.remove(&device);
                Ok(diff)
            }
            _ => {
                let state = self.entry(device);
                state.apply(event)
            }
        }
    }

    /// Estado do dispositivo, se já registrado.
    pub fn get(&self, device: DeviceId) -> Option<&DeviceState> {
        self.states.get(&device)
    }

    /// Remove a entrada de `device` (sem aplicar eventos).
    pub fn remove(&mut self, device: DeviceId) -> Option<DeviceState> {
        self.states.remove(&device)
    }

    /// Quantidade de dispositivos rastreados.
    pub fn len(&self) -> usize {
        self.states.len()
    }

    /// Verdadeiro quando nenhum dispositivo é rastreado.
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    /// Obtém (criando neutro se necessário) o estado de `device`.
    fn entry(&mut self, device: DeviceId) -> &mut DeviceState {
        self.states
            .entry(device)
            .or_insert_with(|| DeviceState::neutral(device))
    }
}
