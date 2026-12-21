# Arquitetura — Hydra Input

## Visão geral

Arquitetura hexagonal (ports & adapters): um **núcleo puro** (tipos e
regras, sem I/O e sem plataforma) cercado por **contratos** (traits) e
**adaptadores** de plataforma. O núcleo só conhece os contratos; nunca
um backend.

```
fonte física (SDL3 na Fase 1; evdev em fase posterior)
   └─> InputEvent (com DeviceId e Timestamp)
         ├─> [núcleo] DeviceState::apply (redutor) → StateDiff (ramo físico)
         └─> [núcleo] translate(evento, layout) → ControlChange
               └─> LogicalState::apply → LogicalDiff (ramo lógico)
[app] Pipeline coordena os dois ramos + LayoutRegistry por DeviceId
```

Na Fase 1 a cadeia de **leitura** está preenchida via SDL3 (Gamepad
API); na Fase 2, o **redutor de estado** (`DeviceState` + `StateDiff`);
na Fase 4, o **pipeline de estado lógico** (`Pipeline`) alimenta os
ramos físico e lógico a partir do mesmo evento; a de **emulação** (sink
real) chega em fase posterior.

## Módulos

| Módulo | Responsabilidade | `unsafe` |
|---|---|---|
| `src/core/` | Tipos puros: `DeviceId`, `DeviceInfo`, `DeviceKind`, `InputEvent`, `Timestamp`, `DeviceState` (redutor), `StateDiff`, `Lifecycle`, controles lógicos (`LogicalButton`/`LogicalAxis`/`LogicalTrigger`, `ControlLayout`, `translate`), `LogicalState`/`LogicalDiff` (Fase 4), `Mapping`, `ConfigProfile`, erros | proibido (`forbid`) |
| `src/ports/` | Contratos: `DeviceSource`, `VirtualDeviceSink`, `Clock`, `ProfileStore`; tipos `VirtualDeviceSpec`, `VirtualHandle` | proibido (`forbid`) |
| `src/backends/null/` | Backend no-op (testes, CLI sem hardware) | permitido |
| `src/backends/sdl/` | **Leitura real via SDL3** (Fase 1): `SdlSource` + mapping + registry; gated por feature `sdl` | permitido |
| `src/backends/linux/` | Stub gated por feature `linux` + target Linux (real em fase posterior) | permitido |
| `src/app/` | Montagem de backends (`build_source`); associação `DeviceId` ↔ `VirtualHandle`; mapa `DeviceId` → `DeviceState` (`states`); estados lógicos (`logical`), registro de layouts (`layouts`) e o **pipeline** que coordena os dois ramos (`pipeline`) | permitido |
| `src/cli/` | Comandos `list`/`monitor` (genéricos sobre `DeviceSource`) | permitido |

`#![forbid(unsafe_code)]` vale para `core/` e `ports/` (atributo interno
nos `mod.rs`). Adaptadores podem usar `unsafe` quando inevitável (FFI),
sem impor a restrição indiscriminadamente.

## Features e plataformas

| Feature | Ativa | Plataforma |
|---|---|---|
| (default, vazia) | nada além do núcleo + ports + null + CLI | todas |
| `sdl` | crate `sdl3` — leitura real via Gamepad API | todas |
| `sdl-tests` | `sdl` + `sdl3/test-mode` — testes com joystick virtual do SDL | todas |
| `linux` | crates `evdev`, `input-linux` (futuros backends reais) | somente Linux |
| `integration` | testes que tocam dispositivos reais (reservado) | conforme backend |

As dependências `linux` estão em `[target.'cfg(target_os = "linux")']`,
e os módulos de backend correspondentes em
`#[cfg(all(feature = "linux", target_os = "linux"))]`. Como o sistema
de features do Cargo não expressa "feature só funciona na plataforma
Y", o `build.rs` emite um **erro explícito** quando `--features linux`
é usado fora do Linux.

## Descoberta de dispositivos (contrato `DeviceSource`)

Semântica completa em
`docs/decisions/0005-sdl-reading-scope-and-contract.md`:

- `enumerate()` — varredura imediata: registra dispositivos visíveis
  (snapshot, idempotente, sem eventos de ciclo de vida).
- `poll_events()` — mudanças desde a última drenagem; dispositivos
  vistos em eventos são registrados automaticamente.
- `open(ids)` — observação advisory de IDs específicos; desconhecidos
  são ignorados (não são erro).
- `close(id)` — desconexão esperada → `Disconnected` enfileirado.
- Remoção física → `Lost`.

## Múltiplos dispositivos e desconexões

- Todo `InputEvent` carrega o `DeviceId` de origem.
- Eventos de ciclo de vida: `Connected`, `Disconnected` (esperada),
  `Lost` (inesperada), `Snapshot` (ressincronização).
- O estado é rastreado **por dispositivo** (`DeviceState` individual,
  com `DeviceId` explícito); não existe estado global achatado. O mapa
  `DeviceId` → `DeviceState` vive em `app::states::DeviceStates`
  (camada de aplicação); o núcleo contém apenas o redutor puro
  (`DeviceState::apply`).
