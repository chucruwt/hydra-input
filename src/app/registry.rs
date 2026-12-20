//! Associação entre dispositivos físicos e dispositivos virtuais.
//!
//! Garantia da Fase 0: a desconexão de um dispositivo limpa o seu
//! estado e afeta **somente** o dispositivo virtual correspondente.
//! Isso é garantido pela associação 1:1 em [`VirtualBindings`] e pela
//! política [`VirtualBindings::release`].

use std::collections::HashMap;

use crate::core::device::DeviceId;
use crate::ports::sink::VirtualHandle;

/// Associação 1:1 entre dispositivo físico e dispositivo virtual.
///
/// Cada [`DeviceId`] físico mapeia para, no máximo, um
/// [`VirtualHandle`] (o dispositivo virtual que o emula).
/// Reassociar o mesmo dispositivo substitui a associação anterior e
/// retorna o handle antigo — o chamador deve destruí-lo antes de
/// aplicar o novo.
#[derive(Debug, Default)]
pub struct VirtualBindings {
    bindings: HashMap<DeviceId, VirtualHandle>,
}

impl VirtualBindings {
    /// Cria um registro vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Associa `device` a `handle`.
    ///
    /// Se o dispositivo já tinha associação, retorna o handle antigo
    /// (o chamador deve destruí-lo antes de aplicar o novo).
    pub fn bind(&mut self, device: DeviceId, handle: VirtualHandle) -> Option<VirtualHandle> {
        self.bindings.insert(device, handle)
    }

    /// Retorna o handle virtual associado a `device`.
    pub fn handle_of(&self, device: DeviceId) -> Option<VirtualHandle> {
        self.bindings.get(&device).copied()
    }

    /// Política de limpeza pós-desconexão.
    ///
    /// Remove a associação do dispositivo e indica o que a aplicação
    /// deve fazer:
    ///
    /// - [`DisconnectCleanup::DestroyVirtual`]: o dispositivo tinha par
    ///   virtual — destruir o par (o que limpa também o estado que ele
    ///   carregava) e remover a entrada de estado do dispositivo
    ///   físico;
    /// - [`DisconnectCleanup::NoVirtualDevice`]: o dispositivo não tinha
    ///   par virtual — apenas remover sua entrada de estado.
    ///
    /// As associações dos demais dispositivos não são tocadas.
    pub fn release(&mut self, device: DeviceId) -> DisconnectCleanup {
        match self.bindings.remove(&device) {
            Some(handle) => DisconnectCleanup::DestroyVirtual(handle),
            None => DisconnectCleanup::NoVirtualDevice,
        }
    }

    /// Número de associações atuais.
    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    /// Se não há associações.
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }
}

/// Ação a executar quando um dispositivo físico é desconectado
/// (esperadamente ou inesperadamente).
#[derive(Debug, PartialEq, Eq)]
pub enum DisconnectCleanup {
    /// Destruir o dispositivo virtual correspondente (e limpar seu
    /// estado).
    DestroyVirtual(VirtualHandle),
    /// O dispositivo não tinha par virtual.
    NoVirtualDevice,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(n: u64) -> DeviceId {
        DeviceId::new(n)
    }

    fn handle(n: u64) -> VirtualHandle {
        VirtualHandle(n)
    }

    #[test]
    fn disconnect_affects_only_its_own_device() {
        let mut bindings = VirtualBindings::new();
        bindings.bind(device(1), handle(10));
        bindings.bind(device(2), handle(20));

        // Dispositivo 1 desconecta: apenas o par dele é afetado.
        assert_eq!(
            bindings.release(device(1)),
            DisconnectCleanup::DestroyVirtual(handle(10))
        );
        assert_eq!(bindings.handle_of(device(2)), Some(handle(20)));

        // Dispositivo 2 ainda pode ser liberado normalmente.
        assert_eq!(
            bindings.release(device(2)),
            DisconnectCleanup::DestroyVirtual(handle(20))
        );
        assert!(bindings.is_empty());
    }

    #[test]
    fn disconnect_of_unknown_device_is_inert() {
        let mut bindings = VirtualBindings::new();
        assert_eq!(
            bindings.release(device(42)),
            DisconnectCleanup::NoVirtualDevice
        );
    }

    #[test]
    fn rebind_returns_old_handle() {
        let mut bindings = VirtualBindings::new();
        assert_eq!(bindings.bind(device(1), handle(10)), None);
        assert_eq!(bindings.bind(device(1), handle(11)), Some(handle(10)));
        assert_eq!(bindings.handle_of(device(1)), Some(handle(11)));
        assert_eq!(bindings.len(), 1);
    }
}
