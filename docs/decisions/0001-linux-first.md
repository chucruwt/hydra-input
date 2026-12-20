# ADR 0001 — Linux primeiro

## Status

Aceita (2026-12-20).

## Contexto

O desenvolvedor usa Linux (ThinkPad T495, Ryzen 5 PRO 3500U, 8 GB de
RAM). O hardware de teste disponível é limitado e não há controle
físico no momento. Windows deve ser suportado no futuro, mas não é a
plataforma de referência inicial.

## Decisão

Linux é a plataforma prioritária da primeira versão. A arquitetura é
preparada para Windows desde o início (contratos plugáveis, gates por
feature/plataforma), mas nenhuma decisão de emulação no Windows é
tomada nesta fase.

## Consequências

- CI e testes de integração priorizam Linux.
- Backends específicos de plataforma ficam gated por feature + target.
- Windows entra como backend com degradação graciosa, sem assumir
  solução definitiva de emulação (ver ADR 0003).