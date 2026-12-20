//! Montagem dos backends.
//!
//! Na Fase 0 o único backend funcional é o `null`. Os backends gated
//! por feature (`sdl`, `linux`) são stubs e serão conectados aqui em
//! fases posteriores.

use crate::backends::null::{NullSink, NullSource};

/// Conjunto de backends no-op (o único conjunto funcional na Fase 0).
#[derive(Debug, Default)]
pub struct NullBackend {
    /// Fonte no-op.
    pub source: NullSource,
    /// Sink no-op.
    pub sink: NullSink,
}

/// Cria o conjunto de backends no-op.
pub fn null_backend() -> NullBackend {
    NullBackend::default()
}
