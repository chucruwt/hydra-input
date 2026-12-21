//! Testes do estado lógico (Fase 4) — somente núcleo, sem hardware.
//!
//! Cobre: pressionar/soltar botões lógicos, idempotência de eventos
//! redundantes, equivalência `-0.0`/`0.0`, valores inválidos de eixos e
//! gatilhos, atomicidade (estado inalterado após falha de validação), a
//! equivalência entre `validate` e `apply`, o reset com liberações
//! determinísticas, a integridade dos índices reversos de `ControlLayout`
//! e a regressão da tradução invertida da Fase 3.

use hydra_input::core::control::{
    translate, AnalogBinding, AxisTransform, ButtonBinding, ControlChange, ControlLayout,
    GamepadBindings, LogicalAxis, LogicalButton, LogicalTrigger, PhysicalSource,
};
use hydra_input::core::device::DeviceId;
use hydra_input::core::error::CoreError;
use hydra_input::core::event::InputEvent;
use hydra_input::core::input::{AxisId, ButtonId, TriggerId};
use hydra_input::core::logical::LogicalState;

fn device() -> DeviceId {
    DeviceId::new(1)
}

fn state() -> LogicalState {
    LogicalState::neutral(device())
}

fn press(button: LogicalButton) -> ControlChange {
    ControlChange::Button {
        logical: button,
        pressed: true,
    }
}

fn release(button: LogicalButton) -> ControlChange {
    ControlChange::Button {
        logical: button,
        pressed: false,
    }
}

// --- 1. Pressionar e soltar botões lógicos --------------------------------

#[test]
fn press_and_release_buttons() {
    let mut s = state();

    let diff = s.apply(&press(LogicalButton::South)).unwrap();
    assert_eq!(diff.pressed, vec![LogicalButton::South]);
    assert!(diff.released.is_empty());
    assert!(s.is_pressed(LogicalButton::South));

    let diff = s.apply(&release(LogicalButton::South)).unwrap();
    assert_eq!(diff.released, vec![LogicalButton::South]);
    assert!(diff.pressed.is_empty());
    assert!(!s.is_pressed(LogicalButton::South));
}

// --- 2. Idempotência de eventos redundantes -------------------------------

#[test]
fn redundant_changes_produce_empty_diffs() {
    let mut s = state();
    s.apply(&press(LogicalButton::East)).unwrap();
    let before = s.clone();

    // Pressionar de novo: já pressionado → diff vazio, estado inalterado.
    let diff = s.apply(&press(LogicalButton::East)).unwrap();
    assert!(diff.is_empty());
    assert_eq!(s, before);

    // Liberar de novo (já solto): diff vazio.
    let mut s2 = state();
    let diff = s2.apply(&release(LogicalButton::West)).unwrap();
    assert!(diff.is_empty());
    assert_eq!(s2, state());
}

#[test]
fn redundant_axis_and_trigger_produce_empty_diffs() {
    let mut s = state();
    s.apply(&ControlChange::Axis {
        logical: LogicalAxis::LeftStickX,
        value: 0.5,
    })
    .unwrap();
    let before = s.clone();

    let diff = s
        .apply(&ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 0.5,
        })
        .unwrap();
    assert!(diff.is_empty());
    assert_eq!(s, before);
}

// --- 3. Comparação de -0.0 e 0.0 ------------------------------------------

#[test]
fn negative_zero_is_equivalent_to_zero() {
    let mut s = state();
    s.apply(&ControlChange::Trigger {
        logical: LogicalTrigger::Left,
        value: 0.0,
    })
    .unwrap();
    let before = s.clone();

    // -0.0 ≡ 0.0 (Fase 2): diff vazio, estado inalterado.
    let diff = s
        .apply(&ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: -0.0,
        })
        .unwrap();
    assert!(diff.is_empty());
    assert_eq!(s, before);

    // Idem para eixos.
    let mut s2 = state();
    s2.apply(&ControlChange::Axis {
        logical: LogicalAxis::LeftStickY,
        value: 0.0,
    })
    .unwrap();
    let before2 = s2.clone();
    let diff = s2
        .apply(&ControlChange::Axis {
            logical: LogicalAxis::LeftStickY,
            value: -0.0,
        })
        .unwrap();
    assert!(diff.is_empty());
    assert_eq!(s2, before2);
}

// --- 4. Valores inválidos de eixos e gatilhos -----------------------------

