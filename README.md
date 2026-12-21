<div align="center">

# 🐍 Hydra Input 🎮

**Gerenciamento de controles para jogos, inspirado no Steam Input**<br>
Escrito em Rust 🦀, com integração futura ao Hydra Launcher.

[![CI](https://github.com/chucruwt/hydra-input/actions/workflows/ci.yml/badge.svg)](https://github.com/chucruwt/hydra-input/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange?logo=rust)
![Licença](https://img.shields.io/badge/licen%C3%A7a-MIT%20OR%20Apache--2.0-blue)
![Status](https://img.shields.io/badge/status-Fase%204-yellow)

[Recursos](#-recursos) • [Começando](#-começando) • [CLI](#️-cli) • [Arquitetura](#️-arquitetura) • [Testes](#-testes) • [Roadmap](#️-roadmap)

</div>

---

> [!WARNING]
> 🚧 **Projeto em desenvolvimento inicial.** Hoje o Hydra Input **lê e inspeciona** controles. Ele ainda **não remapeia nem emula** dispositivos.

## ✨ Recursos

| | Recurso | Descrição |
|---|---|---|
| 🔌 | **Leitura real via SDL3** | Detecção, identificação, botões, sticks, gatilhos e ciclo de vida pela Gamepad API |
| 🧠 | **Redutor de estado** | `DeviceState` → `StateDiff`, reportando só mudanças reais |
| 🎯 | **Controles lógicos** | `South`, `LeftStickX`, gatilhos etc., independentes dos índices físicos |
| 🔀 | **Pipeline duplo** | Estados físico e lógico a partir do mesmo evento, com atomicidade transacional |
| 👥 | **Vários controles** | Estado isolado por dispositivo |
| 🖥️ | **CLI de inspeção** | Liste e monitore controles pelo terminal |
| 🧪 | **Testes sem hardware** | Joystick virtual do SDL3, sem precisar de controle físico |

## 🚀 Começando

### 📋 Pré-requisitos

- 🦀 [Rust](https://rustup.rs/) via `rustup` (a toolchain **1.100.1** é fixada em `rust-toolchain.toml`)
- 🎮 Para a leitura real: bibliotecas **SDL3** do sistema

No Debian 13 (o ambiente usado no CI):

```sh
sudo apt-get install -y build-essential libsdl3-dev pkg-config
```

### 📦 Instalação

```sh
git clone https://github.com/chucruwt/hydra-input.git
cd hydra-input
cargo build --features sdl
```

Conecte um controle e rode:

```sh
cargo run --features sdl -- list
```

### 🧩 Features

| Feature | O que ativa | Plataforma |
|---|---|---|
| *(padrão)* | Núcleo, contratos, backend no-op e CLI | Todas |
| `sdl` | Leitura real via SDL3 | Requer SDL3 |
| `sdl-tests` | Testes com joystick virtual | Requer SDL3 |
| `linux` | Dependências `evdev`/`input-linux` (backend ainda é um *stub*) | 🐧 Somente Linux |
| `integration` | Reservada para testes com dispositivos reais | Ainda sem uso |

> [!NOTE]
> Sem a feature `sdl`, a CLI usa o backend no-op: ela roda, mas não detecta nenhum controle.

## 🕹️ CLI

| Comando | O que faz |
|---|---|
| `list` | 📄 Lista os dispositivos detectados |
| `monitor` | 👀 Monitora os eventos até `Ctrl-C` |
| `monitor --once` | ⚡ Lê os eventos pendentes uma vez |
| `monitor --duration 10` | ⏱️ Monitora por 10 segundos |
| `monitor --state` | 🔧 Mostra transições do estado físico |
| `monitor --logical` | 🎯 Mostra mudanças do estado lógico |

As opções `--state` e `--logical` podem ser combinadas:

```sh
cargo run --features sdl -- monitor --state --logical
```

## 🏗️ Arquitetura

Arquitetura hexagonal (*ports & adapters*): um **núcleo puro**, sem I/O nem código de plataforma, cercado por contratos e adaptadores.

```mermaid
flowchart LR
    A[🎮 Controle] --> B[SDL3]
    B --> C[InputEvent]
    C --> D[DeviceState]
    C --> E[translate + ControlLayout]
    D --> F[StateDiff<br/>ramo físico]
    E --> G[LogicalState]
    G --> H[LogicalDiff<br/>ramo lógico]
```

```text
src/
├── 🧠 core/       tipos e regras puras (unsafe proibido)
├── 🔗 ports/      contratos: DeviceSource, VirtualDeviceSink, Clock, ProfileStore
├── 🔌 backends/   null, sdl (leitura real) e linux (stub)
├── ⚙️ app/        estados, layouts e pipeline
└── 🖥️ cli/        comandos list e monitor
```

📚 Saiba mais em [`docs/architecture.md`](docs/architecture.md) e nas [decisões de arquitetura (ADRs)](docs/decisions).

## 🧪 Testes

```sh
cargo test                                        # suíte sem hardware
cargo test --features sdl-tests -- --nocapture    # SDL com joystick virtual
```

Se o SDL não inicializar, o teste avisa com `SDL-TEST: SKIPPED — {motivo}`. No CI, a execução real (`SDL-TEST: RUN`) é obrigatória. Detalhes em [`docs/testing.md`](docs/testing.md).

## 🗺️ Roadmap

- [x] 🧱 Fundação: tipos do núcleo e contratos
- [x] 🔌 Fase 1: leitura via SDL3
- [x] 🧠 Fase 2: estado físico e diffs
- [x] 🎯 Fase 3: abstração de controles
- [x] 🔀 Fase 4: pipeline de estado lógico
- [ ] 💾 Perfis por jogo e layouts personalizados
- [ ] 🔁 Remapeamento, *deadzones* e curvas de resposta
- [ ] 👻 Emulação via `uinput` no Linux
- [ ] 🐉 Fase 7: integração com o Hydra Launcher
- [ ] 🪟 Emulação no Windows ([em aberto](docs/decisions/0003-windows-emulation-open.md))

## 🤝 Contribuindo

Contribuições são bem-vindas! Antes de abrir um *pull request*, rode:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

💡 Mudanças nos contratos (`ports`) precisam de um ADR e de testes de contrato. `core/` e `ports/` não podem depender de crates de backend.

## 📄 Licença

Licença dupla, à sua escolha: [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE).

---

<div align="center">

Feito com 🦀 e ☕ para quem gosta de jogar do seu jeito 🎮

</div>