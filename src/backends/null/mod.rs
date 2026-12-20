//! Backend no-op: o único backend funcional da Fase 0.
//!
//! Serve para validar os contratos, permitir que a CLI rode sem
//! hardware e servir de base para os testes.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::core::device::{DeviceId, DeviceInfo};
use crate::core::error::BackendError;
use crate::core::event::InputEvent;
use crate::core::state::DeviceState;
use crate::ports::sink::{VirtualDeviceSink, VirtualDeviceSpec, VirtualHandle};
use crate::ports::source::DeviceSource;

/// Fonte no-op: sempre retorna listas vazias.
#[derive(Debug, Default)]
pub struct NullSource {
    open_ids: Vec<DeviceId>,
}

impl NullSource {
    /// Dispositivos atualmente "abertos" para observação.
    ///
    /// Exposto para testes e inspeção; a CLI não depende disso.
    pub fn open_ids(&self) -> &[DeviceId] {
        &self.open_ids
    }
}

impl DeviceSource for NullSource {
    type Error = BackendError;

    fn enumerate(&mut self) -> Result<Vec<DeviceInfo>, Self::Error> {
        Ok(Vec::new())
    }

    fn open(&mut self, ids: &[DeviceId]) -> Result<(), Self::Error> {
        for id in ids {
            if !self.open_ids.contains(id) {
                self.open_ids.push(*id);
            }
        }
        tracing::debug!(count = ids.len(), "null source: open");
        Ok(())
    }

    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error> {
        Ok(Vec::new())
    }

    fn close(&mut self, id: DeviceId) -> Result<(), Self::Error> {
        self.open_ids.retain(|known| *known != id);
        tracing::debug!(id = id.raw(), "null source: close");
        Ok(())
    }
}

/// Sink no-op: aceita tudo e inventa handles.
#[derive(Debug, Default)]
pub struct NullSink {
    next_handle: AtomicU64,
}

impl VirtualDeviceSink for NullSink {
    type Error = BackendError;

    fn create(&mut self, spec: VirtualDeviceSpec) -> Result<VirtualHandle, Self::Error> {
        let handle = VirtualHandle(self.next_handle.fetch_add(1, Ordering::Relaxed) + 1);
        tracing::debug!(name = %spec.name, handle = handle.0, "null sink: create");
        Ok(handle)
    }

    fn apply(&mut self, handle: VirtualHandle, _state: &DeviceState) -> Result<(), Self::Error> {
        tracing::debug!(handle = handle.0, "null sink: apply");
        Ok(())
    }

    fn destroy(&mut self, handle: VirtualHandle) -> Result<(), Self::Error> {
        tracing::debug!(handle = handle.0, "null sink: destroy");
        Ok(())
    }
}
