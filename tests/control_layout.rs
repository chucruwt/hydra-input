//! Testes da abstração de controles lógicos (Fase 3).
//!
//! Somente núcleo: sem SDL, sem hardware, determinístico. Cobre
//! estabilidade/unicidade dos índices, construção de layouts
//! (`identity_for_gamepad`/`from_bindings`), rejeição explícita de
//! bindings duplicados e fontes incompatíveis, determinismo e a
//! tradução pura `translate` (incl. `Inverted` e ausência de binding).

use hydra_input::core::control::{
    translate, AnalogBinding, AxisTransform, ButtonBinding, ControlChange, ControlLayout,
    GamepadBindings, LogicalAxis, LogicalButton, LogicalTrigger, PhysicalSource,
};
use hydra_input::core::error::CoreError;
use hydra_input::core::event::{InputEvent, Timestamp};
use hydra_input::core::input::{AxisId, ButtonId, TriggerId};

fn button_event(button: u16, pressed: bool) -> InputEvent {
    InputEvent::Button {
        device: hydra_input::core::device::DeviceId::new(1),
        button: ButtonId(button),
        pressed,
        at: Timestamp::ZERO,
    }
}

fn axis_event(axis: u16, value: f32) -> InputEvent {
    InputEvent::Axis {
        device: hydra_input::core::device::DeviceId::new(1),
        axis: AxisId(axis),
        value,
        at: Timestamp::ZERO,
    }
}

fn trigger_event(trigger: u16, value: f32) -> InputEvent {
    InputEvent::Trigger {
        device: hydra_input::core::device::DeviceId::new(1),
        trigger: TriggerId(trigger),
        value,
        at: Timestamp::ZERO,
    }
}

// --- Índices lógicos -----------------------------------------------------

#[test]
fn logical_indices_are_unique_and_stable() {
    let buttons = [
        LogicalButton::South,
        LogicalButton::East,
        LogicalButton::West,
        LogicalButton::North,
        LogicalButton::Back,
        LogicalButton::Guide,
        LogicalButton::Start,
        LogicalButton::LeftStick,
        LogicalButton::RightStick,
        LogicalButton::LeftShoulder,
        LogicalButton::RightShoulder,
        LogicalButton::DpadUp,
        LogicalButton::DpadDown,
        LogicalButton::DpadLeft,
        LogicalButton::DpadRight,
        LogicalButton::Misc1,
        LogicalButton::Misc2,
        LogicalButton::Misc3,
        LogicalButton::Misc4,
        LogicalButton::Misc5,
        LogicalButton::Misc6,
    ];
    let mut seen = std::collections::BTreeSet::new();
    for (i, b) in buttons.iter().enumerate() {
        assert_eq!(b.index() as usize, i, "índice estável e ordenado");
        assert!(seen.insert(b.index()), "índice duplicado: {b:?}");
    }

    let axes = [
        LogicalAxis::LeftStickX,
        LogicalAxis::LeftStickY,
        LogicalAxis::RightStickX,
        LogicalAxis::RightStickY,
    ];
    for (i, a) in axes.iter().enumerate() {
        assert_eq!(a.index() as usize, i);
    }

    let triggers = [LogicalTrigger::Left, LogicalTrigger::Right];
    for (i, t) in triggers.iter().enumerate() {
        assert_eq!(t.index() as usize, i);
    }
}

// --- Construção de layouts -------------------------------------------------

fn sample_bindings() -> GamepadBindings<'static> {
    GamepadBindings {
        buttons: &[
            (LogicalButton::South, ButtonId(0)),
            (LogicalButton::East, ButtonId(1)),
        ],
        axes: &[(LogicalAxis::LeftStickX, AxisId(0))],
        triggers: &[(LogicalTrigger::Left, TriggerId(0))],
    }
}

#[test]
fn identity_for_gamepad_builds_exact_bindings() {
    let layout = ControlLayout::identity_for_gamepad(sample_bindings()).unwrap();

    assert_eq!(
        layout.button(LogicalButton::South),
        Some(&ButtonBinding {
            source: ButtonId(0)
        })
    );
    assert_eq!(
        layout.button(LogicalButton::East),
        Some(&ButtonBinding {
            source: ButtonId(1)
        })
    );
    assert_eq!(layout.button(LogicalButton::West), None);
    assert_eq!(
        layout.axis(LogicalAxis::LeftStickX),
        Some(&AnalogBinding {
            source: PhysicalSource::Axis(AxisId(0)),
            transform: AxisTransform::Normal,
        })
    );
    assert_eq!(
        layout.trigger(LogicalTrigger::Left),
        Some(&AnalogBinding {
            source: PhysicalSource::Trigger(TriggerId(0)),
            transform: AxisTransform::Normal,
        })
    );
}

#[test]
fn duplicate_logical_key_is_rejected() {
    let buttons = [
        (LogicalButton::South, ButtonId(0)),
        (LogicalButton::South, ButtonId(1)), // mesmo controle lógico
    ];
    let err = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &buttons,
        axes: &[],
        triggers: &[],
    })
    .expect_err("chave lógica duplicada deve ser rejeitada");
    assert!(
        matches!(err, CoreError::DuplicateBinding { .. }),
        "veio {err}"
    );
}

