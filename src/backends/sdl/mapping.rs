//! Conversões SDL → core: o **layout físico** da Fase 1.
//!
//! O núcleo trata `ButtonId`/`AxisId`/`TriggerId` como índices opacos;
//! este módulo define a composição concreta para o backend SDL, usando
//! os índices canônicos da Gamepad API do SDL3:
//!
//! - **Botões** (`ButtonId`): o índice do botão SDL (0 = South … 25 =
//!   MISC6). Conversão direta, sem remapeamento.
//! - **Sticks** (`AxisId`): o índice do eixo SDL (0 = LeftX, 1 = LeftY,
//!   2 = RightX, 3 = RightY). Valor normalizado em `[-1.0, 1.0]`.
//! - **Gatilhos** (`TriggerId`): compacto (0 = Left, 1 = Right). Valor
//!   normalizado em `[0.0, 1.0]`.
//!
//! Isto é mapeamento **1:1** (identidade de índices), não remapeamento
//! nem redução — ambos chegam em fases posteriores.

use sdl3::gamepad::{Axis, Button};

use crate::core::control::{
    ControlLayout, GamepadBindings, LogicalAxis, LogicalButton, LogicalTrigger,
};
use crate::core::error::CoreError;
use crate::core::input::{AxisId, ButtonId, TriggerId};

/// Resultado da conversão de um movimento de eixo SDL.
///
/// Um eixo SDL pode ser um *stick* (vira [`AxisId`](crate::core::input::AxisId))
/// ou um *gatilho* (vira [`TriggerId`](crate::core::input::TriggerId)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AxisConversion {
    /// Stick analógico: eixo do core + valor em `[-1.0, 1.0]`.
    Axis { axis: AxisId, value: f32 },
    /// Gatilho: gatilho do core + valor em `[0.0, 1.0]`.
    Trigger { trigger: TriggerId, value: f32 },
}

/// Converte um índice de botão SDL no `ButtonId` do core.
///
/// Convenção: o `ButtonId` é o próprio índice do botão SDL (South = 0).
pub const fn button_id(button: Button) -> ButtonId {
    ButtonId(button as i32 as u16)
}

/// Converte um movimento de eixo SDL no par (identificador, valor
/// normalizado) do core.
///
/// - Sticks (LeftX/LeftY/RightX/RightY) → [`AxisConversion::Axis`],
///   valor normalizado em `[-1.0, 1.0]`.
/// - Gatilhos (TriggerLeft/TriggerRight) → [`AxisConversion::Trigger`],
///   valor normalizado em `[0.0, 1.0]`.
pub const fn axis_conversion(axis: Axis, raw: i16) -> Option<AxisConversion> {
    match axis {
        Axis::LeftX | Axis::LeftY | Axis::RightX | Axis::RightY => Some(AxisConversion::Axis {
            axis: AxisId(axis as i32 as u16),
            value: normalize_axis(raw),
        }),
        Axis::TriggerLeft => Some(AxisConversion::Trigger {
            trigger: TriggerId(0),
            value: normalize_trigger(raw),
        }),
        Axis::TriggerRight => Some(AxisConversion::Trigger {
            trigger: TriggerId(1),
            value: normalize_trigger(raw),
        }),
    }
}

