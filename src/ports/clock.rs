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

/// Relógio de sistema: tempo monotônico a partir de `Instant::now()`.
///
/// Implementação "de produção" de [`Clock`]: usa o relógio monotônico
/// do sistema (`std::time::Instant`), que nunca regride. Para testes
/// determinísticos prefira [`MockClock`].
#[derive(Debug)]
pub struct SystemClock {
    origin: std::time::Instant,
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemClock {
    /// Cria um relógio de sistema com origem no instante atual.
    pub fn new() -> Self {
        Self {
            origin: std::time::Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        let elapsed = self.origin.elapsed();
        let nanos = u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX);
        Timestamp::from_nanos(i64::try_from(nanos).unwrap_or(i64::MAX))
    }
}
