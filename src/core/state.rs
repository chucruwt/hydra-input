//! Estado consolidado de um único dispositivo e a redução de eventos.
//!
//! O estado é sempre rastreado **por dispositivo** (o mapa
//! `DeviceId → DeviceState` vive na camada [`app`](crate::app)): não
//! existe estado global achatado. [`DeviceState::apply`] reduz um
//! [`InputEvent`] em um [`StateDiff`] contendo apenas as mudanças
//! reais.
//!
//! # Garantias
//!
//! - **Identidade estrita**: um evento de outro dispositivo é rejeitado
//!   com [`CoreError::DeviceMismatch`], nunca descartado em silêncio.
//! - **Atomicidade**: cada evento é validado por completo *antes* de
//!   modificar o estado; um evento inválido deixa o estado integralmente
//!   inalterado.
//! - **Determinismo**: os containers são ordenados (`BTreeSet`/
//!   `BTreeMap`); a mesma sequência de eventos produz sempre o mesmo
//!   estado e os mesmos diffs.
//! - **Faixas**: eixos em `[-1.0, 1.0]`, gatilhos em `[0.0, 1.0]`;
//!   `NaN`, infinito e valores fora da faixa são rejeitados (sem clamp
//!   silencioso). `-0.0` e `0.0` são equivalentes.

use std::collections::{BTreeMap, BTreeSet};

use crate::core::device::DeviceId;
use crate::core::error::CoreError;
use crate::core::event::{InputEvent, Timestamp};
use crate::core::input::{AxisId, ButtonId, TriggerId};

/// Transição de ciclo de vida de um dispositivo, reportada via
/// [`StateDiff`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    /// Dispositivo conectado.
    Connected,
    /// Desconexão esperada (fechamento explícito).
    Disconnected,
    /// Desconexão inesperada (o dispositivo desapareceu).
    Lost,
}

/// Diferença entre dois estados consecutivos de um dispositivo.
///
/// Contém apenas as mudanças **reais**: um evento que não altera nada
/// produz um diff com [`is_empty`](StateDiff::is_empty) == `true`. A
/// ordenação é determinística (derivada dos containers ordenados do
/// estado).
///
/// Não deriva `Eq`: contém `f32` (valores de eixo/gatilho). A
/// comparação é numérica exata (`PartialEq`).
#[derive(Clone, Debug, PartialEq)]
pub struct StateDiff {
    /// Dispositivo a que o diff se refere.
    pub device: DeviceId,
    /// Botões recém-pressionados.
    pub pressed: Vec<ButtonId>,
    /// Botões recém-liberados.
    pub released: Vec<ButtonId>,
    /// Eixos que mudaram, com o novo valor.
    pub axes: Vec<(AxisId, f32)>,
    /// Gatilhos que mudaram, com o novo valor.
    pub triggers: Vec<(TriggerId, f32)>,
    /// Transição de ciclo de vida, quando o evento foi de ciclo de vida.
    pub lifecycle: Option<Lifecycle>,
}

impl StateDiff {
    /// Diff sem nenhuma mudança (apenas o dispositivo).
    fn empty(device: DeviceId) -> Self {
        Self {
            device,
            pressed: Vec::new(),
            released: Vec::new(),
            axes: Vec::new(),
            triggers: Vec::new(),
            lifecycle: None,
        }
    }

    /// Verdadeiro quando o diff não contém nenhuma mudança real.
    pub fn is_empty(&self) -> bool {
        self.pressed.is_empty()
            && self.released.is_empty()
            && self.axes.is_empty()
            && self.triggers.is_empty()
            && self.lifecycle.is_none()
    }
}