- `DeviceId` é identidade **de sessão**: novo ID após reconexão (ADR
  0005).
- `app::registry::VirtualBindings` mantém a associação 1:1 entre
  `DeviceId` físico e `VirtualHandle` virtual.
- Política de limpeza (`VirtualBindings::release`): na desconexão, a
  associação é removida e o par virtual é destruído
  (`DisconnectCleanup::DestroyVirtual`) — afetando **somente** aquele
  dispositivo; os demais não são tocados. Estado volta a
  `DeviceState::neutral(device)` como ponto de reset.

## Estado e redução de eventos (Fase 2)

Semântica completa em
`docs/decisions/0006-device-state-and-diff.md`:

- `DeviceState::apply` reduz um `InputEvent` em `StateDiff` apenas com
  transições reais (evento redundante ⇒ diff vazio).
- Rejeições explícitas (nunca silenciosas): `DeviceMismatch`,
  `InvalidAxisValue`, `InvalidTriggerValue` — eixos em `[-1.0, 1.0]`,
  gatilhos em `[0.0, 1.0]`, sem clamp.
- Atomicidade: evento inválido não altera o estado; `Snapshot` valida
  tudo antes de substituir e preserva o anterior se inválido.
- Desconexão limpa completamente o estado e reporta liberações;
  `app::states::DeviceStates` remove a entrada após o reset.
- Comparação de `f32` exata (sem epsilon); `-0.0` ≡ `0.0`.

## Controles lógicos (Fase 3)

Semântica completa em
`docs/decisions/0007-control-mapping-foundation.md`:

- Vocabulário lógico no núcleo (`LogicalButton`/`LogicalAxis`/
  `LogicalTrigger`), separado dos índices físicos opacos; índices
  lógicos estáveis e únicos (`index()`), enums `#[non_exhaustive]`.
- Nenhuma suposição universal de layout: `GamepadBindings<'a>` /
  `ControlLayout::from_bindings` recebem os identificadores físicos
  explicitamente (cada dispositivo pode ter layout próprio).
- Inversão só em bindings analógicos (`AnalogBinding` +
  `AxisTransform::Normal/Inverted`); botão não tem transform
  (garantia de tipo).
- Bindings duplicados → `CoreError::DuplicateBinding`; fonte
  incompatível com a categoria → `CoreError::InvalidBindingSource`
  (rejeição explícita, nunca sobrescrita silenciosa).
- `translate` é função pura evento → `ControlChange` (sem segundo
  redutor); `DeviceState` da Fase 2 inalterado.
- Adaptador SDL: `sdl_gamepad_layout()` aditivo; conversões de runtime
  existentes intactas, correspondência fixada por teste.

## Pipeline de estado lógico (Fase 4)

Semântica completa em
`docs/decisions/0008-logical-state-pipeline.md`:

- O **mesmo `InputEvent`** alimenta dois ramos independentes e puros: o
  físico (`DeviceState::apply` → `StateDiff`) e o lógico
  (`translate` → `ControlChange` → `LogicalState`). Não há conversão
  `StateDiff → ControlChange` (não se reconstruem eventos).
- `LogicalState` é **independente** de `DeviceState` (abordagem B1):
  vocabulário lógico próprio, mesma disciplina de transição real,
  validação pré-mutação e comparação exata (`same_value` compartilhado).
- **Atomicidade transacional por ordem**: para eventos de entrada, a
  pré-validação lógica (`LogicalState::validate`, pura) acontece **antes
  de qualquer mutação**; como `validate ⇒ apply` e o `ControlChange` não
  muda no processo, nenhum ramo fica parcialmente atualizado quando um
  ramo rejeita. Sem cópias/rollback.
- Erros lógicos `InvalidLogicalAxisValue`/`InvalidLogicalTriggerValue`
  (aditivos); variantes físicas intactas.
- `ControlLayout` ganha **índices reversos** (fonte física → controle
  lógico) para `translate` O(log n); assinatura pública inalterada.
- `app::pipeline::Pipeline` coordena `DeviceStates` + `LogicalStates` +
  `LayoutRegistry` por `DeviceId`; `set_layout` troca o layout e reseta o
  estado lógico (reporta liberações) sem tocar o físico.
- Ciclo de vida: `Connected` reseta os dois ramos (não associa layout no
  Pipeline); `Disconnected`/`Lost` removem estado físico, lógico e
  layout; `Snapshot` atualiza só o físico (ressincronização lógica é fase
  futura).
- Ausência de layout é **no-op lógico** (físico continua); sem fallback
  implícito por `DeviceKind`.
- CLI: `monitor --logical` (combinável com `--state`).

## Quando separar em crates

Fase 0 usa **um único pacote** (lib + bin). A separação em workspace
multi-crate fica gateada na **Fase 7** (integração com Hydra Launcher),
quando haverá consumidores externos do núcleo — gatilho documentado em
`docs/decisions/0004-single-crate-until-fase7.md`.

## Emulação no Windows (em aberto)

Decisão 0003: ViGEmBus **não** é assumido como solução definitiva. A
arquitetura só exige que `VirtualDeviceSink` seja plugável; alternativas
e riscos serão investigados antes de qualquer decisão.