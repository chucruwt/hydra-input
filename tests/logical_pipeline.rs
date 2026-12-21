//! Testes do pipeline físico+lógico (Fase 4) — eventos sintéticos, sem
//! hardware e sem backend.
//!
//! Cobre: pipeline com e sem layout, atualização simultânea dos ramos,
//! isolamento de múltiplos dispositivos, ciclo de vida (`Connected`,
//! `Disconnected`, `Lost`), `Snapshot` (físico sem atualização lógica),
//! troca de layout (com e sem estado lógico prévio) e — de forma crítica
//! — a **atomicidade transacional**: nenhum ramo fica parcialmente
//! atualizado quando algum ramo rejeita o evento.

use hydra_input::app::pipeline::Pipeline;
use hydra_input::core::control::{
    AnalogBinding, AxisTransform, ButtonBinding, ControlLayout, LogicalAxis, LogicalButton,
    LogicalTrigger, PhysicalSource,
};
use hydra_input::core::device::DeviceId;
use hydra_input::core::error::CoreError;
use hydra_input::core::event::{InputEvent, Timestamp};
use hydra_input::core::input::{AxisId, ButtonId, TriggerId};
use hydra_input::core::state::Lifecycle;

fn device(n: u64) -> DeviceId {
    DeviceId::new(n)
}

fn press_button(d: DeviceId, button: u16, at: i64) -> InputEvent {
    InputEvent::Button {
        device: d,
        button: ButtonId(button),
        pressed: true,
        at: Timestamp::from_nanos(at),
    }
}

fn release_button(d: DeviceId, button: u16, at: i64) -> InputEvent {
    InputEvent::Button {
        device: d,
        button: ButtonId(button),
        pressed: false,
        at: Timestamp::from_nanos(at),
    }
}

fn axis(d: DeviceId, axis: u16, value: f32, at: i64) -> InputEvent {
    InputEvent::Axis {
        device: d,
        axis: AxisId(axis),
        value,
        at: Timestamp::from_nanos(at),
    }
}

fn trigger(d: DeviceId, trigger: u16, value: f32, at: i64) -> InputEvent {
    InputEvent::Trigger {
        device: d,
        trigger: TriggerId(trigger),
        value,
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

fn disconnected(d: DeviceId, at: i64) -> InputEvent {
    InputEvent::Disconnected {
        device: d,
        at: Timestamp::from_nanos(at),
    }
}

/// Layout de identidade para gamepad: botão 0 ↔ South, eixo 0 ↔
/// LeftStickX, gatilho 0 ↔ Left.
fn identity_layout() -> ControlLayout {
    ControlLayout::identity_for_gamepad(hydra_input::core::control::GamepadBindings {
        buttons: &[(LogicalButton::South, ButtonId(0))],
        axes: &[(LogicalAxis::LeftStickX, AxisId(0))],
        triggers: &[(LogicalTrigger::Left, TriggerId(0))],
    })
    .unwrap()
}

// --- 8. Pipeline com e sem layout -----------------------------------------

#[test]
fn pipeline_without_layout_processes_physical_only() {
    let mut pipeline = Pipeline::new();
    // Sem layout: o ramo físico funciona; o lógico é no-op (diff vazio).
    let diff = pipeline.process(&press_button(device(1), 0, 1)).unwrap();
    assert_eq!(diff.physical.pressed, vec![ButtonId(0)]);
    assert!(diff.logical.is_empty());
    // Estado físico atualizado; estado lógico não criado.
    assert!(pipeline
        .physical(device(1))
        .unwrap()
        .is_pressed(ButtonId(0)));
    assert!(pipeline.logical(device(1)).is_none());
}

#[test]
fn pipeline_with_layout_updates_both_branches() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    let diff = pipeline.process(&press_button(device(1), 0, 1)).unwrap();
    // Ambos os ramos reportam a mesma transição (em vocabulários distintos).
    assert_eq!(diff.physical.pressed, vec![ButtonId(0)]);
    assert_eq!(diff.logical.pressed, vec![LogicalButton::South]);
    assert!(pipeline
        .physical(device(1))
        .unwrap()
        .is_pressed(ButtonId(0)));
    assert!(pipeline
        .logical(device(1))
        .unwrap()
        .is_pressed(LogicalButton::South));
}

// --- 9. Atualização simultânea dos ramos ----------------------------------

#[test]
fn axis_event_updates_both_branches_simultaneously() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    let diff = pipeline.process(&axis(device(1), 0, 0.5, 1)).unwrap();
    assert_eq!(diff.physical.axes, vec![(AxisId(0), 0.5)]);
    assert_eq!(diff.logical.axes, vec![(LogicalAxis::LeftStickX, 0.5)]);
}

#[test]
fn trigger_event_updates_both_branches_simultaneously() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    let diff = pipeline.process(&trigger(device(1), 0, 0.75, 1)).unwrap();
    assert_eq!(diff.physical.triggers, vec![(TriggerId(0), 0.75)]);
    assert_eq!(diff.logical.triggers, vec![(LogicalTrigger::Left, 0.75)]);
}

