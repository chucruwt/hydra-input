# Arquitetura — Hydra Input (Fase 0)

## Visão geral

Arquitetura hexagonal (ports & adapters): um **núcleo puro** (tipos e
regras, sem I/O e sem plataforma) cercado por **contratos** (traits) e
**adaptadores** de plataforma. O núcleo só conhece os contratos; nunca
um backend.

```
fonte física (futuro: SDL/evdev)
   └─> InputEvent (com DeviceId e Timestamp)
        └─> [núcleo] estado por dispositivo + (futuro) remapeamento
             └─> VirtualDeviceSink.apply  (futuro: uinput no Linux)
```

Na Fase 0 apenas os **contratos e tipos** existem; a cadeia acima será
preenchida nas fases 1–4.

## Módulos

| Módulo | Responsabilidade | `unsafe` |
|---|---|---|
| `src/core/` | Tipos puros: `DeviceId`, `DeviceInfo`, `InputEvent`, `Timestamp`, `DeviceState`, `Mapping`, `ConfigProfile`, erros | proibido (`forbid`) |
| `src/ports/` | Contratos: `DeviceSource`, `VirtualDeviceSink`, `Clock`, `ProfileStore`; tipos `VirtualDeviceSpec`, `VirtualHandle` | proibido (`forbid`) |
| `src/backends/null/` | Backend no-op (testes, CLI sem hardware) — único funcional na Fase 0 | permitido |
| `src/backends/sdl/` | Stub gated por feature `sdl` | permitido |
| `src/backends/linux/` | Stub gated por feature `linux` + target Linux | permitido |
| `src/app/` | Montagem de backends; associação `DeviceId` ↔ `VirtualHandle` | permitido |
| `src/cli/` | Comandos `list`/`monitor` | permitido |

`#![forbid(unsafe_code)]` vale para `core/` e `ports/` (atributo interno
nos `mod.rs`). Adaptadores podem usar `unsafe` quando inevitável (FFI),
sem impor a restrição indiscriminadamente.

## Features e plataformas

| Feature | Ativa | Plataforma |
|---|---|---|
| (default, vazia) | nada além do núcleo + ports + null + CLI | todas |
| `sdl` | crate `sdl3` (leitura + joystick virtual p/ testes) | todas |
| `linux` | crates `evdev`, `input-linux` (futuros backends reais) | somente Linux |
| `integration` | testes que tocam dispositivos reais (reservado) | conforme backend |

As dependências `linux` estão em `[target.'cfg(target_os = "linux")']`,
e os módulos de backend correspondentes em
`#[cfg(all(feature = "linux", target_os = "linux"))]`. Como o sistema
de features do Cargo não expressa "feature só funciona na plataforma
Y", o `build.rs` emite um **erro explícito** quando `--features linux`
é usado fora do Linux.

## Múltiplos dispositivos e desconexões

- Todo `InputEvent` carrega o `DeviceId` de origem.
- Eventos de ciclo de vida: `Connected`, `Disconnected` (esperada),
  `Lost` (inesperada), `Snapshot` (ressincronização).
- O estado é rastreado **por dispositivo** (`DeviceState` individual);
  não existe estado global achatado.
- `app::registry::VirtualBindings` mantém a associação 1:1 entre
  `DeviceId` físico e `VirtualHandle` virtual.
- Política de limpeza (`VirtualBindings::release`): na desconexão, a
  associação é removida e o par virtual é destruído
  (`DisconnectCleanup::DestroyVirtual`) — afetando **somente** aquele
  dispositivo; os demais não são tocados. Estado volta a
  `DeviceState::neutral()` como ponto de reset.

## Quando separar em crates

Fase 0 usa **um único pacote** (lib + bin). A separação em workspace
multi-crate fica gateada na **Fase 7** (integração com Hydra Launcher),
quando haverá consumidores externos do núcleo — gatilho documentado em
`docs/decisions/0004-single-crate-until-fase7.md`.

## Emulação no Windows (em aberto)

Decisão 0003: ViGEmBus **não** é assumido como solução definitiva. A
arquitetura só exige que `VirtualDeviceSink` seja plugável; alternativas
e riscos serão investigados antes de qualquer decisão.