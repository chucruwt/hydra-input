# ADR 0004 — Pacote único até a Fase 7

## Status

Aceita (2026-12-20).

## Contexto

A arquitetura original propunha quatro crates. A decisão foi manter a
estrutura enxuta: um único pacote Rust (lib + bin) na Fase 0.

## Decisão

Um módulo já dá encapsulamento, visibilidade e testes. Um crate
separado só adiciona valor real quando há pelo menos uma destas
condições:

1. **Tempo de build** — crate estável que não recompila com o resto.
2. **Dependências conflitantes** — backends que exigem features ou
   versões incompatíveis.
3. **Publicação independente** — API consumida por terceiros.
4. **Reuso externo** — outro projeto precisa consumir só o núcleo.
5. **Isolamento de `unsafe`/plataforma** — FFI separado do núcleo puro.

Nenhuma condição se aplica à Fase 0.

## Gatilho para separar em crates

**Fase 7 — integração com o Hydra Launcher.** Quando o Launcher consumir
o núcleo publicamente (condições 3 e 4), o núcleo será extraído para um
crate `hydra-input-core` próprio, e backends de plataforma que
exigirem isolamento (condição 2, ex.: backend Windows) poderão virar
crates separados.

## Consequências

- Fase 0: `src/lib.rs` + `src/main.rs` no mesmo pacote.
- Migrar módulo → crate depois é barato; antecipar é caro.
- Este gatilho deve ser reavaliado quando a Fase 7 chegar.