/// Estado consolidado de um único dispositivo.
///
/// Associado explicitamente ao seu [`DeviceId`]: eventos de outro
/// dispositivo são rejeitados com
/// [`CoreError::DeviceMismatch`](CoreError::DeviceMismatch). O estado
/// neutro ([`neutral`](DeviceState::neutral)) é o ponto de partida de
/// qualquer dispositivo e o ponto de reset após desconexão.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceState {
    /// Dispositivo dono deste estado.
    device: DeviceId,
    /// Botões atualmente pressionados.
    buttons: BTreeSet<ButtonId>,
    /// Valor atual de cada eixo.
    axes: BTreeMap<AxisId, f32>,
    /// Valor atual de cada gatilho.
    triggers: BTreeMap<TriggerId, f32>,
    /// Instante da última mudança real.
    last_change: Timestamp,
}

impl DeviceState {
    /// Estado neutro de `device`: nenhum botão pressionado, eixos e
    /// gatilhos em repouso (ausentes).
    ///
    /// É o ponto de partida de qualquer dispositivo e o ponto de reset
    /// após desconexão — garante que nenhum dispositivo desconectado
    /// deixe uma entrada "presa" no dispositivo virtual correspondente.
    pub fn neutral(device: DeviceId) -> Self {
        Self {
            device,
            buttons: BTreeSet::new(),
            axes: BTreeMap::new(),
            triggers: BTreeMap::new(),
            last_change: Timestamp::ZERO,
        }
    }

    /// Dispositivo dono deste estado.
    pub fn device(&self) -> DeviceId {
        self.device
    }

    /// Se `button` está pressionado no momento.
    pub fn is_pressed(&self, button: ButtonId) -> bool {
        self.buttons.contains(&button)
    }

    /// Valor atual de `axis`, se presente.
    pub fn axis(&self, axis: AxisId) -> Option<f32> {
        self.axes.get(&axis).copied()
    }

    /// Valor atual de `trigger`, se presente.
    pub fn trigger(&self, trigger: TriggerId) -> Option<f32> {
        self.triggers.get(&trigger).copied()
    }

    /// Instante da última mudança real.
    pub fn last_change(&self) -> Timestamp {
        self.last_change
    }

    /// Reduz `event` a um [`StateDiff`].
    ///
    /// Rejeita explicitamente eventos de outro dispositivo
    /// ([`CoreError::DeviceMismatch`]). A validação completa acontece
    /// antes de qualquer mutação: um evento inválido deixa o estado
    /// integralmente inalterado.
    pub fn apply(&mut self, event: &InputEvent) -> Result<StateDiff, CoreError> {
        let event_device = event.device();
        if event_device != self.device {
            return Err(CoreError::DeviceMismatch {
                state: self.device,
                event: event_device,
            });
        }
        match event {
            InputEvent::Button {
                button,
                pressed,
                at,
                ..
            } => self.apply_button(*button, *pressed, *at),
            InputEvent::Axis {
                axis, value, at, ..
            } => self.apply_axis(*axis, *value, *at),
            InputEvent::Trigger {
                trigger, value, at, ..
            } => self.apply_trigger(*trigger, *value, *at),
            InputEvent::Connected { at, .. } => self.apply_connected(*at),
            InputEvent::Disconnected { at, .. } => {
                self.apply_disconnect(Lifecycle::Disconnected, *at)
            }
            InputEvent::Lost { at, .. } => self.apply_disconnect(Lifecycle::Lost, *at),
            InputEvent::Snapshot { state, at, .. } => self.apply_snapshot(state, *at),
        }
    }

    /// Botão: registra a transição real (pressionar/liberar). Evento
    /// redundante (mesmo estado) produz diff vazio e não toca o estado.
    fn apply_button(
        &mut self,
        button: ButtonId,
        pressed: bool,
        at: Timestamp,
    ) -> Result<StateDiff, CoreError> {
        let mut diff = StateDiff::empty(self.device);
        if pressed {
            if self.buttons.insert(button) {
                diff.pressed.push(button);
                self.last_change = at;
            }
        } else if self.buttons.remove(&button) {
            diff.released.push(button);
            self.last_change = at;
        }
        Ok(diff)
    }