#[test]
fn invalid_axis_value_is_rejected() {
    let mut s = state();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.5, -1.5] {
        let err = s
            .apply(&ControlChange::Axis {
                logical: LogicalAxis::LeftStickX,
                value: bad,
            })
            .expect_err("valor de eixo inválido deve ser rejeitado");
        match err {
            CoreError::InvalidLogicalAxisValue {
                device: d,
                axis,
                value,
            } => {
                assert_eq!(d, device());
                assert_eq!(axis, LogicalAxis::LeftStickX);
                assert_eq!(value.to_bits(), bad.to_bits());
            }
            other => panic!("erro inesperado: {other}"),
        }
    }
}

#[test]
fn invalid_trigger_value_is_rejected() {
    let mut s = state();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.5, 1.5] {
        let err = s
            .apply(&ControlChange::Trigger {
                logical: LogicalTrigger::Right,
                value: bad,
            })
            .expect_err("valor de gatilho inválido deve ser rejeitado");
        match err {
            CoreError::InvalidLogicalTriggerValue {
                device: d,
                trigger,
                value,
            } => {
                assert_eq!(d, device());
                assert_eq!(trigger, LogicalTrigger::Right);
                assert_eq!(value.to_bits(), bad.to_bits());
            }
            other => panic!("erro inesperado: {other}"),
        }
    }
}

#[test]
fn axis_and_trigger_boundaries_are_accepted() {
    let mut s = state();
    // Fronteiras de eixo.
    assert!(s
        .apply(&ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 1.0
        })
        .is_ok());
    assert!(s
        .apply(&ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: -1.0
        })
        .is_ok());
    // Fronteiras de gatilho.
    assert!(s
        .apply(&ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: 0.0
        })
        .is_ok());
    assert!(s
        .apply(&ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: 1.0
        })
        .is_ok());
}

// --- 5. Estado inalterado após falha de validação -------------------------

#[test]
fn state_unchanged_after_validation_failure() {
    let mut s = state();
    s.apply(&press(LogicalButton::South)).unwrap();
    s.apply(&ControlChange::Axis {
        logical: LogicalAxis::LeftStickX,
        value: 0.25,
    })
    .unwrap();
    let before = s.clone();

    // Mudança inválida: estado integralmente preservado.
    let err = s
        .apply(&ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 2.0,
        })
        .expect_err("deve rejeitar");
    assert!(matches!(err, CoreError::InvalidLogicalAxisValue { .. }));
    assert_eq!(s, before);
}

// --- 6. Equivalência entre validate e apply -------------------------------

#[test]
fn validate_and_apply_accept_and_reject_identically() {
    let changes = [
        press(LogicalButton::South),
        release(LogicalButton::North),
        ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 0.0,
        },
        ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 1.0,
        },
        ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: -1.0,
        },
        ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 1.5,
        },
        ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: f32::NAN,
        },
        ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: 0.5,
        },
        ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: -0.5,
        },
        ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: 1.5,
        },
    ];

    for change in &changes {
        let validated = LogicalState::validate(device(), change).is_ok();
        let mut s = state();
        let applied = s.apply(change).is_ok();
        assert_eq!(
            validated, applied,
            "validate e apply devem concordar para {change:?}"
        );
    }
}

#[test]
fn validate_is_pure_and_does_not_mutate() {
    let mut s = state();
    s.apply(&press(LogicalButton::South)).unwrap();
    let before = s.clone();

    // validate não muta o estado (nem com mudança válida).
    assert!(LogicalState::validate(device(), &press(LogicalButton::East)).is_ok());
    assert_eq!(s, before);
}

// --- 7. Reset e liberações determinísticas -------------------------------

#[test]
fn reset_reports_released_buttons_in_deterministic_order() {
    let mut s = state();
    // Pressiona em ordem não determinística de inserção.
    s.apply(&press(LogicalButton::Misc2)).unwrap();
    s.apply(&press(LogicalButton::South)).unwrap();
    s.apply(&press(LogicalButton::Guide)).unwrap();
    s.apply(&ControlChange::Axis {
        logical: LogicalAxis::LeftStickX,
        value: 0.7,
    })
    .unwrap();
    s.apply(&ControlChange::Trigger {
        logical: LogicalTrigger::Left,
        value: 0.9,
    })
    .unwrap();

    let diff = s.reset();
    // Liberações em ordem determinística (ordenada pelo LogicalButton).
    assert_eq!(
        diff.released,
        vec![
            LogicalButton::South,
            LogicalButton::Guide,
            LogicalButton::Misc2
        ]
    );
    assert!(diff.pressed.is_empty());
    // Eixos e gatilhos removidos silenciosamente (sem notificação).
    assert!(diff.axes.is_empty());
    assert!(diff.triggers.is_empty());
    // Estado volta ao neutro.
    assert_eq!(s, state());
}

