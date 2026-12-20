//! Backend Linux — stub (Fase 0).
//!
//! A leitura de baixo nível e a emulação real via uinput chegam em
//! fases posteriores. Na Fase 0 este módulo serve apenas para provar
//! que a feature `linux` e as dependências gateadas por plataforma
//! estão corretamente isoladas.

use crate::core::device::{DeviceId, DeviceInfo};
use crate::core::error::BackendError;
use crate::core::event::InputEvent;
use crate::core::state::DeviceState;
use crate::ports::sink::{VirtualDeviceSink, VirtualDeviceSpec, VirtualHandle};
use crate::ports::source::DeviceSource;

fn not_implemented(what: &str) -> BackendError {
    BackendError::Linux(format!("{what} chega em fase posterior (stub da Fase 0)"))
}

/// Fonte de leitura de baixo nível — não implementada na Fase 0.
#[derive(Debug, Default)]
pub struct LinuxSource;

impl DeviceSource for LinuxSource {
    type Error = BackendError;

    fn enumerate(&mut self) -> Result<Vec<DeviceInfo>, Self::Error> {
        Err(not_implemented("leitura de baixo nível"))
    }

    fn open(&mut self, _ids: &[DeviceId]) -> Result<(), Self::Error> {
        Err(not_implemented("leitura de baixo nível"))
    }

    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error> {
        Err(not_implemented("leitura de baixo nível"))
    }

    fn close(&mut self, _id: DeviceId) -> Result<(), Self::Error> {
        Err(not_implemented("leitura de baixo nível"))
    }
}

/// Sink de emulação real (uinput) — não implementado na Fase 0.
#[derive(Debug, Default)]
pub struct UinputSink;

impl VirtualDeviceSink for UinputSink {
    type Error = BackendError;

    fn create(&mut self, _spec: VirtualDeviceSpec) -> Result<VirtualHandle, Self::Error> {
        Err(not_implemented("emulação via uinput"))
    }

    fn apply(&mut self, _handle: VirtualHandle, _state: &DeviceState) -> Result<(), Self::Error> {
        Err(not_implemented("emulação via uinput"))
    }

    fn destroy(&mut self, _handle: VirtualHandle) -> Result<(), Self::Error> {
        Err(not_implemented("emulação via uinput"))
    }
}