#[test]
fn duplicate_physical_source_is_rejected() {
    // Mesmo ButtonId para dois botões lógicos.
    let buttons = [
        (LogicalButton::South, ButtonId(0)),
        (LogicalButton::East, ButtonId(0)),
    ];
    let err = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &buttons,
        axes: &[],
        triggers: &[],
    })
    .expect_err("fonte física duplicada deve ser rejeitada");
    assert!(
        matches!(err, CoreError::DuplicateBinding { .. }),
        "veio {err}"
    );

    // Mesmo AxisId para dois eixos lógicos.
    let axes = [
        (LogicalAxis::LeftStickX, AxisId(2)),
        (LogicalAxis::LeftStickY, AxisId(2)),
    ];
    let err = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &[],
        axes: &axes,
        triggers: &[],
    })
    .expect_err("fonte física duplicada deve ser rejeitada");
    assert!(
        matches!(err, CoreError::DuplicateBinding { .. }),
        "veio {err}"
    );
}

#[test]
fn cross_category_source_mismatch_is_rejected() {
    // Fonte Trigger em binding de eixo lógico: incompatível por categoria.
    let axes = [(
        LogicalAxis::LeftStickX,
        AnalogBinding {
            source: PhysicalSource::Trigger(TriggerId(0)),
            transform: AxisTransform::Normal,
        },
    )];
    let err = ControlLayout::from_bindings(&[], &axes, &[])
        .expect_err("fonte de outra categoria deve ser rejeitada");
    assert!(
        matches!(err, CoreError::InvalidBindingSource { .. }),
        "veio {err}"
    );

    // Fonte Axis em binding de gatilho lógico: idem.
    let triggers = [(
        LogicalTrigger::Left,
        AnalogBinding {
            source: PhysicalSource::Axis(AxisId(0)),
            transform: AxisTransform::Normal,
        },
    )];
    let err = ControlLayout::from_bindings(&[], &[], &triggers)
        .expect_err("fonte de outra categoria deve ser rejeitada");
    assert!(
        matches!(err, CoreError::InvalidBindingSource { .. }),
        "veio {err}"
    );
}

#[test]
fn layout_equality_is_deterministic() {
    // Mesmas associações em ordens de entrada diferentes produzem
    // layouts iguais (BTreeMap normaliza a ordem).
    let a = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &[
            (LogicalButton::South, ButtonId(0)),
            (LogicalButton::East, ButtonId(1)),
        ],
        axes: &[],
        triggers: &[],
    })
    .unwrap();
    let b = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &[
            (LogicalButton::East, ButtonId(1)),
            (LogicalButton::South, ButtonId(0)),
        ],
        axes: &[],
        triggers: &[],
    })
    .unwrap();
    assert_eq!(a, b);
}

// --- translate -------------------------------------------------------------

#[test]
fn translate_button_press_and_release() {
    let layout = ControlLayout::identity_for_gamepad(sample_bindings()).unwrap();

    assert_eq!(
        translate(&button_event(0, true), &layout),
        Some(ControlChange::Button {
            logical: LogicalButton::South,
            pressed: true,
        })
    );
    assert_eq!(
        translate(&button_event(0, false), &layout),
        Some(ControlChange::Button {
            logical: LogicalButton::South,
            pressed: false,
        })
    );
    // Botão sem binding: None (nunca pânico).
    assert_eq!(translate(&button_event(9, true), &layout), None);
}

#[test]
fn translate_axis_applies_transforms() {
    let layout = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &[],
        axes: &[(LogicalAxis::LeftStickX, AxisId(0))],
        triggers: &[],
    })
    .unwrap();

    // Normal: valor inalterado.
    assert_eq!(
        translate(&axis_event(0, 0.5), &layout),
        Some(ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: 0.5,
        })
    );

    // Inverted: valor negado.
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
    assert_eq!(
        translate(&axis_event(0, 0.5), &inverted),
        Some(ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: -0.5,
        })
    );
    // Coerente com a Fase 2: -0.0 ≡ 0.0 (inverter 0.0 não muda nada).
    assert_eq!(
        translate(&axis_event(0, 0.0), &inverted),
        Some(ControlChange::Axis {
            logical: LogicalAxis::LeftStickX,
            value: -0.0,
        })
    );

    // Eixo sem binding: None.
    assert_eq!(translate(&axis_event(7, 0.5), &layout), None);
}

#[test]
fn translate_trigger_and_category_isolation() {
    let layout = ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &[],
        axes: &[],
        triggers: &[(LogicalTrigger::Left, TriggerId(0))],
    })
    .unwrap();

    assert_eq!(
        translate(&trigger_event(0, 1.0), &layout),
        Some(ControlChange::Trigger {
            logical: LogicalTrigger::Left,
            value: 1.0,
        })
    );
    // Gatilho sem binding: None.
    assert_eq!(translate(&trigger_event(1, 0.5), &layout), None);
    // Evento Axis não casa com binding de gatilho (e vice-versa):
    // correspondência estritamente por categoria.
    assert_eq!(translate(&axis_event(0, 0.5), &layout), None);
}

#[test]
fn translate_lifecycle_events_have_no_logical_change() {
    let layout = ControlLayout::identity_for_gamepad(sample_bindings()).unwrap();
    let device = hydra_input::core::device::DeviceId::new(1);

    assert_eq!(
        translate(
            &InputEvent::Connected {
                device,
                at: Timestamp::ZERO
            },
            &layout
        ),
        None
    );
    assert_eq!(
        translate(
            &InputEvent::Disconnected {
                device,
                at: Timestamp::ZERO
            },
            &layout
        ),
        None
    );
    assert_eq!(
        translate(
            &InputEvent::Lost {
                device,
                at: Timestamp::ZERO
            },
            &layout
        ),
        None
    );
}
