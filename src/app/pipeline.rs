//! Pipeline de processamento de eventos: físico + lógico (Fase 4).
//!
//! Coordena os três registros por dispositivo — [`DeviceStates`]
//! (estado físico, Fase 2), [`LogicalStates`] (estado lógico, Fase 4) e
//! [`LayoutRegistry`] (layouts por dispositivo) — e alimenta **os dois
//! ramos a partir do mesmo [`InputEvent`]**, sem converter
//! [`StateDiff`](crate::core::state::StateDiff) em
//! [`ControlChange`](crate::core::control::ControlChange) (não há
//! caminho `StateDiff → ControlChange`: o mesmo evento é traduzido
//! independentemente para o ramo lógico).
//!
//! # Atomicidade transacional (requisito crítico)
//!
//! Para eventos de **entrada**, a ordem é exatamente:
//!
//! 1. consultar o layout do dispositivo;
//! 2. executar [`translate`] (operação **pura**);
//! 3. se há [`ControlChange`], executar
//!    [`LogicalState::validate`] (operação **pura**, antes de qualquer
//!    mutação);
//! 4. executar [`DeviceStates::route`] (ramo físico);
//! 5. se há [`ControlChange`], executar [`LogicalStates::route`] (ramo
//!    lógico);
//! 6. retornar o [`PipelineDiff`].
//!
//! A garantia de que **nenhum ramo fica parcialmente atualizado** depende
//! de:
//!
//! - [`DeviceState::apply`](crate::core::state::DeviceState::apply)
//!   validar antes de mutar (e [`Snapshot`](crate::core::event::InputEvent::Snapshot)
//!   validar todos os valores antes de substituir);
//! - [`LogicalState::validate`](crate::core::logical::LogicalState::validate)
//!   e [`LogicalState::apply`](crate::core::logical::LogicalState::apply)
//!   compartilharem **exatamente a mesma** regra de validação;
//! - nenhuma operação entre a pré-validação (passo 3) e o commit (passo 5)
//!   modificar o [`ControlChange`] — ele é imutável durante o processo.
//!
//! Como a pré-validação (passo 3) acontece **antes** de qualquer mutação
//! física, e `validate ⇒ apply` é garantido (mesma regra), o commit
//! lógico (passo 5) nunca falha após o físico ter sido mutado. Não há
//! cópias nem rollback por evento.
//!
//! A atomicidade refere-se a erros recuperáveis (`Result`), não a panics.

use crate::app::layouts::LayoutRegistry;
use crate::app::logical::LogicalStates;
use crate::app::states::DeviceStates;
use crate::core::control::{translate, ControlLayout};
use crate::core::device::DeviceId;
use crate::core::error::CoreError;
use crate::core::event::InputEvent;
use crate::core::logical::{LogicalDiff, LogicalState};
use crate::core::state::{DeviceState, StateDiff};

/// Resultado de processar um evento: os diffs dos dois ramos.
///
/// `physical` é o diff do estado físico (Fase 2); `logical` é o diff do
/// estado lógico (Fase 4). Ambos contêm apenas transições reais. Quando o
/// dispositivo não tem layout (ou o evento não tem binding), `logical` é
/// um diff vazio — o ramo físico é processado normalmente (no-op lógico).
#[derive(Clone, Debug, PartialEq)]
pub struct PipelineDiff {
    /// Diff do estado físico (`DeviceState`).
    pub physical: StateDiff,
    /// Diff do estado lógico (`LogicalState`).
    pub logical: LogicalDiff,
}

/// Pipeline de uma sessão: estados físico e lógico por dispositivo +
/// registro de layouts.
///
/// Orquestra [`DeviceStates`], [`LogicalStates`] e [`LayoutRegistry`],
/// mantendo os três alinhados por [`DeviceId`]. Não conhece backend
/// nenhum: a associação de layout é explícita (via [`set_layout`] ou
/// [`layouts_mut`]).
#[derive(Debug, Default)]
pub struct Pipeline {
    physical: DeviceStates,
    logical: LogicalStates,
    layouts: LayoutRegistry,
}

impl Pipeline {
    /// Cria um pipeline vazio (nenhum dispositivo, nenhum layout).
    pub fn new() -> Self {
        Self::default()
    }

    /// Registro de layouts (para associação explícita fora de
    /// [`set_layout`](Self::set_layout)).
    pub fn layouts_mut(&mut self) -> &mut LayoutRegistry {
        &mut self.layouts
    }

