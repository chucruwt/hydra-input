//! Testes de integração do estado dos controles (Fase 2).
//!
//! Exercitam o redutor do núcleo (`DeviceState::apply`) através do
//! roteador da camada de aplicação ([`DeviceStates`](hydra_input::app::states::DeviceStates)):
//! sequências determinísticas, múltiplos dispositivos, reconexão com
//! novo `DeviceId`, eventos intercalados e idempotência. Sem hardware
//! e sem dependência de backend — todos os eventos são sintéticos.

use hydra_input::app::states::DeviceStates;
use hydra_input::core::device::DeviceId;
use hydra_input::core::error::CoreError;
use hydra_input::core::event::{InputEvent, Timestamp};
use hydra_input::core::input::{AxisId, ButtonId, TriggerId};
use hydra_input::core::state::{DeviceState, Lifecycle};

fn device(n: u64) -> DeviceId {
    DeviceId::new(n)
}

fn press(d: DeviceId, b: u16, at: i64) -> InputEvent {
    InputEvent::Button {
        device: d,
        button: ButtonId(b),
        pressed: true,
        at: Timestamp::from_nanos(at),
    }
}

fn release(d: DeviceId, b: u16, at: i64) -> InputEvent {
    InputEvent::Button {
        device: d,
        button: ButtonId(b),
        pressed: false,
        at: Timestamp::from_nanos(at),
    }
}

fn axis(d: DeviceId, a: u16, v: f32, at: i64) -> InputEvent {
    InputEvent::Axis {
        device: d,
        axis: AxisId(a),
        value: v,
        at: Timestamp::from_nanos(at),
    }
}

fn trigger(d: DeviceId, t: u16, v: f32, at: i64) -> InputEvent {
    InputEvent::Trigger {
        device: d,
        trigger: TriggerId(t),
        value: v,
        at: Timestamp::from_nanos(at),
    }
}

fn connected(d: DeviceId, at: i64) -> InputEvent {
    InputEvent::Connected {
        device: d,
        at: Timestamp::from_nanos(at),
    }
}

fn lost(d: DeviceId, at: i64) -> InputEvent {
    InputEvent::Lost {
        device: d,
        at: Timestamp::from_nanos(at),
    }
}

#[test]
fn deterministic_sequence_produces_exact_diffs() {
    let mut states = DeviceStates::new();

    // Sequência determinística em um único dispositivo.
    let diff = states.route(&connected(device(1), 1)).unwrap();
    assert_eq!(diff.lifecycle, Some(Lifecycle::Connected));
    assert!(diff.pressed.is_empty() && diff.released.is_empty());
    assert!(diff.axes.is_empty() && diff.triggers.is_empty());

    let diff = states.route(&press(device(1), 3, 2)).unwrap();
    assert_eq!(diff.pressed, vec![ButtonId(3)]);
    assert!(diff.released.is_empty());
    assert!(diff.axes.is_empty() && diff.triggers.is_empty());

    let diff = states.route(&axis(device(1), 0, 0.5, 3)).unwrap();
    assert_eq!(diff.axes, vec![(AxisId(0), 0.5)]);

    let diff = states.route(&trigger(device(1), 1, 1.0, 4)).unwrap();
    assert_eq!(diff.triggers, vec![(TriggerId(1), 1.0)]);

    let diff = states.route(&release(device(1), 3, 5)).unwrap();
    assert_eq!(diff.released, vec![ButtonId(3)]);

    // Estado final consistente.
    let state = states.get(device(1)).expect("dispositivo rastreado");
    assert!(!state.is_pressed(ButtonId(3)));
    assert_eq!(state.axis(AxisId(0)), Some(0.5));
    assert_eq!(state.trigger(TriggerId(1)), Some(1.0));
}

#[test]
fn idempotent_repeated_events_produce_empty_diffs() {
    let mut states = DeviceStates::new();
    states.route(&connected(device(1), 1)).unwrap();
    states.route(&press(device(1), 3, 2)).unwrap();
    states.route(&axis(device(1), 0, 0.5, 3)).unwrap();
    let before = states.get(device(1)).cloned();

    // Repetições exatas: nenhuma notificação falsa.
    for at in 4..8 {
        let diff = states.route(&press(device(1), 3, at)).unwrap();
        assert!(diff.is_empty(), "pressão repetida deve dar diff vazio");
        let diff = states.route(&axis(device(1), 0, 0.5, at)).unwrap();
        assert!(diff.is_empty(), "eixo repetido deve dar diff vazio");
    }
    assert_eq!(states.get(device(1)), before.as_ref());
}

#[test]
fn multiple_devices_do_not_leak_state() {
    let mut states = DeviceStates::new();
    states.route(&connected(device(1), 1)).unwrap();
    states.route(&connected(device(2), 2)).unwrap();

    // Eventos intercalados entre dispositivos.
    states.route(&press(device(1), 3, 3)).unwrap();
    states.route(&press(device(2), 3, 4)).unwrap(); // mesmo id, outro device
    states.route(&axis(device(1), 0, -1.0, 5)).unwrap();
    states.route(&axis(device(2), 0, 1.0, 6)).unwrap();

    let s1 = states.get(device(1)).unwrap();
    let s2 = states.get(device(2)).unwrap();
    assert!(s1.is_pressed(ButtonId(3)));
    assert!(s2.is_pressed(ButtonId(3)));
    assert_eq!(s1.axis(AxisId(0)), Some(-1.0));
    assert_eq!(s2.axis(AxisId(0)), Some(1.0));

    // Aplicar evento do dispositivo errado diretamente no estado:
    // rejeição explícita, estado inalterado.
    let mut state = s1.clone();
    let err = state.apply(&press(device(2), 9, 7)).expect_err("mismatch");
    assert!(matches!(err, CoreError::DeviceMismatch { .. }));
    assert_eq!(state, *s1);
}

