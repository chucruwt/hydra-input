use std::sync::atomic::{AtomicI64, Ordering};

use crate::core::event::Timestamp;

/// Fonte de tempo monotônico.
///
/// A aplicação usa este trait em vez de relógios diretos, para que os
/// testes sejam determinísticos (ver [`MockClock`]).
pub trait Clock: Send + Sync {
    /// Instante atual.
    fn now(&self) -> Timestamp;
}

/// Relógio determinístico para testes.
///
/// O tempo só avança quando [`advance`](MockClock::advance) ou
/// [`set`](MockClock::set) é chamado explicitamente — nunca depende
/// do relógio do sistema.
#[derive(Debug, Default)]
pub struct MockClock {
    nanos: AtomicI64,
}

// `AtomicI64` não implementa `Clone`; clonamos o instante atual.
impl Clone for MockClock {
    fn clone(&self) -> Self {
        Self {
            nanos: AtomicI64::new(self.nanos.load(Ordering::Relaxed)),
        }
    }
}

impl MockClock {
    /// Cria um relógio no instante informado.
    pub fn new(start: Timestamp) -> Self {
        Self {
            nanos: AtomicI64::new(start.as_nanos()),
        }
    }

    /// Avança o tempo em `nanos` nanossegundos (com saturação).
    pub fn advance(&self, nanos: i64) {
        let current = Timestamp::from_nanos(self.nanos.load(Ordering::Relaxed));
        self.nanos
            .store(current.checked_add(nanos).as_nanos(), Ordering::Relaxed);
    }

    /// Define o instante atual.
    pub fn set(&self, ts: Timestamp) {
        self.nanos.store(ts.as_nanos(), Ordering::Relaxed);
    }
}

impl Clock for MockClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_nanos(self.nanos.load(Ordering::Relaxed))
    }
}