    /// Eixo: valida a faixa **antes** de mutar (atomicidade); registra a
    /// mudança apenas se o valor novo for diferente do atual.
    fn apply_axis(
        &mut self,
        axis: AxisId,
        value: f32,
        at: Timestamp,
    ) -> Result<StateDiff, CoreError> {
        validate_axis_value(self.device, axis, value)?;
        let mut diff = StateDiff::empty(self.device);
        if self
            .axes
            .get(&axis)
            .is_none_or(|old| !same_value(*old, value))
        {
            self.axes.insert(axis, value);
            diff.axes.push((axis, value));
            self.last_change = at;
        }
        Ok(diff)
    }

    /// Gatilho: idêntico a [`apply_axis`](Self::apply_axis), com faixa
    /// própria em `[0.0, 1.0]`.
    fn apply_trigger(
        &mut self,
        trigger: TriggerId,
        value: f32,
        at: Timestamp,
    ) -> Result<StateDiff, CoreError> {
        validate_trigger_value(self.device, trigger, value)?;
        let mut diff = StateDiff::empty(self.device);
        if self
            .triggers
            .get(&trigger)
            .is_none_or(|old| !same_value(*old, value))
        {
            self.triggers.insert(trigger, value);
            diff.triggers.push((trigger, value));
            self.last_change = at;
        }
        Ok(diff)
    }

    /// `Connected`: reseta para o estado neutro. Botões que estavam
    /// pressionados são reportados como liberados (evita entrada "presa"
    /// no dispositivo virtual correspondente).
    fn apply_connected(&mut self, at: Timestamp) -> Result<StateDiff, CoreError> {
        self.apply_disconnect(Lifecycle::Connected, at)
    }

    /// Desconexões e `Connected`: limpeza completa do estado; botões
    /// pressionados viram `released` no diff.
    fn apply_disconnect(
        &mut self,
        lifecycle: Lifecycle,
        at: Timestamp,
    ) -> Result<StateDiff, CoreError> {
        let released: Vec<ButtonId> = std::mem::take(&mut self.buttons).into_iter().collect();
        self.axes.clear();
        self.triggers.clear();
        self.last_change = at;
        Ok(StateDiff {
            device: self.device,
            pressed: Vec::new(),
            released,
            axes: Vec::new(),
            triggers: Vec::new(),
            lifecycle: Some(lifecycle),
        })
    }

    /// `Snapshot`: valida **todos** os valores antes de substituir o
    /// estado (atomicidade) e calcula o diff old × new — incluindo as
    /// liberações de botões que saíram do snapshot.
    fn apply_snapshot(
        &mut self,
        snapshot: &DeviceState,
        at: Timestamp,
    ) -> Result<StateDiff, CoreError> {
        if snapshot.device != self.device {
            return Err(CoreError::DeviceMismatch {
                state: self.device,
                event: snapshot.device,
            });
        }
        // Validação completa antes de qualquer mutação: qualquer valor
        // inválido preserva o estado anterior integralmente.
        for (&axis, &value) in &snapshot.axes {
            validate_axis_value(self.device, axis, value)?;
        }
        for (&trigger, &value) in &snapshot.triggers {
            validate_trigger_value(self.device, trigger, value)?;
        }
        // Diff old × new (ordenção determinística: containers ordenados).
        let mut diff = StateDiff::empty(self.device);
        for button in snapshot.buttons.difference(&self.buttons) {
            diff.pressed.push(*button);
        }
        for button in self.buttons.difference(&snapshot.buttons) {
            diff.released.push(*button);
        }
        for (axis, value) in &snapshot.axes {
            if self
                .axes
                .get(axis)
                .is_none_or(|old| !same_value(*old, *value))
            {
                diff.axes.push((*axis, *value));
            }
        }
        for (trigger, value) in &snapshot.triggers {
            if self
                .triggers
                .get(trigger)
                .is_none_or(|old| !same_value(*old, *value))
            {
                diff.triggers.push((*trigger, *value));
            }
        }
        let changed = !diff.is_empty();
        let previous = self.last_change;
        *self = snapshot.clone();
        self.last_change = if changed { at } else { previous };
        Ok(diff)
    }
}