// --- 10. Isolamento de múltiplos dispositivos -----------------------------

#[test]
fn multiple_devices_are_isolated() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.set_layout(device(2), identity_layout());

    // Mesmo id físico (botão 0) em dispositivos distintos.
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();
    pipeline.process(&press_button(device(2), 0, 2)).unwrap();
    pipeline.process(&axis(device(1), 0, -1.0, 3)).unwrap();
    pipeline.process(&axis(device(2), 0, 1.0, 4)).unwrap();

    let p1 = pipeline.physical(device(1)).unwrap();
    let p2 = pipeline.physical(device(2)).unwrap();
    assert!(p1.is_pressed(ButtonId(0)));
    assert!(p2.is_pressed(ButtonId(0)));
    assert_eq!(p1.axis(AxisId(0)), Some(-1.0));
    assert_eq!(p2.axis(AxisId(0)), Some(1.0));

    let l1 = pipeline.logical(device(1)).unwrap();
    let l2 = pipeline.logical(device(2)).unwrap();
    assert!(l1.is_pressed(LogicalButton::South));
    assert!(l2.is_pressed(LogicalButton::South));
    assert_eq!(l1.axis(LogicalAxis::LeftStickX), Some(-1.0));
    assert_eq!(l2.axis(LogicalAxis::LeftStickX), Some(1.0));
}

// --- 11. Ciclo de vida: Connected, Disconnected, Lost ---------------------

#[test]
fn connected_resets_both_branches() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();

    // Connected: reseta físico e lógico, reporta liberações.
    let diff = pipeline.process(&connected(device(1), 2)).unwrap();
    assert_eq!(diff.physical.lifecycle, Some(Lifecycle::Connected));
    assert_eq!(diff.physical.released, vec![ButtonId(0)]);
    assert_eq!(diff.logical.released, vec![LogicalButton::South]);

    // Ambos os estados voltam ao neutro.
    assert!(!pipeline
        .physical(device(1))
        .unwrap()
        .is_pressed(ButtonId(0)));
    assert!(!pipeline
        .logical(device(1))
        .unwrap()
        .is_pressed(LogicalButton::South));
}

#[test]
fn lost_removes_physical_logical_and_layout() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();

    let diff = pipeline.process(&lost(device(1), 2)).unwrap();
    assert_eq!(diff.physical.lifecycle, Some(Lifecycle::Lost));
    assert_eq!(diff.physical.released, vec![ButtonId(0)]);
    assert_eq!(diff.logical.released, vec![LogicalButton::South]);

    // Os três registros são removidos.
    assert!(pipeline.physical(device(1)).is_none());
    assert!(pipeline.logical(device(1)).is_none());
    assert!(pipeline.layouts_mut().get(device(1)).is_none());
}

#[test]
fn disconnected_removes_all_three_registries() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();

    let diff = pipeline.process(&disconnected(device(1), 2)).unwrap();
    assert_eq!(diff.physical.lifecycle, Some(Lifecycle::Disconnected));
    assert_eq!(diff.logical.released, vec![LogicalButton::South]);

    assert!(pipeline.physical(device(1)).is_none());
    assert!(pipeline.logical(device(1)).is_none());
    assert!(pipeline.layouts_mut().get(device(1)).is_none());
}

#[test]
fn disconnect_does_not_affect_other_devices() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.set_layout(device(2), identity_layout());
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();
    pipeline.process(&press_button(device(2), 0, 2)).unwrap();

    // Só o dispositivo 1 é desconectado.
    let _ = pipeline.process(&lost(device(1), 3)).unwrap();

    assert!(pipeline.physical(device(1)).is_none());
    assert!(pipeline.logical(device(1)).is_none());
    // O dispositivo 2 permanece intacto.
    assert!(pipeline
        .physical(device(2))
        .unwrap()
        .is_pressed(ButtonId(0)));
    assert!(pipeline
        .logical(device(2))
        .unwrap()
        .is_pressed(LogicalButton::South));
    assert!(pipeline.layouts_mut().get(device(2)).is_some());
}

// --- 12. Snapshot: físico atualiza, lógico não ----------------------------

#[test]
fn snapshot_updates_physical_and_leaves_logical_empty() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();

    // Snapshot neutro: o físico é substituído (botão liberado); o lógico
    // não é reconstruído (diff vazio — limitação documentada).
    let snapshot = hydra_input::core::state::DeviceState::neutral(device(1));
    let diff = pipeline
        .process(&InputEvent::Snapshot {
            device: device(1),
            state: snapshot,
            at: Timestamp::from_nanos(2),
        })
        .unwrap();
    assert_eq!(diff.physical.released, vec![ButtonId(0)]);
    assert!(diff.logical.is_empty());
    // Físico reflete o snapshot; lógico mantém o estado anterior.
    assert!(!pipeline
        .physical(device(1))
        .unwrap()
        .is_pressed(ButtonId(0)));
    assert!(pipeline
        .logical(device(1))
        .unwrap()
        .is_pressed(LogicalButton::South));
}

// --- 13. Troca de layout com botão pressionado ----------------------------

