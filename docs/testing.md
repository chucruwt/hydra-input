# Testes sem hardware — Hydra Input

A estratégia da Fase 1 (e dos próximos ciclos) não depende de controle
físico algum:

1. **Núcleo puro.** `core/` e `ports/` não fazem I/O. Tipos e regras
   são testados com fixtures e um relógio simulado (`MockClock`).
2. **Backend no-op.** `NullSource`/`NullSink` validam os contratos sem
   tocar em `/dev/input` ou `/dev/uinput`.
3. **Joystick virtual do SDL (Fase 1).** `tests/sdl_virtual_joystick.rs`
   exercita o backend SDL de ponta a ponta (conexão, botões, eixos,
   gatilhos, `close`, reconexão, `Lost`, limpeza) usando
   `SDL_AttachVirtualJoystick` — sem hardware físico. Gated pela
   feature `sdl-tests` (= `sdl` + `sdl3/test-mode`).
4. **Stubs gateados.** O backend `linux` continua stub (compila com a
   feature `linux`, não é exercitado em runtime — real em fase
   posterior).
5. **Estado dos controles (Fase 2).** `tests/device_state.rs` valida o
   redutor (`DeviceState::apply`) e o roteador (`app::states::DeviceStates`)
   com eventos sintéticos e determinísticos: sequências, idempotência,
   múltiplos dispositivos, reconexão, desconexão, validação de valores e
   atomicidade (evento inválido e `Snapshot` inválido preservam o estado
   anterior). Sem hardware e sem backend.
6. **Controles lógicos (Fase 3).** `tests/control_layout.rs` valida a
   abstração de controles (índices estáveis/únicos, construção de
   layouts, rejeição de bindings duplicados e de fontes incompatíveis,
   determinismo e `translate` com transformações) — somente núcleo, sem
   hardware. A correspondência entre o layout canônico SDL e as
   conversões existentes é fixada por teste em `backends/sdl/mapping.rs`
   (feature `sdl`), sem alterar o runtime do backend.
7. **Pipeline de estado lógico (Fase 4).** `tests/logical_state.rs`
   valida o estado lógico (`LogicalState`/`LogicalDiff`): pressionar/
   soltar, idempotência, `-0.0 ≡ 0.0`, valores inválidos, atomicidade
   de unidade, equivalência `validate`↔`apply`, reset com liberações
   determinísticas, integridade dos índices reversos e regressão da
   tradução invertida. `tests/logical_pipeline.rs` valida o pipeline
   (`Pipeline`): com/sem layout, atualização simultânea dos ramos,
   isolamento multi-dispositivo, ciclo de vida, `Snapshot`, troca de
   layout e — de forma crítica — a **atomicidade transacional** (evento
   físico inválido e falha de validação lógica não modificam nenhum dos
   estados). Sem hardware e sem backend.
8. **Futuro (Fases 5+).** Testes de integração com loopback
   uinput↔evdev e `evemu`/`evtest`, gated pela feature `integration`
   (marcados para rodar sob demanda).

## Como rodar

```sh
cargo test                            # suite completa (sem hardware)
cargo test --features sdl,linux       # inclui compilação dos stubs Linux
cargo test --features sdl-tests -- --nocapture   # testes SDL (joystick virtual)
```

## Ressalva B: sem skip silencioso nos testes SDL

O teste de integração SDL se **autorrelata** via marcadores impressos:

- `SDL-TEST: SKIPPED — {motivo}` — a init do SDL falhou; o teste passa,
  mas de forma **explícita e reconhecida** (o motivo é impresso);
- `SDL-TEST: RUN` — o ciclo de vida completo foi verificado.

O CI roda o teste com `--nocapture` e **falha se o autorrelato
`SDL-TEST: RUN` não aparecer** (guarda anti-skip): no CI o SDL é
garantido (`libsdl3-dev`), logo skip só é aceitável localmente. Falhas
inesperadas (SDL indisponível onde é garantido, asserções quebradas)
falham o CI normalmente.

## Determinismo

- `MockClock` (em `ports/clock.rs`) só avança quando explicitamente
  comandado — testes de tempo são reprodutíveis. O teste SDL usa um
  clock compartilhado próprio e verifica que os timestamps dos eventos
  vêm do relógio **injetado** (não do relógio do sistema).
- `Timestamp` usa aritmética saturante: nenhum teste pode falhar por
  overflow de tempo.
- O `EventPump` do SDL é um singleton: o teste de integração SDL é uma
  única função de teste (cenários em sequência), evitando competição
  entre testes em paralelo.
- O estado dos controles usa `BTreeSet`/`BTreeMap`: a mesma sequência
  de eventos produz sempre o mesmo estado e os mesmos diffs
  (`tests/device_state.rs`). O estado lógico segue a mesma disciplina
  (`tests/logical_state.rs`).

## O que NÃO é testado ainda (por decisão de escopo)

- Leitura bruta de joysticks sem mapeamento de gamepad (Fase 1 só
  lista esses dispositivos — ADR 0005).
- Emulação real via uinput (fase posterior).
- Remapeamento completo, deadzones e curvas de resposta (fase posterior
  — a Fase 3 entrega apenas a abstração e a tradução de controles, ADR
  0007).
- Ressincronização do estado lógico via `Snapshot` (a Fase 4 atualiza
  apenas o ramo físico em `Snapshot` — ADR 0008).
- Comportamento em Windows (decisão em aberto — ADR 0003).