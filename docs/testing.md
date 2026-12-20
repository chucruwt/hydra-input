# Testes sem hardware — Hydra Input

A estratégia da Fase 0 (e dos próximos ciclos) não depende de controle
físico algum:

1. **Núcleo puro.** `core/` e `ports/` não fazem I/O. Tipos e regras
   são testados com fixtures e um relógio simulado (`MockClock`).
2. **Backend no-op.** `NullSource`/`NullSink` validam os contratos sem
   tocar em `/dev/input` ou `/dev/uinput`.
3. **Stubs gateados.** Os backends `sdl` e `linux` compilam (com suas
   features) mas não são exercitados em runtime — leitura real e
   emulação real chegam nas fases seguintes.
4. **Futuro (Fases 1+).** Testes de integração com loopback
   uinput↔evdev, `evemu`/`evtest` e joystick virtual do SDL, gated
   pela feature `integration` (marcados para rodar sob demanda).

## Como rodar

```sh
cargo test                            # suite completa (sem hardware)
cargo test --features sdl,linux       # inclui compilação dos stubs
```

## Determinismo

- `MockClock` (em `ports/clock.rs`) só avança quando explicitamente
  comandado — testes de tempo são reprodutíveis.
- `Timestamp` usa aritmética saturante: nenhum teste pode falhar por
  overflow de tempo.

## O que NÃO é testado ainda (por decisão de escopo)

- Leitura real de dispositivos (Fase 1).
- Emulação real via uinput (fase posterior).
- Redução de eventos e remapeamento (Fases 2–3).
- Comportamento em Windows (decisão em aberto — ADR 0003).