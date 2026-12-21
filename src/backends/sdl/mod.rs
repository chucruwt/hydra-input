//! Backend SDL — leitura de controles via SDL3 (Fase 1).
//!
//! [`SdlSource`] implementa a leitura real através da **Gamepad API** do
//! SDL3 (detecção, identificação, botões, eixos, gatilhos e ciclo de
//! vida) — ver [`source`](self::source) e o ADR 0005. O joystick virtual
//! do SDL ([`SdlVirtualSink`] abaixo) continua stub: a emulação real
//! chega em fase posterior, e o joystick virtual do SDL é usado apenas
//! nos **testes** (via o crate `sdl3` diretamente, ver
//! `tests/sdl_virtual_joystick.rs`).

use crate::core::error::BackendError;
use crate::core::state::DeviceState;
use crate::ports::sink::{VirtualDeviceSink, VirtualDeviceSpec, VirtualHandle};

mod error;
mod mapping;
mod registry;
mod source;

pub use mapping::sdl_gamepad_layout;
pub use source::SdlSource;

fn not_implemented(what: &str) -> BackendError {
    BackendError::Sdl(format!("{what} chega em fase posterior (stub da Fase 1)"))
}

/// Joystick virtual do SDL — testes internos; não implementado na Fase 1.
#[derive(Debug, Default)]
pub struct SdlVirtualSink;

impl VirtualDeviceSink for SdlVirtualSink {
    type Error = BackendError;

    fn create(&mut self, _spec: VirtualDeviceSpec) -> Result<VirtualHandle, Self::Error> {
        Err(not_implemented("joystick virtual do SDL"))
    }

    fn apply(&mut self, _handle: VirtualHandle, _state: &DeviceState) -> Result<(), Self::Error> {
        Err(not_implemented("joystick virtual do SDL"))
    }

    fn destroy(&mut self, _handle: VirtualHandle) -> Result<(), Self::Error> {
        Err(not_implemented("joystick virtual do SDL"))
    }
}
