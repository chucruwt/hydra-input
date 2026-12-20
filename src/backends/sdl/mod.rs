//! Backend SDL — stub (Fase 0).
//!
//! A leitura real e o joystick virtual do SDL (para testes internos)
//! chegam em fases posteriores. Na Fase 0 este módulo serve apenas
//! para provar que a feature `sdl` e a dependência `sdl3` estão
//! corretamente isoladas e linkam.

use crate::core::device::{DeviceId, DeviceInfo};
use crate::core::error::BackendError;
use crate::core::event::InputEvent;
use crate::core::state::DeviceState;
use crate::ports::sink::{VirtualDeviceSink, VirtualDeviceSpec, VirtualHandle};
use crate::ports::source::DeviceSource;

fn not_implemented(what: &str) -> BackendError {
    BackendError::Sdl(format!("{what} chega em fase posterior (stub da Fase 0)"))
}

/// Fonte de leitura via SDL — não implementada na Fase 0.
#[derive(Debug, Default)]
pub struct SdlSource;

impl DeviceSource for SdlSource {
    type Error = BackendError;

    fn enumerate(&self) -> Result<Vec<DeviceInfo>, Self::Error> {
        Err(not_implemented("leitura via SDL"))
    }

    fn open(&mut self, _ids: &[DeviceId]) -> Result<(), Self::Error> {
        Err(not_implemented("leitura via SDL"))
    }

    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error> {
        Err(not_implemented("leitura via SDL"))
    }

    fn close(&mut self, _id: DeviceId) -> Result<(), Self::Error> {
        Err(not_implemented("leitura via SDL"))
    }
}

/// Joystick virtual do SDL — testes internos; não implementado na Fase 0.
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
