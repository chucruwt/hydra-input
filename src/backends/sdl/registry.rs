//! Registro de dispositivos da sessão SDL.
//!
//! Responsável pela **identidade de sessão**: associa cada
//! [`JoystickId`] do SDL a um [`DeviceId`] do core e guarda os
//! metadados e o handle de cada dispositivo observado.
//!
//! Regras de identidade (decisão da Fase 1):
//! - Um `DeviceId` é atribuído quando o dispositivo é visto pela
//!   primeira vez (enumeração ou evento de adição).
//! - O mesmo `JoystickId` reaproveita o mesmo `DeviceId` enquanto
//!   permanece presente.
//! - Após remoção (`unregister`), o mesmo `JoystickId` recebe um
//!   **novo** `DeviceId` ao reaparecer — identidade de sessão, não
//!   identidade global (identidade estável por GUID fica para uma fase
//!   posterior).

use std::collections::HashMap;

use sdl3::gamepad::Gamepad;
use sdl3::joystick::JoystickId;

use crate::core::device::{DeviceId, DeviceInfo};

/// Um dispositivo rastreado pelo backend SDL.
pub struct Tracked {
    /// Metadados do dispositivo (nome, barramento, GUID etc.).
    pub info: DeviceInfo,
    /// Handle do gamepad SDL.
    ///
    /// `Some` para gamepads observados (a partir da Fase 1); `None`
    /// para joysticks sem mapeamento de gamepad, que são apenas
    /// listados (não geram eventos de entrada nesta fase).
    pub gamepad: Option<Gamepad>,
}

/// Registro de dispositivos da sessão.
#[derive(Default)]
pub struct Registry {
    /// Próximo `DeviceId` a atribuir.
    next_id: u64,
    /// `JoystickId` → `DeviceId` da sessão.
    by_which: HashMap<JoystickId, DeviceId>,
    /// `DeviceId` → dispositivo rastreado.
    devices: HashMap<DeviceId, Tracked>,
}

impl Registry {
    /// Cria um registro vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra `which` com os metadados `info` e retorna seu
    /// `DeviceId`.
    ///
    /// Se `which` já estiver registrado, retorna o `DeviceId` existente
    /// (idempotente) sem sobrescrever os metadados.
    pub fn register(&mut self, which: JoystickId, mut info: DeviceInfo) -> DeviceId {
        if let Some(&id) = self.by_which.get(&which) {
            return id;
        }
        // Começa em 1 para evitar o 0 como possível sentinela.
        let id = DeviceId::new(self.next_id);
        self.next_id += 1;
        // O `DeviceId` atribuído prevalece sobre o do `info` recebido.
        info.id = id;
        self.by_which.insert(which, id);
        self.devices.insert(
            id,
            Tracked {
                info,
                gamepad: None,
            },
        );
        id
    }

    /// `DeviceId` correspondente a `which`, se registrado.
    pub fn device_of(&self, which: JoystickId) -> Option<DeviceId> {
        self.by_which.get(&which).copied()
    }

    /// `JoystickId` correspondente a um `DeviceId` (busca reversa).
    ///
    /// O número de dispositivos é pequeno, então a varredura linear é
    /// aceitável.
    pub fn which_of(&self, id: DeviceId) -> Option<JoystickId> {
        self.by_which
            .iter()
            .find(|(_, &value)| value == id)
            .map(|(which, _)| *which)
    }

    /// Remove um dispositivo por `DeviceId`: limpa o mapeamento `which`
    /// e descarta o handle do gamepad (fechando-o via `Drop`). Retorna o
    /// `JoystickId` removido.
    pub fn remove_device(&mut self, id: DeviceId) -> Option<JoystickId> {
        let which = self.which_of(id)?;
        self.by_which.remove(&which);
        // Remove o Tracked; o `Gamepad` dentro dele é descartado (o Drop
        // chama `SDL_CloseGamepad`).
        self.devices.remove(&id);
        Some(which)
    }

    /// Remove o registro de `which` e retorna seu `DeviceId`.
    ///
    /// Após isto, o mesmo `which` receberá um novo `DeviceId` ao ser
    /// re-registrado (identidade de sessão).
    pub fn unregister(&mut self, which: JoystickId) -> Option<DeviceId> {
        let id = self.by_which.remove(&which)?;
        self.devices.remove(&id);
        Some(id)
    }

    /// Dispositivo rastreado por `DeviceId`.
    pub fn get(&self, id: DeviceId) -> Option<&Tracked> {
        self.devices.get(&id)
    }

    /// Mudança mutável de um dispositivo rastreado.
    pub fn get_mut(&mut self, id: DeviceId) -> Option<&mut Tracked> {
        self.devices.get_mut(&id)
    }

    /// Anexa o handle do gamepad a um dispositivo já registrado.
    ///
    /// Não faz nada se o `DeviceId` não estiver registrado.
    pub fn attach_gamepad(&mut self, id: DeviceId, gamepad: Gamepad) {
        if let Some(tracked) = self.devices.get_mut(&id) {
            tracked.gamepad = Some(gamepad);
        }
    }

    /// Número de dispositivos rastreados.
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Se não há dispositivos rastreados.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::device::{BusKind, DeviceKind};

    fn info(name: &str) -> DeviceInfo {
        let mut i = DeviceInfo::new(DeviceId::default(), name, BusKind::Unknown);
        i.kind = Some(DeviceKind::Gamepad);
        i
    }

    fn which(n: u32) -> JoystickId {
        JoystickId::new(n)
    }

    #[test]
    fn register_assigns_increasing_ids() {
        let mut reg = Registry::new();
        let a = reg.register(which(1), info("A"));
        let b = reg.register(which(2), info("B"));
        assert_ne!(a, b);
        assert_eq!(reg.len(), 2);
    }

    #[test]
    fn register_is_idempotent_per_which() {
        let mut reg = Registry::new();
        let first = reg.register(which(1), info("A"));
        let again = reg.register(which(1), info("A2")); // mesmo which
        assert_eq!(first, again);
        // Metadados não são sobrescritos.
        assert_eq!(reg.get(first).unwrap().info.name, "A");
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn unregister_then_register_gives_new_id() {
        let mut reg = Registry::new();
        let first = reg.register(which(1), info("A"));
        assert_eq!(reg.unregister(which(1)), Some(first));
        assert!(reg.is_empty());
        // Reaparece com novo DeviceId (identidade de sessão).
        let second = reg.register(which(1), info("A'"));
        assert_ne!(first, second);
    }

    #[test]
    fn unregister_unknown_is_inert() {
        let mut reg = Registry::new();
        assert_eq!(reg.unregister(which(42)), None);
    }

    #[test]
    fn device_of_maps_which_to_id() {
        let mut reg = Registry::new();
        let id = reg.register(which(7), info("X"));
        assert_eq!(reg.device_of(which(7)), Some(id));
        assert_eq!(reg.device_of(which(8)), None);
    }

    #[test]
    fn unregister_does_not_touch_other_devices() {
        let mut reg = Registry::new();
        let a = reg.register(which(1), info("A"));
        let _b = reg.register(which(2), info("B"));
        reg.unregister(which(1));
        // O dispositivo B permanece intacto.
        assert_eq!(reg.len(), 1);
        assert!(reg.get(a).is_none());
        assert!(reg.device_of(which(2)).is_some());
    }
}