/// Normaliza um eixo stick de `[-32768, 32767]` para `[-1.0, 1.0]`.
///
/// Divisor `32767` (`i16::MAX`) com clamp: `-32768` satura em `-1.0`,
/// `32767` mapeia em `1.0`, `0` em `0.0`.
pub const fn normalize_axis(raw: i16) -> f32 {
    let value = raw as f32 / 32767.0;
    if value < -1.0 {
        -1.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

/// Normaliza um gatilho de `[0, 32767]` para `[0.0, 1.0]`.
///
/// Valores negativos (alguns dispositivos reportam gatilhos em faixa
/// cheia) são saturados em `0.0`; `32767` mapeia em `1.0`.
pub const fn normalize_trigger(raw: i16) -> f32 {
    let positive = if raw < 0 { 0 } else { raw };
    let value = positive as f32 / 32767.0;
    if value > 1.0 {
        1.0
    } else {
        value
    }
}

/// Tabela de botões do layout canônico do backend SDL: cada botão
/// lógico do núcleo recebe o índice físico produzido por
/// [`button_id`](button_id) (reuso direto da conversão existente).
static SDL_BUTTON_BINDINGS: [(LogicalButton, ButtonId); 21] = [
    (LogicalButton::South, button_id(Button::South)),
    (LogicalButton::East, button_id(Button::East)),
    (LogicalButton::West, button_id(Button::West)),
    (LogicalButton::North, button_id(Button::North)),
    (LogicalButton::Back, button_id(Button::Back)),
    (LogicalButton::Guide, button_id(Button::Guide)),
    (LogicalButton::Start, button_id(Button::Start)),
    (LogicalButton::LeftStick, button_id(Button::LeftStick)),
    (LogicalButton::RightStick, button_id(Button::RightStick)),
    (LogicalButton::LeftShoulder, button_id(Button::LeftShoulder)),
    (
        LogicalButton::RightShoulder,
        button_id(Button::RightShoulder),
    ),
    (LogicalButton::DpadUp, button_id(Button::DPadUp)),
    (LogicalButton::DpadDown, button_id(Button::DPadDown)),
    (LogicalButton::DpadLeft, button_id(Button::DPadLeft)),
    (LogicalButton::DpadRight, button_id(Button::DPadRight)),
    (LogicalButton::Misc1, button_id(Button::Misc1)),
    (LogicalButton::Misc2, button_id(Button::Misc2)),
    (LogicalButton::Misc3, button_id(Button::Misc3)),
    (LogicalButton::Misc4, button_id(Button::Misc4)),
    (LogicalButton::Misc5, button_id(Button::Misc5)),
    (LogicalButton::Misc6, button_id(Button::Misc6)),
];

/// Tabela de eixos (sticks) do layout canônico: os índices coincidem
/// com os produzidos por [`axis_conversion`](axis_conversion) para os
/// sticks (a correspondência é fixada por teste — ver
/// `sdl_layout_matches_existing_conversions`).
static SDL_AXIS_BINDINGS: [(LogicalAxis, AxisId); 4] = [
    (LogicalAxis::LeftStickX, AxisId(0)),
    (LogicalAxis::LeftStickY, AxisId(1)),
    (LogicalAxis::RightStickX, AxisId(2)),
    (LogicalAxis::RightStickY, AxisId(3)),
];

/// Tabela de gatilhos do layout canônico: os índices coincidem com os
/// produzidos por [`axis_conversion`](axis_conversion) para
/// `TriggerLeft`/`TriggerRight` (correspondência fixada por teste).
static SDL_TRIGGER_BINDINGS: [(LogicalTrigger, TriggerId); 2] = [
    (LogicalTrigger::Left, TriggerId(0)),
    (LogicalTrigger::Right, TriggerId(1)),
];

/// Layout canônico do gamepad SDL, expresso em controles lógicos do
/// núcleo (Fase 3 — aditivo; **não** altera o comportamento de runtime
/// do backend: as conversões existentes seguem sendo as únicas usadas
/// no caminho de eventos).
///
/// Os identificadores físicos são os índices canônicos da Gamepad API
/// do SDL3 (ADR 0005 §5). Bindings duplicados são rejeitados com
/// [`CoreError::DuplicateBinding`] (política da Fase 3).
pub fn sdl_gamepad_layout() -> Result<ControlLayout, CoreError> {
    ControlLayout::identity_for_gamepad(GamepadBindings {
        buttons: &SDL_BUTTON_BINDINGS,
        axes: &SDL_AXIS_BINDINGS,
        triggers: &SDL_TRIGGER_BINDINGS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_ids_use_sdl_indices() {
        // South = 0 (índice SDL canônico).
        assert_eq!(button_id(Button::South), ButtonId(0));
        assert_eq!(button_id(Button::East), ButtonId(1));
        // Guide = 5.
        assert_eq!(button_id(Button::Guide), ButtonId(5));
    }

    #[test]
    fn axis_normalization_boundaries() {
        assert_eq!(normalize_axis(-32768), -1.0); // satura
        assert_eq!(normalize_axis(0), 0.0);
        assert_eq!(normalize_axis(32767), 1.0);
        // Dentro da faixa: proporcional.
        let mid = normalize_axis(16384);
        assert!(mid > 0.49 && mid < 0.51, "metade ≈ 0.5, veio {mid}");
    }

    #[test]
    fn trigger_normalization_boundaries() {
        assert_eq!(normalize_trigger(0), 0.0);
        assert_eq!(normalize_trigger(32767), 1.0);
        // Negativo (faixa cheia) satura em 0.
        assert_eq!(normalize_trigger(-32768), 0.0);
        assert_eq!(normalize_trigger(-1), 0.0);
    }

    #[test]
    fn sticks_become_axes_and_triggers_become_triggers() {
        match axis_conversion(Axis::LeftX, 32767) {
            Some(AxisConversion::Axis { axis, value }) => {
                assert_eq!(axis, AxisId(0)); // LeftX = índice 0
                assert_eq!(value, 1.0);
            }
            other => panic!("LeftX deveria virar Axis, veio {other:?}"),
        }
        match axis_conversion(Axis::RightY, -32768) {
            Some(AxisConversion::Axis { axis, value }) => {
                assert_eq!(axis, AxisId(3)); // RightY = índice 3
                assert_eq!(value, -1.0);
            }
            other => panic!("RightY deveria virar Axis, veio {other:?}"),
        }
        match axis_conversion(Axis::TriggerLeft, 32767) {
            Some(AxisConversion::Trigger { trigger, value }) => {
                assert_eq!(trigger, TriggerId(0));
                assert_eq!(value, 1.0);
            }
            other => panic!("TriggerLeft deveria virar Trigger, veio {other:?}"),
        }
        match axis_conversion(Axis::TriggerRight, 0) {
            Some(AxisConversion::Trigger { trigger, value }) => {
                assert_eq!(trigger, TriggerId(1));
                assert_eq!(value, 0.0);
            }
            other => panic!("TriggerRight deveria virar Trigger, veio {other:?}"),
        }
    }

    #[test]
    fn axis_and_trigger_ids_do_not_collide() {
        // AxisId e TriggerId são tipos distintos; ainda assim, o layout
        // usa índices compactos e distintos para gatilhos.
        let left = axis_conversion(Axis::TriggerLeft, 100);
        let right = axis_conversion(Axis::TriggerRight, 100);
        assert_ne!(left, right);
    }

    #[test]
    fn sdl_layout_matches_existing_conversions() {
        // Garanteria da Fase 3: a tabela do layout canônico coincide com
        // as funções de conversão existentes (sem duplicar regras — as
        // regras continuam em button_id/axis_conversion; a tabela é
        // dados fixados por este teste).
        use crate::core::control::PhysicalSource;

        let layout = sdl_gamepad_layout().expect("layout canônico válido");

        // Botões: a tabela coincide com button_id.
        let button_cases: &[(LogicalButton, Button)] = &[
            (LogicalButton::South, Button::South),
            (LogicalButton::East, Button::East),
            (LogicalButton::Guide, Button::Guide),
            (LogicalButton::DpadUp, Button::DPadUp),
            (LogicalButton::Misc6, Button::Misc6),
        ];
        for &(logical, sdl_button) in button_cases {
            let binding = layout.button(logical).expect("botão presente no layout");
            assert_eq!(binding.source, button_id(sdl_button));
        }

        // Sticks: a tabela coincide com axis_conversion.
        let stick_cases: &[(LogicalAxis, Axis)] = &[
            (LogicalAxis::LeftStickX, Axis::LeftX),
            (LogicalAxis::LeftStickY, Axis::LeftY),
            (LogicalAxis::RightStickX, Axis::RightX),
            (LogicalAxis::RightStickY, Axis::RightY),
        ];
        for &(logical, sdl_axis) in stick_cases {
            let binding = layout.axis(logical).expect("eixo presente no layout");
            match axis_conversion(sdl_axis, 0) {
                Some(AxisConversion::Axis { axis, .. }) => {
                    assert_eq!(binding.source, PhysicalSource::Axis(axis));
                }
                other => panic!("{sdl_axis:?} deveria ser stick, veio {other:?}"),
            }
        }

        // Gatilhos: a tabela coincide com axis_conversion.
        let trigger_cases: &[(LogicalTrigger, Axis)] = &[
            (LogicalTrigger::Left, Axis::TriggerLeft),
            (LogicalTrigger::Right, Axis::TriggerRight),
        ];
        for &(logical, sdl_axis) in trigger_cases {
            let binding = layout.trigger(logical).expect("gatilho presente no layout");
            match axis_conversion(sdl_axis, 0) {
                Some(AxisConversion::Trigger { trigger, .. }) => {
                    assert_eq!(binding.source, PhysicalSource::Trigger(trigger));
                }
                other => panic!("{sdl_axis:?} deveria ser gatilho, veio {other:?}"),
            }
        }
    }
}
