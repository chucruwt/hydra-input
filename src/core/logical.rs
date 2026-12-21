//! Estado lógico de um único dispositivo (Fase 4: *Logical State
//! Pipeline*).
//!
//! [`LogicalState`] é o **espelho lógico** do estado físico
//! ([`DeviceState`](crate::core::state::DeviceState)): rastrea o mesmo
//! dispositivo em vocabulário lógico ([`LogicalButton`](crate::core::control::LogicalButton),
//! [`LogicalAxis`](crate::core::control::LogicalAxis),
//! [`LogicalTrigger`](crate::core::control::LogicalTrigger)) e é
//! **independente** do `DeviceState` (decisão B1 da Fase 4). Nenhum estado
//! é derivado do outro: cada ramo é reduzido a partir do mesmo
//! [`InputEvent`](crate::core::event::InputEvent) (ver
//! [`Pipeline`](crate::app::pipeline::Pipeline)).
//!
//! # Garantias
//!
//! - **Transições reais**: um [`ControlChange`](crate::core::control::ControlChange)
//!   redundante (mesmo estado) produz um
//!   [`LogicalDiff`](LogicalDiff) com
//!   [`is_empty`](LogicalDiff::is_empty) == `true` e não toca o estado —
//!   a mesma disciplina da Fase 2.
//! - **Atomicidade de unidade**: a validação acontece **antes** de
//!   qualquer mutação; uma mudança inválida deixa o estado integralmente
//!   inalterado. [`validate`](LogicalState::validate) e
//!   [`apply`](LogicalState::apply) compartilham **exatamente a mesma**
//!   regra de validação (pré-validação do pipeline, sem divergência).
//! - **Faixas**: eixos em `[-1.0, 1.0]`, gatilhos em `[0.0, 1.0]`; `NaN`,
//!   infinito e valores fora da faixa são rejeitados com
//!   [`CoreError::InvalidLogicalAxisValue`](crate::core::error::CoreError::InvalidLogicalAxisValue) /
//!   [`CoreError::InvalidLogicalTriggerValue`](crate::core::error::CoreError::InvalidLogicalTriggerValue)
//!   (variantes lógicas; as variantes físicas da Fase 2 não são tocadas).
//! - **Comparação de `f32`**: exata, sem epsilon, reutilizando
//!   [`same_value`](crate::core::state::same_value) da Fase 2 (`-0.0` ≡
//!   `0.0`).
//! - **Determinismo**: containers ordenados (`BTreeSet`/`BTreeMap`); a
//!   mesma sequência de mudanças produz sempre o mesmo estado e os
//!   mesmos diffs.
//! - **Sem `unsafe`, sem I/O, sem plataforma.**

use std::collections::{BTreeMap, BTreeSet};

use crate::core::control::{ControlChange, LogicalAxis, LogicalButton, LogicalTrigger};
use crate::core::device::DeviceId;
use crate::core::error::CoreError;
use crate::core::state::same_value;

/// Diferença entre dois estados lógicos consecutivos de um dispositivo.
///
/// Contém apenas as mudanças **reais** (transições): uma mudança que não
/// altera nada produz um diff com
/// [`is_empty`](LogicalDiff::is_empty) == `true`. A ordenação é
/// determinística (derivada dos containers ordenados do estado).
///
/// Não deriva `Eq`: contém `f32` (valores de eixo/gatilho). A comparação
/// é numérica exata (`PartialEq`), coerente com a Fase 2.
#[derive(Clone, Debug, PartialEq)]
pub struct LogicalDiff {
    /// Dispositivo a que o diff se refere.
    pub device: DeviceId,
    /// Botões lógicos recém-pressionados.
    pub pressed: Vec<LogicalButton>,
    /// Botões lógicos recém-liberados.
    pub released: Vec<LogicalButton>,
    /// Eixos lógicos que mudaram, com o novo valor (já transformado).
    pub axes: Vec<(LogicalAxis, f32)>,
    /// Gatilhos lógicos que mudaram, com o novo valor (já transformado).
    pub triggers: Vec<(LogicalTrigger, f32)>,
}

impl LogicalDiff {
    /// Diff sem nenhuma mudança (apenas o dispositivo).
    pub fn empty(device: DeviceId) -> Self {
        Self {
            device,
            pressed: Vec::new(),
            released: Vec::new(),
            axes: Vec::new(),
            triggers: Vec::new(),
        }
    }

    /// Verdadeiro quando o diff não contém nenhuma mudança real.
    pub fn is_empty(&self) -> bool {
        self.pressed.is_empty()
            && self.released.is_empty()
            && self.axes.is_empty()
            && self.triggers.is_empty()
    }
}

/// Estado lógico consolidado de um único dispositivo.
///
/// Independente do [`DeviceState`](crate::core::state::DeviceState) físico
/// (decisão B1): vocabulário próprio, containers próprios, mas a **mesma
/// disciplina** de transição real, validação pré-mutação e comparação
/// numérica exata. Associado explicitamente ao seu [`DeviceId`]: o
/// roteamento por dispositivo vive na camada de aplicação (ver
/// [`LogicalStates`](crate::app::logical::LogicalStates)).
#[derive(Clone, Debug, PartialEq)]
pub struct LogicalState {
    device: DeviceId,
    buttons: BTreeSet<LogicalButton>,
    axes: BTreeMap<LogicalAxis, f32>,
    triggers: BTreeMap<LogicalTrigger, f32>,
}

