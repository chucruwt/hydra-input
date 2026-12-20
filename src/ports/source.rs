use crate::core::device::{DeviceId, DeviceInfo};
use crate::core::event::InputEvent;

/// Fonte de eventos de dispositivos (físicos ou virtuais).
///
/// Uma única fonte pode observar **vários dispositivos
/// simultaneamente**; cada [`InputEvent`] emitido identifica o
/// dispositivo que o produziu. Desconexões (esperadas ou inesperadas)
/// chegam como eventos de ciclo de vida, não como erros.
pub trait DeviceSource {
    /// Erro nativo desta fonte.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Enumera os dispositivos atualmente visíveis.
    fn enumerate(&self) -> Result<Vec<DeviceInfo>, Self::Error>;

    /// Passa a observar os dispositivos informados (vários de uma vez).
    fn open(&mut self, ids: &[DeviceId]) -> Result<(), Self::Error>;

    /// Drena os eventos pendentes **sem bloquear** (entradas e ciclo de
    /// vida). Retorna lote vazio se não há nada pendente.
    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error>;

    /// Deixa de observar um dispositivo (desconexão esperada).
    fn close(&mut self, id: DeviceId) -> Result<(), Self::Error>;
}
