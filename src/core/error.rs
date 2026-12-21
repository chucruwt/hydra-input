use thiserror::Error;

use crate::core::control::{LogicalAxis, LogicalTrigger};
use crate::core::device::DeviceId;
use crate::core::input::{AxisId, TriggerId};

/// Erros originados pelo núcleo (tipos e regras puras).
#[derive(Debug, Error)]
pub enum CoreError {
    /// Perfil inválido ou incompatível.
    #[error("perfil inválido: {0}")]
    InvalidProfile(String),

    /// Um evento pertencente a outro dispositivo foi aplicado a um
    /// estado. Rejeição explícita (nunca silenciosa): o estado não é
    /// modificado.
    #[error("evento do dispositivo {event:?} recebido pelo estado do dispositivo {state:?}")]
    DeviceMismatch {
        /// Dispositivo dono do estado.
        state: DeviceId,
        /// Dispositivo dono do evento.
        event: DeviceId,
    },

    /// Valor de eixo inválido: não finito (`NaN`/infinito) ou fora de
    /// `[-1.0, 1.0]`. O estado não é modificado.
    #[error(
        "valor de eixo inválido: dispositivo {device:?}, eixo {axis:?} recebeu {value} (esperado finito em [-1.0, 1.0])"
    )]
    InvalidAxisValue {
        /// Dispositivo de origem do valor.
        device: DeviceId,
        /// Eixo afetado.
        axis: AxisId,
        /// Valor recebido.
        value: f32,
    },

    /// Valor de gatilho inválido: não finito (`NaN`/infinito) ou fora
    /// de `[0.0, 1.0]`. O estado não é modificado.
    #[error(
        "valor de gatilho inválido: dispositivo {device:?}, gatilho {trigger:?} recebeu {value} (esperado finito em [0.0, 1.0])"
    )]
    InvalidTriggerValue {
        /// Dispositivo de origem do valor.
        device: DeviceId,
        /// Gatilho afetado.
        trigger: TriggerId,
        /// Valor recebido.
        value: f32,
    },

    /// Binding duplicado em um layout de controles: o mesmo controle
    /// lógico (ou a mesma fonte física na mesma categoria) foi
    /// associado duas vezes. Rejeição explícita — nunca sobrescrita
    /// silenciosa (Fase 3, ADR 0007).
    #[error("binding duplicado: {detail}")]
    DuplicateBinding {
        /// Descrição da duplicação.
        detail: String,
    },

    /// Binding com fonte física incompatível com a categoria do
    /// controle (ex.: fonte `Trigger` num binding de eixo lógico).
    /// Rejeição explícita (Fase 3, ADR 0007).
    #[error("fonte incompatível com a categoria do controle: {detail}")]
    InvalidBindingSource {
        /// Descrição da incompatibilidade.
        detail: String,
    },

    /// Valor de eixo **lógico** inválido: não finito (`NaN`/infinito) ou
    /// fora de `[-1.0, 1.0]`. O estado lógico não é modificado. Variante
    /// lógica da Fase 4 (ADR 0008), distinta da variante física
    /// (`InvalidAxisValue`), que permanece intacta.
    #[error(
        "valor de eixo lógico inválido: dispositivo {device:?}, eixo {axis:?} recebeu {value} (esperado finito em [-1.0, 1.0])"
    )]
    InvalidLogicalAxisValue {
        /// Dispositivo de origem do valor.
        device: DeviceId,
        /// Eixo lógico afetado.
        axis: LogicalAxis,
        /// Valor recebido.
        value: f32,
    },

    /// Valor de gatilho **lógico** inválido: não finito (`NaN`/infinito)
    /// ou fora de `[0.0, 1.0]`. O estado lógico não é modificado. Variante
    /// lógica da Fase 4 (ADR 0008), distinta da variante física
    /// (`InvalidTriggerValue`), que permanece intacta.
    #[error(
        "valor de gatilho lógico inválido: dispositivo {device:?}, gatilho {trigger:?} recebeu {value} (esperado finito em [0.0, 1.0])"
    )]
    InvalidLogicalTriggerValue {
        /// Dispositivo de origem do valor.
        device: DeviceId,
        /// Gatilho lógico afetado.
        trigger: LogicalTrigger,
        /// Valor recebido.
        value: f32,
    },
}

/// Erros reportados pelos backends.
///
/// Cada backend tem erros nativos próprios; esta enum os unifica para
/// que a aplicação trate qualquer backend por um único tipo. As
/// variantes são gateadas por feature/plataforma: apenas backends
/// habilitados aparecem na enum.
#[derive(Debug, Error)]
pub enum BackendError {
    /// Backend no-op (testes, plataformas sem suporte).
    #[error("backend nulo: {0}")]
    Null(String),

    /// Backend SDL (leitura e joystick virtual interno).
    #[cfg(feature = "sdl")]
    #[error("backend SDL: {0}")]
    Sdl(String),

    /// Backend Linux (leitura de baixo nível e emulação real).
    #[cfg(all(feature = "linux", target_os = "linux"))]
    #[error("backend Linux: {0}")]
    Linux(String),
}