#[test]
fn set_layout_releases_pressed_logical_buttons() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();

    // Troca de layout: reseta o estado lógico (libera South) mas NÃO toca
    // no estado físico.
    let released = pipeline.set_layout(device(1), identity_layout());
    assert_eq!(released.released, vec![LogicalButton::South]);
    assert!(!pipeline
        .logical(device(1))
        .unwrap()
        .is_pressed(LogicalButton::South));
    // Estado físico intacto.
    assert!(pipeline
        .physical(device(1))
        .unwrap()
        .is_pressed(ButtonId(0)));
}

// --- 14. Troca de layout sem estado lógico prévio -------------------------

#[test]
fn set_layout_without_prior_logical_state_returns_empty_diff() {
    let mut pipeline = Pipeline::new();
    // Nenhum estado lógico prévio.
    let released = pipeline.set_layout(device(1), identity_layout());
    assert!(released.is_empty());
    // O estado lógico passa a existir (neutro) e o layout fica registrado.
    assert!(pipeline.logical(device(1)).is_some());
    assert!(pipeline.layouts_mut().get(device(1)).is_some());
}

// --- Atomicidade transacional ---------------------------------------------

#[test]
fn invalid_physical_event_modifies_neither_state() {
    let mut pipeline = Pipeline::new();
    // Sem layout: Establish estado físico com um evento válido.
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();
    let physical_before = pipeline.physical(device(1)).unwrap().clone();

    // Evento físico inválido (eixo 2.0): rejeitado pelo ramo físico.
    let err = pipeline
        .process(&axis(device(1), 1, 2.0, 2))
        .expect_err("valor de eixo inválido deve ser rejeitado");
    assert!(matches!(err, CoreError::InvalidAxisValue { .. }));

    // Nenhum dos estados foi modificado.
    assert_eq!(pipeline.physical(device(1)).unwrap(), &physical_before);
    assert!(pipeline.logical(device(1)).is_none());
}

#[test]
fn logical_validation_failure_modifies_neither_state() {
    let mut pipeline = Pipeline::new();
    // Layout com um botão (válido) e um gatilho Inverted: um gatilho
    // físico válido (0.5) vira -0.5 logicamente — inválido em [0.0, 1.0].
    // A pré-validação lógica (antes de qualquer mutação) deve rejeitar.
    let layout = ControlLayout::from_bindings(
        &[(
            LogicalButton::South,
            ButtonBinding {
                source: ButtonId(0),
            },
        )],
        &[],
        &[(
            LogicalTrigger::Left,
            AnalogBinding {
                source: PhysicalSource::Trigger(TriggerId(0)),
                transform: AxisTransform::Inverted,
            },
        )],
    )
    .unwrap();
    pipeline.set_layout(device(1), layout);
    // Estabelece estado (botão) em ambos os ramos.
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();
    let physical_before = pipeline.physical(device(1)).unwrap().clone();
    let logical_before = pipeline.logical(device(1)).unwrap().clone();
    assert!(physical_before.is_pressed(ButtonId(0)));
    assert!(logical_before.is_pressed(LogicalButton::South));

    // Gatilho 0.5 → lógico -0.5 (inválido): rejeitado na pré-validação.
    let err = pipeline
        .process(&trigger(device(1), 0, 0.5, 2))
        .expect_err("gatilho invertido deve falhar na validação lógica");
    assert!(matches!(err, CoreError::InvalidLogicalTriggerValue { .. }));

    // Nenhum dos estados foi modificado.
    assert_eq!(pipeline.physical(device(1)).unwrap(), &physical_before);
    assert_eq!(pipeline.logical(device(1)).unwrap(), &logical_before);
    // Especificamente: o gatilho não foi registrado em nenhum ramo.
    assert!(pipeline
        .physical(device(1))
        .unwrap()
        .trigger(TriggerId(0))
        .is_none());
    assert!(pipeline
        .logical(device(1))
        .unwrap()
        .trigger(LogicalTrigger::Left)
        .is_none());
}

#[test]
fn release_without_press_is_noop_in_both_branches() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    let diff = pipeline.process(&release_button(device(1), 0, 1)).unwrap();
    assert!(diff.physical.is_empty());
    assert!(diff.logical.is_empty());
}

#[test]
fn redundant_event_produces_empty_diffs_in_both_branches() {
    let mut pipeline = Pipeline::new();
    pipeline.set_layout(device(1), identity_layout());
    pipeline.process(&press_button(device(1), 0, 1)).unwrap();
    let physical_before = pipeline.physical(device(1)).unwrap().clone();
    let logical_before = pipeline.logical(device(1)).unwrap().clone();

    // Pressionar de novo: ambos os ramos produzem diffs vazios.
    let diff = pipeline.process(&press_button(device(1), 0, 2)).unwrap();
    assert!(diff.physical.is_empty());
    assert!(diff.logical.is_empty());
    assert_eq!(pipeline.physical(device(1)).unwrap(), &physical_before);
    assert_eq!(pipeline.logical(device(1)).unwrap(), &logical_before);
}
