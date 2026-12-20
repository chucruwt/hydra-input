# Hydra Input

Gerenciamento de controles para jogos, inspirado no Steam Input, com
integração futura ao Hydra Launcher.

**Status: Fase 1 (leitura via SDL3).** Este repositório contém tipos do
núcleo, contratos (ports), o backend de **leitura real** via SDL3
(Gamepad API — detecção, identificação, botões, eixos, gatilhos e
ciclo de vida) e uma CLI de inspeção. Emulação real, remapeamento e
redução de eventos chegam em fases posteriores.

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
```

Sem a feature `sdl`, a CLI usa o backend no-op (roda sem hardware/SDL).

## Estrutura

- `src/core/` — tipos puros (dispositivos, eventos, estado, perfis).
- `src/ports/` — contratos: `DeviceSource`, `VirtualDeviceSink`,
  `Clock`, `ProfileStore`.
- `src/backends/` — adaptadores: `null` (no-op), `sdl` (**leitura real
  via SDL3**, gated por feature), `linux` (stub, gated por
  feature/plataforma).
- `src/app/` — montagem de backends (`build_source`) e associação
  `DeviceId` ↔ `VirtualHandle` com política de limpeza pós-desconexão.
- `src/cli/` — comandos `list` e `monitor` (genéricos sobre
  `DeviceSource`).

Detalhes em [`docs/architecture.md`](docs/architecture.md) e no ADR
[`docs/decisions/0005-sdl-reading-scope-and-contract.md`](docs/decisions/0005-sdl-reading-scope-and-contract.md).

## Licença

Dual: MIT ou Apache-2.0, à escolha do usuário.

- [LICENSE-MIT](LICENSE-MIT)
- [LICENSE-APACHE](LICENSE-APACHE)