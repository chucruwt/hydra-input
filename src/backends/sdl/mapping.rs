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
}
