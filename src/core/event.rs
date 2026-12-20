use crate::core::device::DeviceId;
use crate::core::input::{AxisId, ButtonId, TriggerId};
use crate::core::state::DeviceState;

/// Tempo monotônico, em nanossegundos, a partir de uma origem arbitrária.
///
/// Não é relógio de parede ("wall-clock"): nunca regride e é imune a
/// ajustes do relógio do sistema. A origem é definida por cada
/// implementação de [`Clock`](crate::ports::clock::Clock).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Ord, PartialOrd, Hash)]
pub struct Timestamp {
    nanos: i64,
}

impl Timestamp {
    /// Origem do tempo.
    pub const ZERO: Self = Self { nanos: 0 };

    /// Cria um timestamp a partir de nanossegundos.
    pub const fn from_nanos(nanos: i64) -> Self {
        Self { nanos }
    }

    /// Nanossegundos desde a origem.
    pub const fn as_nanos(self) -> i64 {
        self.nanos
    }

    /// Soma com saturação: em overflow retorna `i64::MAX` (ou `i64::MIN`
    /// para overflow negativo). Nunca entra em pânico.
    pub const fn checked_add(self, nanos: i64) -> Self {
        match self.nanos.checked_add(nanos) {
            Some(value) => Self { nanos: value },
            None if nanos > 0 => Self { nanos: i64::MAX },
            None => Self { nanos: i64::MIN },
        }
    }

    /// Diferença em nanossegundos até `other` (satura em vez de
    /// estourar).
    pub const fn saturating_sub(self, other: Self) -> i64 {
        self.nanos.saturating_sub(other.nanos)
    }
}

/// Um evento originado por um dispositivo específico.
///
/// Todas as variantes carregam o `device` de origem: um único fluxo de
/// eventos pode agregar vários dispositivos conectados simultaneamente,
/// sem ambiguidade sobre quem produziu cada evento.
#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    /// Botão pressionado ou solto.
    Button {
        /// Dispositivo de origem.
        device: DeviceId,
        /// Botão afetado.
        button: ButtonId,
        /// `true` ao pressionar, `false` ao soltar.
        pressed: bool,
        /// Instante do evento.
        at: Timestamp,
    },
    /// Movimento de eixo; valor normalizado em `[-1.0, 1.0]`.
    Axis {
        /// Dispositivo de origem.
        device: DeviceId,
        /// Eixo afetado.
        axis: AxisId,
        /// Novo valor do eixo.
        value: f32,
        /// Instante do evento.
        at: Timestamp,
    },
    /// Movimento de gatilho; valor normalizado em `[0.0, 1.0]`.
    Trigger {
        /// Dispositivo de origem.
        device: DeviceId,
        /// Gatilho afetado.
        trigger: TriggerId,
        /// Novo valor do gatilho.
        value: f32,
        /// Instante do evento.
        at: Timestamp,
    },
    /// Dispositivo conectado (ou reconectado).
    Connected {
        /// Dispositivo de origem.
        device: DeviceId,
        /// Instante do evento.
        at: Timestamp,
    },
    /// Desconexão esperada (fechamento explícito via
    /// [`close`](crate::ports::source::DeviceSource::close)).
    Disconnected {
        /// Dispositivo de origem.
        device: DeviceId,
        /// Instante do evento.
        at: Timestamp,
    },
    /// Desconexão inesperada (cabo removido, Bluetooth caiu, dispositivo
    /// desapareceu). Distinta de [`InputEvent::Disconnected`] para que a
    /// política de reconexão possa tratá-las de forma diferente.
    Lost {
        /// Dispositivo de origem.
        device: DeviceId,
        /// Instante do evento.
        at: Timestamp,
    },
    /// Ressincronização de estado (ex.: após reconexão): o estado
    /// completo e atual do dispositivo.
    Snapshot {
        /// Dispositivo de origem.
        device: DeviceId,
        /// Estado atual do dispositivo.
        state: DeviceState,
        /// Instante do evento.
        at: Timestamp,
    },
}

impl InputEvent {
    /// Dispositivo de origem do evento.
    ///
    /// Todas as variantes carregam o `device`; este acessor evita
    /// repetir o `match` em quem roteia eventos (redutor de estado).
    pub fn device(&self) -> DeviceId {
        match self {
            Self::Button { device, .. }
            | Self::Axis { device, .. }
            | Self::Trigger { device, .. }
            | Self::Connected { device, .. }
            | Self::Disconnected { device, .. }
            | Self::Lost { device, .. }
            | Self::Snapshot { device, .. } => *device,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_add_saturates_instead_of_panicking() {
        let max = Timestamp::from_nanos(i64::MAX);
        assert_eq!(max.checked_add(1), Timestamp::from_nanos(i64::MAX));

        let min = Timestamp::from_nanos(i64::MIN);
        assert_eq!(min.checked_add(-1), Timestamp::from_nanos(i64::MIN));
    }

    #[test]
    fn ordering_and_difference() {
        let earlier = Timestamp::from_nanos(10);
        let later = Timestamp::from_nanos(20);
        assert!(earlier < later);
        assert_eq!(later.saturating_sub(earlier), 10);
        assert_eq!(earlier.saturating_sub(later), -10);
    }
}
