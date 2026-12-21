# Hydra Input

Gerenciamento de controles para jogos, inspirado no Steam Input, com
integração futura ao Hydra Launcher.

**Status: Fase 3 (abstração de controles).** Este repositório contém
tipos do núcleo, contratos (ports), o backend de **leitura real** via
SDL3 (Gamepad API — detecção, identificação, botões, eixos, gatilhos e
ciclo de vida), o **redutor de estado** (`DeviceState` → `StateDiff`) e
a **abstração lógica de controles** (`LogicalButton`/`LogicalAxis`/
`LogicalTrigger`, `ControlLayout`, `translate` — sem dependência de
plataforma), além de uma CLI de inspeção. Remapeamento completo,
emulação real e integração com o Hydra Launcher chegam em fases
posteriores.

## Build

O build padrão é mínimo — nenhuma dependência de plataforma é ativada
automaticamente:

```sh
cargo build                          # build mínimo (default)
cargo build --no-default-features    # idem, explícito
cargo build --features sdl           # leitura real via SDL3 (requer libs SDL3 do sistema)
cargo build --features linux         # somente Linux (evdev + uinput; stub até a Fase 4)
```

A feature `linux` só funciona em Linux. Fora do Linux, o build falha
com uma mensagem explícita (ver `build.rs`).

### Dependências de sistema (Linux/Debian)

Para a feature `sdl`:

```sh
sudo apt-get install -y libsdl3-dev pkg-config
```

## Testes

```sh
cargo test                                  # suite completa (sem hardware)
cargo test --features sdl-tests -- --nocapture   # testes SDL com joystick virtual
```

Os testes SDL usam o **joystick virtual do SDL3** (sem hardware
físico). Se a init do SDL falhar, o teste se auto-relata com
`SDL-TEST: SKIPPED — {motivo}` (skip explícito, nunca silencioso); o CI
exige execução real (`SDL-TEST: RUN`). Ver [`docs/testing.md`](docs/testing.md).

## CLI

```sh
cargo run --features sdl -- list              # lista dispositivos detectados
cargo run --features sdl -- monitor           # monitora continuamente (Ctrl-C para sair)
cargo run --features sdl -- monitor --once    # drena os eventos pendentes uma vez
cargo run --features sdl -- monitor --duration 10   # monitora por 10 segundos
cargo run --features sdl -- monitor --state   # imprime transições de estado (redutor do núcleo)
```

Sem a feature `sdl`, a CLI usa o backend no-op (roda sem hardware/SDL).

## Estrutura

- `src/core/` — tipos puros (dispositivos, eventos, estado, controles
  lógicos, perfis).
- `src/ports/` — contratos: `DeviceSource`, `VirtualDeviceSink`,
  `Clock`, `ProfileStore`.
- `src/backends/` — adaptadores: `null` (no-op), `sdl` (**leitura real
  via SDL3**, gated por feature), `linux` (stub, gated por
  feature/plataforma).
- `src/app/` — montagem de backends (`build_source`), associação
  `DeviceId` ↔ `VirtualHandle` com política de limpeza pós-desconexão e
  mapa `DeviceId` → `DeviceState` com roteamento de eventos (`states`).
- `src/cli/` — comandos `list` e `monitor` (genéricos sobre
  `DeviceSource`).

Detalhes em [`docs/architecture.md`](docs/architecture.md) e nos ADRs
[`0005`](docs/decisions/0005-sdl-reading-scope-and-contract.md) (leitura
SDL), [`0006`](docs/decisions/0006-device-state-and-diff.md) (estado e
diff) e [`0007`](docs/decisions/0007-control-mapping-foundation.md)
(controles lógicos).

## Licença

Dual: MIT ou Apache-2.0, à escolha do usuário.

- [LICENSE-MIT](LICENSE-MIT)
- [LICENSE-APACHE](LICENSE-APACHE)