#[test]
fn reset_is_idempotent() {
    let mut s = state();
    s.apply(&press(LogicalButton::South)).unwrap();
    let _ = s.reset();
    let after_first = s.clone();

    // Reset sobre estado neutro: diff vazio, estado inalterado.
    let diff = s.reset();
    assert!(diff.is_empty());
    assert_eq!(s, after_first);
}

#[test]
fn reset_on_neutral_state_is_empty() {
    let mut s = state();
    let diff = s.reset();
    assert!(diff.is_empty());
    assert_eq!(s, state());
}

// --- 15. Integridade dos índices reversos ---------------------------------

#[test]
fn reverse_indices_map_each_physical_source_to_its_logical() {
    // Layout com bindings não identitários para exercitar o índice.
    let layout = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &[
            (LogicalButton::South, ButtonId(0)),
            (LogicalButton::East, ButtonId(1)),
        ],
        axes: &[(LogicalAxis::LeftStickX, AxisId(0))],
        triggers: &[(LogicalTrigger::Left, TriggerId(0))],
    })
    .unwrap();

    fn button_event(button: u16) -> InputEvent {
        InputEvent::Button {
            device: DeviceId::new(1),
            button: ButtonId(button),
            pressed: true,
            at: hydra_input::core::event::Timestamp::ZERO,
        }
    }
    fn axis_event(axis: u16, value: f32) -> InputEvent {
        InputEvent::Axis {
            device: DeviceId::new(1),
            axis: AxisId(axis),
            value,
            at: hydra_input::core::event::Timestamp::ZERO,
        }
    }
    fn trigger_event(trigger: u16, value: f32) -> InputEvent {
        InputEvent::Trigger {
            device: DeviceId::new(1),
            trigger: TriggerId(trigger),
            value,
            at: hydra_input::core::event::Timestamp::ZERO,
        }
    }

    // Cada fonte física mapeada traduz para seu controle lógico.
    assert_eq!(
        translate(&button_event(0), &layout),
        Some(ControlChange::Button {
            logical: LogicalButton::South,
            pressed: true
        })
    );
    assert_eq!(
        translate(&button_event(1), &layout),
        Some(ControlChange::Button {
            logical: LogicalButton::East,
            pressed: true
        })
    );
    assert_eq!(
        translate(&axis_event(0, 0.5), &layout),
        Some(ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 0.5
        })
    );
    assert_eq!(
        translate(&trigger_event(0, 1.0), &layout),
        Some(ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: 1.0
        })
    );

    // Fontes não mapeadas traduzem para None (índice reverso completo).
    assert_eq!(translate(&button_event(9), &layout), None);
    assert_eq!(translate(&axis_event(9, 0.5), &layout), None);
    assert_eq!(translate(&trigger_event(9, 0.5), &layout), None);
}

// --- 16. Regressão da tradução invertida (Fase 3) -------------------------

#[test]
fn inverted_translation_regression() {
    let inverted = ControlLayout::from_bindings(
        &[],
        &[(
            LogicalAxis::LeftStickX,
            AnalogBinding {
                source: PhysicalSource::Axis(AxisId(0)),
                transform: AxisTransform::Inverted,
            },
        )],
        &[],
    )
    .unwrap();

    let event = InputEvent::Axis {
        device: DeviceId::new(1),
        axis: AxisId(0),
        value: 0.5,
        at: hydra_input::core::event::Timestamp::ZERO,
    };
    assert_eq!(
        translate(&event, &inverted),
        Some(ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: -0.5
        })
    );
}

// --- Garantias gerais ------------------------------------------------------

#[test]
fn neutral_state_is_empty_and_owned() {
    let s = state();
    assert_eq!(s.device(), device());
    assert!(!s.is_pressed(LogicalButton::South));
    assert_eq!(s.axis(LogicalAxis::LeftStickX), None);
    assert_eq!(s.trigger(LogicalTrigger::Left), None);
}

#[test]
fn button_binding_has_no_transform_field() {
    // Garantia de tipo da Fase 3: ButtonBinding só tem `source`.
    let b = ButtonBinding {
        source: ButtonId(3),
    };
    assert_eq!(b.source, ButtonId(3));
}
