# Hydra Input

Gerenciamento de controles para jogos, inspirado no Steam Input, com
integração futura ao Hydra Launcher.

**Status: Fase 0 (fundação).** Este repositório contém tipos do núcleo,
contratos (ports), um backend no-op e uma CLI de inspeção. Não há ainda
leitura real de controles, emulação ou remapeamento.

## Build

O build padrão é mínimo — nenhuma dependência de plataforma é ativada
automaticamente:

```sh
cargo build                          # build mínimo (default)
cargo build --no-default-features    # idem, explícito
cargo build --features sdl           # requer libs SDL3 do sistema
cargo build --features linux         # somente Linux (evdev + uinput)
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
cargo test
```

Todos os testes rodam sem hardware: o núcleo é puro, os backends
gateados são stubs e o backend `null` valida os contratos. Ver
[`docs/testing.md`](docs/testing.md).

## CLI

```sh
cargo run -- list       # lista dispositivos (vazio na Fase 0)
cargo run -- monitor    # imprime eventos pendentes uma vez
```

## Estrutura

- `src/core/` — tipos puros (dispositivos, eventos, estado, perfis).
- `src/ports/` — contratos: `DeviceSource`, `VirtualDeviceSink`,
  `Clock`, `ProfileStore`.
- `src/backends/` — adaptadores: `null` (funcional), `sdl` e `linux`
  (stubs, gated por feature/plataforma).
- `src/app/` — montagem de backends e associação
  `DeviceId` ↔ `VirtualHandle` com política de limpeza pós-desconexão.
- `src/cli/` — comandos `list` e `monitor`.

Detalhes em [`docs/architecture.md`](docs/architecture.md).

## Licença

Dual: MIT ou Apache-2.0, à escolha do usuário.

- [LICENSE-MIT](LICENSE-MIT)
- [LICENSE-APACHE](LICENSE-APACHE)