impl LogicalState {
    /// Estado neutro de `device`: nenhum botão pressionado, eixos e
    /// gatilhos ausentes. É o ponto de partida de qualquer dispositivo e
    /// o resultado de qualquer reset.
    pub fn neutral(device: DeviceId) -> Self {
        Self {
            device,
            buttons: BTreeSet::new(),
            axes: BTreeMap::new(),
            triggers: BTreeMap::new(),
        }
    }

    /// Dispositivo dono deste estado.
    pub fn device(&self) -> DeviceId {
        self.device
    }

    /// Se `button` está pressionado no momento.
    pub fn is_pressed(&self, button: LogicalButton) -> bool {
        self.buttons.contains(&button)
    }

    /// Valor atual do eixo lógico `axis`, se presente.
    pub fn axis(&self, axis: LogicalAxis) -> Option<f32> {
        self.axes.get(&axis).copied()
    }

    /// Valor atual do gatilho lógico `trigger`, se presente.
    pub fn trigger(&self, trigger: LogicalTrigger) -> Option<f32> {
        self.triggers.get(&trigger).copied()
    }

    /// Pré-validação **pura** de uma mudança lógica (não muta nada).
    ///
    /// É a base da atomicidade transacional do pipeline: o pipeline
    /// valida antes de mutar qualquer ramo (ver
    /// [`Pipeline::process`](crate::app::pipeline::Pipeline::process)).
    /// [`apply`](Self::apply) chama exatamente esta função — a regra é
    /// uma só, sem duplicação: o que `validate` aceita é o que `apply`
    /// aplica; o que `validate` rejeita, `apply` também rejeita sem
    /// mutar.
    pub fn validate(device: DeviceId, change: &ControlChange) -> Result<(), CoreError> {
        match change {
            ControlChange::Button { .. } => Ok(()), // botão não tem valor
            ControlChange::Axis { logical, value } => {
                if value.is_finite() && (-1.0..=1.0).contains(value) {
                    Ok(())
                } else {
                    Err(CoreError::InvalidLogicalAxisValue {
                        device,
                        axis: *logical,
                        value: *value,
                    })
                }
            }
            ControlChange::Trigger { logical, value } => {
                if value.is_finite() && (0.0..=1.0).contains(value) {
                    Ok(())
                } else {
                    Err(CoreError::InvalidLogicalTriggerValue {
                        device,
                        trigger: *logical,
                        value: *value,
                    })
                }
            }
        }
    }

    /// Aplica uma mudança lógica, reportando um
    /// [`LogicalDiff`](LogicalDiff) apenas com as transições **reais**.
    ///
    /// Valida **antes** de qualquer mutação (via
    /// [`validate`](Self::validate), com `device` deste estado): uma
    /// mudança inválida deixa o estado integralmente inalterado e retorna
    /// [`CoreError::InvalidLogicalAxisValue`](crate::core::error::CoreError::InvalidLogicalAxisValue)
    /// / [`CoreError::InvalidLogicalTriggerValue`](crate::core::error::CoreError::InvalidLogicalTriggerValue).
    ///
    /// Eventos redundantes (mesmo estado) produzem diff vazio e não
    /// tocam o estado — idempotência idêntica à da Fase 2.
    pub fn apply(&mut self, change: &ControlChange) -> Result<LogicalDiff, CoreError> {
        Self::validate(self.device, change)?;
        let mut diff = LogicalDiff::empty(self.device);
        match change {
            ControlChange::Button { logical, pressed } => {
                if *pressed {
                    if self.buttons.insert(*logical) {
                        diff.pressed.push(*logical);
                    }
                } else if self.buttons.remove(logical) {
                    diff.released.push(*logical);
                }
            }
            ControlChange::Axis { logical, value } => {
                if !self
                    .axes
                    .get(logical)
                    .is_some_and(|old| same_value(*old, *value))
                {
                    self.axes.insert(*logical, *value);
                    diff.axes.push((*logical, *value));
                }
            }
            ControlChange::Trigger { logical, value } => {
                if !self
                    .triggers
                    .get(logical)
                    .is_some_and(|old| same_value(*old, *value))
                {
                    self.triggers.insert(*logical, *value);
                    diff.triggers.push((*logical, *value));
                }
            }
        }
        Ok(diff)
    }

    /// Reset completo para o estado neutro, reportando as **liberações**.
    ///
    /// Política (paridade com a desconexão da Fase 2):
    ///
    /// - botões pressionados viram `released` em `LogicalDiff`, em ordem
    ///   determinística (ordem do `BTreeSet`);
    /// - eixos e gatilhos são **removidos silenciosamente** (não geram
    ///   notificação de liberação — paridade com
    ///   [`StateDiff`](crate::core::state::StateDiff));
    /// - **não falha** e é **idêmpotente**: sobre um estado neutro,
    ///   produz um diff vazio.
    pub fn reset(&mut self) -> LogicalDiff {
        let released: Vec<LogicalButton> = std::mem::take(&mut self.buttons).into_iter().collect();
        self.axes.clear();
        self.triggers.clear();
        LogicalDiff {
            device: self.device,
            pressed: Vec::new(),
            released,
            axes: Vec::new(),
            triggers: Vec::new(),
        }
    }
}
