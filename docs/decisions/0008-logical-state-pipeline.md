# ADR 0008 — Pipeline de estado lógico (Fase 4)

## Status

Aceita (2026-12-21).

## Contexto

As Fases 0–3 deixaram duas metades separadas:

- **Metade física** (Fase 2): `DeviceState::apply` reduz um
  `InputEvent` em `StateDiff`; o mapa `DeviceId → DeviceState` vive em
  `app::states::DeviceStates`.
- **Metade lógica** (Fase 3): `ControlLayout` + `translate` (função pura
  `InputEvent → Option<ControlChange>`), mas **sem consumidor em runtime**.

Faltava a costura: um fluxo que alimente **os dois ramos a partir do
mesmo evento**, com estado lógico por dispositivo e associção explícita de
layout. A Questão arquitetural central era como integrar `translate`
(consome `&InputEvent`) com a redução física (produce `StateDiff`) **sem
reconstruir eventos artificialmente** e **sem processar o mesmo evento
duas vezes**.

## Decisões

### 1. Fan-out do evento, não conversão `StateDiff → ControlChange`

`StateDiff` perde o timestamp e agrega mudanças de um evento;
reconstruir um `InputEvent` a partir dele seria fabricar eventos. Decisão:
o **mesmo `InputEvent`** alimenta dois consumidores independentes e puros
na mesma passada:

```
InputEvent ──┬─> DeviceState::apply        ─> StateDiff      (físico)
             └─> translate(event, layout)  ─> ControlChange ─> LogicalState (lógico)
```

Cada ramo é reduzido **uma vez**, a partir do mesmo evento. `translate`
mantém a assinatura pública da Fase 3 (`&InputEvent → Option<ControlChange>`).

### 2. `LogicalState` independente de `DeviceState` (abordagem B1)

`core::logical::LogicalState` tem vocabulário próprio
(`LogicalButton`/`LogicalAxis`/`LogicalTrigger`), containers próprios e a
**mesma disciplina** da Fase 2 (transição real, validação pré-mutação,
comparação exata `same_value`, `-0.0 ≡ 0.0`). Nenhum estado é derivado do
outro. `LogicalState` **não** carrega timestamp (paridade com `StateDiff`).

### 3. Erros lógicos distintos (aditivos)

`CoreError` ganha `InvalidLogicalAxisValue` e `InvalidLogicalTriggerValue`
(carregam `LogicalAxis`/`LogicalTrigger`). As variantes físicas
(`InvalidAxisValue`/`InvalidTriggerValue`) **não** são modificadas nem
substituídas — evita conversão artificial físico↔lógico.

### 4. Atomicidade transacional por ordem (sem rollback)

Para eventos de **entrada**, a ordem é: (1) consultar layout, (2)
`translate` (pura), (3) `LogicalState::validate` (pura, **antes de
qualquer mutação**), (4) `DeviceStates::route`, (5) `LogicalStates::route`,
(6) retornar `PipelineDiff`.

A garantia de que **nenhum ramo fica parcialmente atualizado** depende de:

- `DeviceState::apply` validar antes de mutar (e `Snapshot` validar todos
  os valores antes de substituir);
- `LogicalState::validate` e `LogicalState::apply` compartilharem
  **exatamente a mesma** regra (`apply` chama `validate`);
- nenhuma operação entre a pré-validação e o commit modificar o
  `ControlChange` (imutável no processo).

Como `validate ⇒ apply` e a pré-validação ocorre antes de qualquer
mutação, o commit lógico nunca falha após o físico ter sido mutado. **Não
há cópias nem rollback por evento.** A atomicidade refere-se a erros
recuperáveis (`Result`), não a panics.

### 5. Índice reverso em `ControlLayout` (aditivo)

`ControlLayout` ganha `button_index`/`axis_index`/`trigger_index`
(`BTreeMap`, fonte física → controle lógico), preenchidos **após** as
validações de duplicidade existentes. Como a unicidade de fonte já foi
provada, cada índice é projeção 1:1 (nunca colide). `translate` passa de
O(n) para O(log n); **assinatura e comportamento inalterados** (fixados
por teste).

### 6. Ciclo de vida

- `Connected`: processa o físico (reseta), reseta o estado lógico via
  `LogicalStates::reset`. **Não** associa layout automaticamente no
  Pipeline — quem conhece o backend o faz explicitamente (na CLI+SDL, o
  layout padrão é associado porque essa fonte só emite `Connected` para
  gamepads).
- `Disconnected`/`Lost`: processa o físico (limpa e remove), remove o
  estado lógico e o layout, reporta as liberações lógicas.
- `Snapshot`: atualiza o físico normalmente; **não** reconstrói o estado
  lógico (diff vazio). Limitação documentada: a ressincronização lógica é
  fase futura.

### 7. Ausência de layout é no-op lógico

Dispositivo sem layout (ou evento sem binding) processa o ramo físico
normalmente e produz `LogicalDiff` vazio. **Não** há fallback implícito
por `DeviceKind`.

### 8. Troca de layout com reset

`Pipeline::set_layout(device, layout)` registra o novo layout, reseta o
estado lógico (criando um neutro se não havia — diff vazio nesse caso) e
**não** toca no estado físico. Evita "botões presos" quando o novo layout
não tem binding para um botão pressionado no layout anterior.

### 9. Compartilhamento mínimo de `same_value`

Apenas `same_value` é compartilhado com `state.rs` (tornada
`pub(crate)`), garantindo paridade de comparação. As validações de faixa
física/lógica têm tipos e erros distintos; extraí-las exigiria generics
artificiais — decision: não extrair.

## Consequências

- `core::logical` novo (`LogicalState`, `LogicalDiff`).
- `app::logical`, `app::layouts`, `app::pipeline` novos.
- `CoreError` ganha duas variantes lógicas (aditivas).
- `ControlLayout` ganha índices reversos (aditivos; campos privados).
- CLI ganha `monitor --logical` (combinável com `--state`).
- `#![forbid(unsafe_code)]` preservado; nenhuma dependência nova; APIs das
  Fases 0–3 intactas.
- Escopo excluído (fases futuras): deadzones, curvas de resposta,
  remapeamento completo, layouts personalizados/perfis por jogo, emulação
  (uinput), GUI, integração com Hydra Launcher, ressincronização lógica
  via `Snapshot`.