    /// Estado físico do dispositivo, se registrado.
    pub fn physical(&self, device: DeviceId) -> Option<&DeviceState> {
        self.physical.get(device)
    }

    /// Estado lógico do dispositivo, se registrado.
    pub fn logical(&self, device: DeviceId) -> Option<&LogicalState> {
        self.logical.get(device)
    }

    /// Processa `event` nos dois ramos, com atomicidade transacional.
    ///
    /// Erros: propaga [`CoreError`] de qualquer ramo que rejeitar o
    /// evento. Graças à ordem (pré-validação lógica antes de qualquer
    /// mutação), se algum ramo rejeitar, **nenhum** dos dois estados é
    /// parcialmente atualizado.
    pub fn process(&mut self, event: &InputEvent) -> Result<PipelineDiff, CoreError> {
        let device = event.device();

        // Passos 1–2: tradução pura (apenas eventos de entrada; os de
        // ciclo de vida não produzem ControlChange). A ausência de layout
        // ou de binding resulta em `None` (no-op lógico).
        let change = match event {
            InputEvent::Button { .. } | InputEvent::Axis { .. } | InputEvent::Trigger { .. } => {
                self.layouts
                    .get(device)
                    .and_then(|layout| translate(event, layout))
            }
            InputEvent::Connected { .. }
            | InputEvent::Disconnected { .. }
            | InputEvent::Lost { .. }
            | InputEvent::Snapshot { .. } => None,
        };

        // Passo 3: pré-validação lógica (pura), ANTES de qualquer mutação.
        // Se falhar, retornamos aqui — nenhum estado foi tocado.
        if let Some(change) = &change {
            LogicalState::validate(device, change)?;
        }

        // Passo 4: ramo físico. DeviceState::apply valida antes de mutar,
        // então uma rejeição aqui deixa o estado físico intacto (e o
        // lógico nunca foi tocado).
        let physical = self.physical.route(event)?;

        // Passo 5 / ciclo de vida.
        let logical = match change {
            // Commit lógico: validate ⇒ apply é garantido (mesma regra e o
            // ControlChange não muda entre os passos 3 e 5), logo esta
            // chamada não falha após o físico ter sido mutado.
            Some(change) => self.logical.route(device, &change)?,
            None => self.lifecycle_logical_diff(event, device),
        };

        // Passo 6.
        Ok(PipelineDiff { physical, logical })
    }

    /// Troca o layout de `device` e reseta o estado lógico, retornando as
    /// liberações geradas.
    ///
    /// Registra o novo layout, reseta o estado lógico (criando um neutro
    /// se não havia estado prévio — diff vazio nesse caso) e **não toca
    /// no estado físico**. O reset evita "botões presos" quando o novo
    /// layout não tem binding para um botão que estava pressionado no
    /// layout anterior.
    pub fn set_layout(&mut self, device: DeviceId, layout: ControlLayout) -> LogicalDiff {
        self.layouts.set(device, layout);
        self.logical.reset(device)
    }

    /// Diff lógico para eventos de ciclo de vida (ramo lógico).
    ///
    /// - [`Connected`](InputEvent::Connected): reseta o estado lógico ao
    ///   neutro e reporta as liberações. **Não** associa layout
    ///   automaticamente — quem conhece o backend o faz explicitamente.
    /// - [`Disconnected`](InputEvent::Disconnected) /
    ///   [`Lost`](InputEvent::Lost): remove o layout e o estado lógico,
    ///   reportando as liberações lógicas necessárias.
    /// - [`Snapshot`](InputEvent::Snapshot): não reconstrói o estado
    ///   lógico (limitação documentada; ressincronização lógica é fase
    ///   futura) — diff vazio.
    fn lifecycle_logical_diff(&mut self, event: &InputEvent, device: DeviceId) -> LogicalDiff {
        match event {
            InputEvent::Connected { .. } => self.logical.reset(device),
            InputEvent::Disconnected { .. } | InputEvent::Lost { .. } => {
                self.layouts.remove(device);
                match self.logical.remove(device) {
                    // `reset` sobre o estado removido devolve as
                    // liberações; o estado é descartado em seguida.
                    Some(mut state) => state.reset(),
                    None => LogicalDiff::empty(device),
                }
            }
            InputEvent::Snapshot { .. } => LogicalDiff::empty(device),
            // Eventos de entrada sem ControlChange (sem layout/binding):
            // no-op lógico — o ramo físico já foi processado.
            InputEvent::Button { .. } | InputEvent::Axis { .. } | InputEvent::Trigger { .. } => {
                LogicalDiff::empty(device)
            }
        }
    }
}
