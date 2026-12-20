use crate::core::device::{DeviceId, DeviceInfo};
use crate::core::event::InputEvent;

/// Fonte de eventos de dispositivos (físicos ou virtuais).
///
/// Uma única fonte pode observar **vários dispositivos
/// simultaneamente**; cada [`InputEvent`] emitido identifica o
/// dispositivo que o produziu. Desconexões (esperadas ou inesperadas)
/// chegam como eventos de ciclo de vida, não como erros.
///
/// ## Modelo de descoberta (Fase 1)
///
/// Backends orientados a eventos (ex.: SDL) descobrem dispositivos de
/// duas formas complementares:
///
/// - [`enumerate`](DeviceSource::enumerate) faz uma **varredura
///   imediata** e registra os dispositivos visíveis (atribuindo-lhes
///   `DeviceId`); é uma consulta de instantâneo, não emite eventos.
/// - [`poll_events`](DeviceSource::poll_events) entrega as **mudanças**
///   desde a última drenagem (adições como `Connected`, remoções como
///   `Lost`, entradas e ciclo de vida). Dispositivos vistos em eventos
///   mas ainda não registrados são registrados automaticamente.
///
/// [`open`](DeviceSource::open) é o caminho imperativo alternativo:
/// garante a observação de `DeviceId`s específicos (útil para pré-abrir
/// dispositivos obtidos via [`enumerate`](DeviceSource::enumerate)).
pub trait DeviceSource {
    /// Erro nativo desta fonte.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Enumera os dispositivos atualmente visíveis.
    ///
    /// Faz uma varredura imediata e **registra** os dispositivos
    /// encontrados (atribuindo `DeviceId` estáveis de sessão). Chamar
    /// novamente é idempotente: dispositivos já conhecidos mantêm o
    /// mesmo `DeviceId`. Não emite eventos de ciclo de vida.
    fn enumerate(&mut self) -> Result<Vec<DeviceInfo>, Self::Error>;

    /// Passa a observar os dispositivos informados (vários de uma vez).
    ///
    /// Garante que os `DeviceId`s listados estejam observados (abrindo
    /// seus handles, quando o backend exigir). `DeviceId`s desconhecidos
    /// são **ignorados** (não são erro): podem ser anunciados mais tarde
    /// por [`poll_events`](DeviceSource::poll_events). Idempotente.
    fn open(&mut self, ids: &[DeviceId]) -> Result<(), Self::Error>;

    /// Drena os eventos pendentes **sem bloquear** (entradas e ciclo de
    /// vida). Retorna lote vazio se não há nada pendente.
    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error>;

    /// Deixa de observar um dispositivo (desconexão esperada).
    ///
    /// Libera o dispositivo e enfileira um
    /// [`InputEvent::Disconnected`](crate::core::event::InputEvent::Disconnected),
    /// entregue na próxima [`poll_events`](DeviceSource::poll_events).
    fn close(&mut self, id: DeviceId) -> Result<(), Self::Error>;
}

/// Encaminha [`DeviceSource`] para tipos-box/refs mutáveis, permitindo
/// usar `Box<dyn DeviceSource>` e `&mut T` onde o trait é esperado.
impl<T: DeviceSource + ?Sized> DeviceSource for Box<T> {
    type Error = T::Error;

    fn enumerate(&mut self) -> Result<Vec<DeviceInfo>, Self::Error> {
        T::enumerate(self)
    }

    fn open(&mut self, ids: &[DeviceId]) -> Result<(), Self::Error> {
        T::open(self, ids)
    }

    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error> {
        T::poll_events(self)
    }

    fn close(&mut self, id: DeviceId) -> Result<(), Self::Error> {
        T::close(self, id)
    }
}

impl<T: DeviceSource + ?Sized> DeviceSource for &mut T {
    type Error = T::Error;

    fn enumerate(&mut self) -> Result<Vec<DeviceInfo>, Self::Error> {
        T::enumerate(self)
    }

    fn open(&mut self, ids: &[DeviceId]) -> Result<(), Self::Error> {
        T::open(self, ids)
    }

    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error> {
        T::poll_events(self)
    }

    fn close(&mut self, id: DeviceId) -> Result<(), Self::Error> {
        T::close(self, id)
    }
}
