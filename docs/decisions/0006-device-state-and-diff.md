# ADR 0006 — Estado dos controles: redutor de eventos e diff

## Status

Aceita (2026-12-20).

## Contexto

A Fase 2 preenche o placeholder `DeviceState` da Fase 0: o núcleo passa
a reduzir `InputEvent` em estado consolidado por dispositivo e a
reportar apenas as mudanças **reais** (`StateDiff`). Vários pontos
exigiam decisão explícita para não inchar o escopo nem contradizer as
decisões anteriores (ADR 0005: `DeviceId` é identidade de sessão;
`Snapshot` já existia como variante de evento).

## Decisões

### 1. O redutor vive no núcleo; o mapa vive na camada app

- `DeviceState::apply(&mut self, &InputEvent) -> Result<StateDiff, CoreError>`
  é o redutor puro: sem I/O, sem relógio externo (usa o `at` do evento),
  sem dependência de backend.
- O mapa `DeviceId → DeviceState` fica em `app::states::DeviceStates`
  (camada de aplicação). **Não** existe agregado `DeviceStates` no core
  nesta fase — o núcleo não conhece roteamento nem ciclo de vida do
  processo.
- Cada `DeviceState` carrega seu `DeviceId` explicitamente
  (`DeviceState::neutral(device)`).

### 2. `StateDiff` com listas determinísticas

```text
StateDiff { device, pressed: Vec<ButtonId>, released: Vec<ButtonId>,
            axes: Vec<(AxisId, f32)>, triggers: Vec<(TriggerId, f32)>,
            lifecycle: Option<Lifecycle> }
```

- Somente transições reais entram no diff; evento redundante produz
  diff com `is_empty() == true` (sem notificações falsas).
- Ordenação determinística via `BTreeSet`/`BTreeMap` no estado.
- `Lifecycle { Connected, Disconnected, Lost }` faz parte do diff
  (estrutura única para o consumidor).

### 3. Comparação numérica exata, sem epsilon

- `f32` comparado por igualdade exata (sem epsilon nesta fase;
  quantização/deadzone é Fase 3).
- `-0.0` e `0.0` são equivalentes (`-0.0 == 0.0` é `true` em Rust).
- `NaN` nunca chega à comparação: é rejeitado na validação (evita o
  falso "mudou sempre").

### 4. Rejeição explícita de inconsistências

- Evento de outro dispositivo → `CoreError::DeviceMismatch { state, event }`.
- Valor de eixo inválido (não finito ou fora de `[-1.0, 1.0]`) →
  `CoreError::InvalidAxisValue { device, axis, value }`.
- Valor de gatilho inválido (não finito ou fora de `[0.0, 1.0]`) →
  `CoreError::InvalidTriggerValue { device, trigger, value }`.
- Sem clamp silencioso: a validação acontece **antes** de qualquer
  mutação.

### 5. Atomicidade

- Um evento inválido deixa o estado **integralmente** inalterado.
- `Snapshot` valida **todos** os valores antes de substituir o estado;
  se qualquer um for inválido, o estado anterior é preservado
  integralmente.
- `Snapshot` gera diff old × new correto, **incluindo liberações** de
  botões que saíram do snapshot.

### 6. Desconexões limpam completamente o estado

- `Disconnected`/`Lost`: botões pressionados viram `released` no diff;
  eixos/gatilhos são apagados; `app::states::DeviceStates` remove a
  entrada após o reset (limpeza total). A limpeza do par virtual é
  decisão de `app::registry` (fase posterior).
- Reconexão com novo `DeviceId` (ADR 0005) ⇒ estado neutro, sem herança.
- `Connected` reseta o estado e reporta liberações pendentes.

### 7. Escopo da fase

- `Snapshot` é suportado no redutor; o backend SDL **não** foi modificado
  para emiti-lo (chega com o emulador).
- Contrato `DeviceSource` intocado; nenhuma dependência nova.
- CLI: `monitor --state` imprime transições legíveis reutilizando o
  mesmo redutor (via `app::states::DeviceStates`); sem `--state`, o
  comportamento é inalterado.
- Remapeamento, perfis por jogo, uinput/emulação, GUI e integração com
  Hydra Launcher permanecem para fases futuras.

## Consequências

- `DeviceState` deixa de ser um struct vazio: `neutral()` agora exige
  `DeviceId` (mudança de API pública, usos atualizados).
- `StateDiff` contém `f32`: deriva `PartialEq` (não `Eq`).
- `CoreError` ganha três variantes; `apply` é `Result` em todos os
  call sites.
- O emulador (fases futuras) consome `StateDiff` em vez de recomputar
  snapshots inteiros.