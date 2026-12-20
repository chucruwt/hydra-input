//! Identificadores de entradas de um controle.
//!
//! Todos são índices opacos: o layout físico (qual índice corresponde
//! a qual botão/eixo/gatilho real) é definido na Fase 1, junto com os
//! backends de leitura reais. O núcleo só garante identidade e ordem.

/// Identificador de um botão.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ButtonId(pub u16);

/// Identificador de um eixo (valor normalizado em `[-1.0, 1.0]`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AxisId(pub u16);

/// Identificador de um gatilho (valor normalizado em `[0.0, 1.0]`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TriggerId(pub u16);