/// Valida um valor de eixo: finito e em `[-1.0, 1.0]`. Rejeita `NaN`,
/// infinito e fora da faixa (sem clamp silencioso).
fn validate_axis_value(device: DeviceId, axis: AxisId, value: f32) -> Result<(), CoreError> {
    if value.is_finite() && (-1.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(CoreError::InvalidAxisValue {
            device,
            axis,
            value,
        })
    }
}

/// Valida um valor de gatilho: finito e em `[0.0, 1.0]`.
fn validate_trigger_value(
    device: DeviceId,
    trigger: TriggerId,
    value: f32,
) -> Result<(), CoreError> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(CoreError::InvalidTriggerValue {
            device,
            trigger,
            value,
        })
    }
}

/// Comparação numérica **exata** de `f32` (decisão D3: sem epsilon).
/// `-0.0 == 0.0` é `true` em Rust/IEEE-754, então os dois são tratados
/// como equivalentes. Valores `NaN` nunca chegam aqui (rejeitados na
/// validação) — o que evita o falso "mudou sempre".
///
/// Compartilhada com o estado lógico da Fase 4 (`core::logical`) para
/// garantir paridade de comparação (mesma regra, sem epsilon).
pub(crate) fn same_value(a: f32, b: f32) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(n: u64) -> DeviceId {
        DeviceId::new(n)
    }

    #[test]
    fn neutral_state_is_empty_and_owned() {
        let state = DeviceState::neutral(device(7));
        assert_eq!(state.device(), device(7));
        assert!(!state.is_pressed(ButtonId(0)));
        assert_eq!(state.axis(AxisId(0)), None);
        assert_eq!(state.trigger(TriggerId(0)), None);
        assert_eq!(state.last_change(), Timestamp::ZERO);
    }

    #[test]
    fn empty_diff_reports_empty() {
        let diff = StateDiff::empty(device(1));
        assert!(diff.is_empty());
        assert_eq!(diff.lifecycle, None);
    }

    #[test]
    fn apply_rejects_event_from_other_device() {
        let mut state = DeviceState::neutral(device(1));
        let event = InputEvent::Button {
            device: device(2),
            button: ButtonId(0),
            pressed: true,
            at: Timestamp::ZERO,
        };
        let err = state
            .apply(&event)
            .expect_err("deve rejeitar dispositivo divergente");
        match err {
            CoreError::DeviceMismatch { state: s, event: e } => {
                assert_eq!(s, device(1));
                assert_eq!(e, device(2));
            }
            other => panic!("erro inesperado: {other}"),
        }
        // Estado inalterado após a rejeição.
        assert_eq!(state, DeviceState::neutral(device(1)));
    }

    // --- E2: botões -----------------------------------------------------

    fn press(d: u64, b: u16, at: i64) -> InputEvent {
        InputEvent::Button {
            device: device(d),
            button: ButtonId(b),
            pressed: true,
            at: Timestamp::from_nanos(at),
        }
    }

    fn release(d: u64, b: u16, at: i64) -> InputEvent {
        InputEvent::Button {
            device: device(d),
            button: ButtonId(b),
            pressed: false,
            at: Timestamp::from_nanos(at),
        }
    }

    #[test]
    fn button_transitions_and_idempotence() {
        let mut state = DeviceState::neutral(device(1));

        let diff = state.apply(&press(1, 3, 10)).unwrap();
        assert_eq!(diff.pressed, vec![ButtonId(3)]);
        assert!(diff.released.is_empty());
        assert!(state.is_pressed(ButtonId(3)));
        assert_eq!(state.last_change(), Timestamp::from_nanos(10));

        // Pressionar de novo: estado já reflete → diff vazio, nada muda.
        let diff = state.apply(&press(1, 3, 20)).unwrap();
        assert!(diff.is_empty());
        assert_eq!(state.buttons, BTreeSet::from([ButtonId(3)]));
        assert_eq!(state.last_change(), Timestamp::from_nanos(10));

        let diff = state.apply(&release(1, 3, 30)).unwrap();
        assert_eq!(diff.released, vec![ButtonId(3)]);
        assert!(!state.is_pressed(ButtonId(3)));
        assert!(state.buttons.is_empty());

        // Liberar de novo: diff vazio.
        let diff = state.apply(&release(1, 3, 40)).unwrap();
        assert!(diff.is_empty());
        assert_eq!(state.last_change(), Timestamp::from_nanos(30));
    }

    #[test]
    fn button_release_without_press_is_noop() {
        let mut state = DeviceState::neutral(device(1));
        let diff = state.apply(&release(1, 9, 5)).unwrap();
        assert!(diff.is_empty());
        assert_eq!(state.last_change(), Timestamp::ZERO);
    }

    // --- E3: eixos e gatilhos -------------------------------------------

    fn axis_event(d: u64, a: u16, v: f32, at: i64) -> InputEvent {
        InputEvent::Axis {
            device: device(d),
            axis: AxisId(a),
            value: v,
            at: Timestamp::from_nanos(at),
        }
    }

    fn trigger_event(d: u64, t: u16, v: f32, at: i64) -> InputEvent {
        InputEvent::Trigger {
            device: device(d),
            trigger: TriggerId(t),
            value: v,
            at: Timestamp::from_nanos(at),
        }
    }

    #[test]
    fn axis_change_and_idempotence() {
        let mut state = DeviceState::neutral(device(1));
        let diff = state.apply(&axis_event(1, 0, 0.5, 10)).unwrap();
        assert_eq!(diff.axes, vec![(AxisId(0), 0.5)]);
        assert_eq!(state.axis(AxisId(0)), Some(0.5));

        // Mesmo valor: diff vazio, estado inalterado.
        let unchanged = state.clone();
        let diff = state.apply(&axis_event(1, 0, 0.5, 20)).unwrap();
        assert!(diff.is_empty());
        assert_eq!(state, unchanged);

        // Mudança real.
        let diff = state.apply(&axis_event(1, 0, -1.0, 30)).unwrap();
        assert_eq!(diff.axes, vec![(AxisId(0), -1.0)]);
    }

    #[test]
    fn axis_rejects_invalid_values_atomically() {
        let mut state = DeviceState::neutral(device(1));
        state.apply(&axis_event(1, 2, 0.25, 10)).unwrap();
        let before = state.clone();

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.5, -1.5] {
            let err = state
                .apply(&axis_event(1, 2, bad, 20))
                .expect_err("valor inválido deve ser rejeitado");
            match err {
                CoreError::InvalidAxisValue {
                    device: d,
                    axis,
                    value,
                } => {
                    assert_eq!(d, device(1));
                    assert_eq!(axis, AxisId(2));
                    // Comparação por bits: cobre NaN (NaN != NaN).
                    assert_eq!(value.to_bits(), bad.to_bits());
                }
                other => panic!("erro inesperado: {other}"),
            }
            // Atomicidade: estado integralmente inalterado.
            assert_eq!(state, before);
        }
    }

    #[test]
    fn trigger_rejects_invalid_values_atomically() {
        let mut state = DeviceState::neutral(device(1));
        state.apply(&trigger_event(1, 1, 0.75, 10)).unwrap();
        let before = state.clone();

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.5, 1.5] {
            let err = state
                .apply(&trigger_event(1, 1, bad, 20))
                .expect_err("valor inválido deve ser rejeitado");
            match err {
                CoreError::InvalidTriggerValue {
                    device: d,
                    trigger,
                    value,
                } => {
                    assert_eq!(d, device(1));
                    assert_eq!(trigger, TriggerId(1));
                    // Comparação por bits: cobre NaN (NaN != NaN).
                    assert_eq!(value.to_bits(), bad.to_bits());
                }
                other => panic!("erro inesperado: {other}"),
            }
            assert_eq!(state, before);
        }
    }

    #[test]
    fn trigger_boundaries_and_zero_equivalence() {
        let mut state = DeviceState::neutral(device(1));
        // Fronteiras aceitas.
        assert!(!state
            .apply(&trigger_event(1, 0, 0.0, 1))
            .unwrap()
            .is_empty());
        assert!(!state
            .apply(&trigger_event(1, 1, 1.0, 2))
            .unwrap()
            .is_empty());
        assert_eq!(state.trigger(TriggerId(0)), Some(0.0));
        assert_eq!(state.trigger(TriggerId(1)), Some(1.0));

        // -0.0 é equivalente a 0.0 (D3): diff vazio.
        let unchanged = state.clone();
        let diff = state.apply(&trigger_event(1, 0, -0.0, 3)).unwrap();
        assert!(diff.is_empty());
        assert_eq!(state, unchanged);
    }

    // --- E4: ciclo de vida e Snapshot -----------------------------------

    #[test]
    fn disconnect_clears_state_completely() {
        let mut state = DeviceState::neutral(device(1));
        state.apply(&press(1, 3, 10)).unwrap();
        state.apply(&press(1, 4, 11)).unwrap();
        state.apply(&axis_event(1, 0, 0.5, 12)).unwrap();
        state.apply(&trigger_event(1, 1, 0.9, 13)).unwrap();

        let diff = state
            .apply(&InputEvent::Lost {
                device: device(1),
                at: Timestamp::from_nanos(20),
            })
            .unwrap();
        assert_eq!(diff.released, vec![ButtonId(3), ButtonId(4)]); // ordenação determinística
        assert_eq!(diff.lifecycle, Some(Lifecycle::Lost));

        // Limpeza completa.
        assert!(!state.is_pressed(ButtonId(3)));
        assert!(!state.is_pressed(ButtonId(4)));
        assert_eq!(state.axis(AxisId(0)), None);
        assert_eq!(state.trigger(TriggerId(1)), None);
        assert_eq!(state.last_change(), Timestamp::from_nanos(20));

        // Disconnected usa o mesmo caminho, com lifecycle distinto.
        let diff = state
            .apply(&InputEvent::Disconnected {
                device: device(1),
                at: Timestamp::from_nanos(30),
            })
            .unwrap();
        assert_eq!(diff.lifecycle, Some(Lifecycle::Disconnected));
        assert!(diff.released.is_empty());
    }

    #[test]
    fn connected_resets_state_and_reports_releases() {
        let mut state = DeviceState::neutral(device(1));
        state.apply(&press(1, 3, 10)).unwrap();
        state.apply(&axis_event(1, 0, 0.5, 11)).unwrap();

        let diff = state
            .apply(&InputEvent::Connected {
                device: device(1),
                at: Timestamp::from_nanos(20),
            })
            .unwrap();
        assert_eq!(diff.lifecycle, Some(Lifecycle::Connected));
        assert_eq!(diff.released, vec![ButtonId(3)]);
        // Limpeza completa (estado neutro de conteúdo; o instante do
        // reset é o do evento, não o ZERO de `neutral`).
        assert!(!state.is_pressed(ButtonId(3)));
        assert_eq!(state.axis(AxisId(0)), None);
        assert_eq!(state.trigger(TriggerId(0)), None);
        assert_eq!(state.last_change(), Timestamp::from_nanos(20));
        assert_eq!(
            state,
            DeviceState {
                device: device(1),
                buttons: BTreeSet::new(),
                axes: BTreeMap::new(),
                triggers: BTreeMap::new(),
                last_change: Timestamp::from_nanos(20),
            }
        );
    }

    #[test]
    fn snapshot_replaces_state_and_reports_releases() {
        let mut state = DeviceState::neutral(device(1));
        state.apply(&press(1, 3, 10)).unwrap();
        state.apply(&axis_event(1, 0, 0.5, 11)).unwrap();

        // Snapshot: botão 3 solto, botão 5 pressionado, eixo 0 mudou.
        let mut snapshot = DeviceState::neutral(device(1));
        snapshot.apply(&press(1, 5, 12)).unwrap();
        snapshot.apply(&axis_event(1, 0, 0.8, 13)).unwrap();

        let diff = state
            .apply(&InputEvent::Snapshot {
                device: device(1),
                state: snapshot.clone(),
                at: Timestamp::from_nanos(20),
            })
            .unwrap();
        assert_eq!(diff.released, vec![ButtonId(3)]); // liberação detectada
        assert_eq!(diff.pressed, vec![ButtonId(5)]);
        assert_eq!(diff.axes, vec![(AxisId(0), 0.8)]);
        assert_eq!(diff.lifecycle, None);

        // Estado substituído integralmente pelo snapshot; o instante da
        // última mudança passa a ser o do evento (houve mudança real).
        assert_eq!(state.buttons, snapshot.buttons);
        assert_eq!(state.axes, snapshot.axes);
        assert_eq!(state.triggers, snapshot.triggers);
        assert_eq!(state.last_change(), Timestamp::from_nanos(20));
    }

    #[test]
    fn snapshot_identical_produces_empty_diff() {
        let mut state = DeviceState::neutral(device(1));
        state.apply(&press(1, 3, 10)).unwrap();
        let snapshot = state.clone();

        let diff = state
            .apply(&InputEvent::Snapshot {
                device: device(1),
                state: snapshot,
                at: Timestamp::from_nanos(20),
            })
            .unwrap();
        assert!(diff.is_empty());
        assert_eq!(state.last_change(), Timestamp::from_nanos(10)); // inalterado
    }

    #[test]
    fn snapshot_invalid_values_preserve_previous_state() {
        let mut state = DeviceState::neutral(device(1));
        state.apply(&press(1, 3, 10)).unwrap();
        state.apply(&axis_event(1, 0, 0.5, 11)).unwrap();
        let before = state.clone();

        // Snapshot construído diretamente com um valor de eixo NaN
        // (campos privados acessíveis porque o teste vive no mesmo
        // módulo): a rejeição deve preservar o estado anterior.
        let snapshot = DeviceState {
            device: device(1),
            buttons: BTreeSet::from([ButtonId(7)]),
            axes: BTreeMap::from([(AxisId(0), f32::NAN)]),
            triggers: BTreeMap::new(),
            last_change: Timestamp::ZERO,
        };
        let err = state
            .apply(&InputEvent::Snapshot {
                device: device(1),
                state: snapshot,
                at: Timestamp::from_nanos(30),
            })
            .expect_err("snapshot inválido deve ser rejeitado");
        assert!(matches!(err, CoreError::InvalidAxisValue { .. }));
        // Atomicidade: estado anterior integralmente preservado.
        assert_eq!(state, before);

        // Caso análogo com gatilho inválido.
        let snapshot = DeviceState {
            device: device(1),
            buttons: BTreeSet::new(),
            axes: BTreeMap::new(),
            triggers: BTreeMap::from([(TriggerId(0), 2.0)]),
            last_change: Timestamp::ZERO,
        };
        let err = state
            .apply(&InputEvent::Snapshot {
                device: device(1),
                state: snapshot,
                at: Timestamp::from_nanos(40),
            })
            .expect_err("snapshot com gatilho inválido deve ser rejeitado");
        assert!(matches!(err, CoreError::InvalidTriggerValue { .. }));
        assert_eq!(state, before);
    }

    #[test]
    fn snapshot_from_other_device_is_rejected() {
        let mut state = DeviceState::neutral(device(1));
        let snapshot = DeviceState::neutral(device(2));
        let err = state
            .apply(&InputEvent::Snapshot {
                device: device(2),
                state: snapshot,
                at: Timestamp::from_nanos(10),
            })
            .expect_err("snapshot de outro dispositivo deve ser rejeitado");
        match err {
            CoreError::DeviceMismatch { state: s, event: e } => {
                assert_eq!(s, device(1));
                assert_eq!(e, device(2));
            }
            other => panic!("erro inesperado: {other}"),
        }
        assert_eq!(state, DeviceState::neutral(device(1)));
    }
}