#[test]
fn reconnection_with_new_device_id_starts_clean() {
    let mut states = DeviceStates::new();

    // Dispositivo 1: pressiona botão e solta o eixo em posição extrema.
    states.route(&connected(device(1), 1)).unwrap();
    states.route(&press(device(1), 3, 2)).unwrap();
    states.route(&axis(device(1), 0, -1.0, 3)).unwrap();
    states.route(&lost(device(1), 4)).unwrap();

    // Reconexão: novo DeviceId (decisão da Fase 1) — nada herdado.
    states.route(&connected(device(2), 5)).unwrap();
    let diff = states.route(&press(device(2), 3, 6)).unwrap();
    assert_eq!(diff.pressed, vec![ButtonId(3)]);
    assert!(diff.released.is_empty());

    let s2 = states.get(device(2)).unwrap();
    assert!(s2.is_pressed(ButtonId(3)));
    assert_eq!(s2.axis(AxisId(0)), None); // sem herança do dispositivo 1
    assert!(states.get(device(1)).is_none()); // entrada removida na Loss
}

#[test]
fn disconnect_removes_entry_and_clears_state() {
    let mut states = DeviceStates::new();
    states.route(&connected(device(1), 1)).unwrap();
    states.route(&press(device(1), 3, 2)).unwrap();
    states.route(&axis(device(1), 0, 0.5, 3)).unwrap();

    let diff = states.route(&lost(device(1), 4)).unwrap();
    assert_eq!(diff.lifecycle, Some(Lifecycle::Lost));
    assert_eq!(diff.released, vec![ButtonId(3)]);
    assert!(states.get(device(1)).is_none());
    assert_eq!(states.len(), 0);

    // Evento posterior para o dispositivo removido: estado neutro
    // recriado, sem herdar nada (o evento é aplicado normalmente).
    let diff = states.route(&press(device(1), 3, 5)).unwrap();
    assert_eq!(diff.pressed, vec![ButtonId(3)]);
    let state = states.get(device(1)).unwrap();
    assert_eq!(state.axis(AxisId(0)), None);
}

#[test]
fn invalid_event_via_router_leaves_state_intact() {
    let mut states = DeviceStates::new();
    states.route(&connected(device(1), 1)).unwrap();
    states.route(&press(device(1), 3, 2)).unwrap();
    states.route(&axis(device(1), 0, 0.5, 3)).unwrap();
    let before = states.get(device(1)).cloned();

    // Valor de eixo fora da faixa: erro explícito, estado preservado.
    let err = states
        .route(&axis(device(1), 0, 2.0, 4))
        .expect_err("deve rejeitar");
    assert!(matches!(err, CoreError::InvalidAxisValue { .. }));
    assert_eq!(states.get(device(1)), before.as_ref());

    // Gatilho com NaN: idem.
    let err = states
        .route(&trigger(device(1), 0, f32::NAN, 5))
        .expect_err("deve rejeitar");
    assert!(matches!(err, CoreError::InvalidTriggerValue { .. }));
    assert_eq!(states.get(device(1)), before.as_ref());
}

#[test]
fn snapshot_via_router_replaces_state_atomically() {
    let mut states = DeviceStates::new();
    states.route(&connected(device(1), 1)).unwrap();
    states.route(&press(device(1), 3, 2)).unwrap();

    // Snapshot válido (estado neutro): substitui e reporta a liberação.
    let snapshot = DeviceState::neutral(device(1));
    let diff = states
        .route(&InputEvent::Snapshot {
            device: device(1),
            state: snapshot.clone(),
            at: Timestamp::from_nanos(3),
        })
        .unwrap();
    assert_eq!(diff.released, vec![ButtonId(3)]);
    // Estado substituído pelo snapshot; o instante da mudança passa a
    // ser o do evento (houve mudança real: a liberação).
    let state = states.get(device(1)).unwrap();
    assert_eq!(state.device(), device(1));
    assert!(!state.is_pressed(ButtonId(3)));
    assert_eq!(state.axis(AxisId(0)), None);
    assert_eq!(state.trigger(TriggerId(0)), None);
    assert_eq!(state.last_change(), Timestamp::from_nanos(3));

    // Snapshot idêntico ao estado atual: diff vazio, nada muda.
    let unchanged = states.get(device(1)).cloned();
    let diff = states
        .route(&InputEvent::Snapshot {
            device: device(1),
            state: snapshot,
            at: Timestamp::from_nanos(4),
        })
        .unwrap();
    assert!(diff.is_empty());
    assert_eq!(states.get(device(1)), unchanged.as_ref());
}
