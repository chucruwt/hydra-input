# ADR 0007 — Abstração de controles: fundação de mapeamento

## Status

Aceita (2026-12-21).

## Contexto

As Fases 0–2 tratam `ButtonId`/`AxisId`/`TriggerId` como índices
físicos opacos definidos por backend (no SDL, os índices canônicos da
Gamepad API). Não existia vocabulário lógico ("South", "LeftStickX",
"LT") no núcleo, nem uma relação explícita entre entradas físicas e
controles lógicos — base necessária para o futuro remapeamento. O
placeholder `Mapping {}` (Fase 0) apontava para esta fase.

## Decisões

### 1. Controles lógicos no núcleo, estáveis e não exaustivos

`LogicalButton` (21 variantes: face, sistema, sticks, ombros, D-pad,
Misc1–6), `LogicalAxis` (4 sticks) e `LogicalTrigger` (2) vivem em
`core/control.rs`, sem nenhuma referência a backend. Cada enum é
`#[non_exhaustive]` (variantes novas são acrescentadas ao fim sem
quebrar consumidores) e expõe `index()` **estável e único** — contrato
documentado: índices existentes nunca mudam; o índice serve para
ordenação/determinismo, não é formato de serialização pública.

### 2. Sem suposição universal de layout

O núcleo não conhece os índices de nenhum backend. Quem descreve o
layout fornece os identificadores físicos explicitamente:

- `GamepadBindings<'a>` — slices de pares (controle lógico, identificador
  físico), consumido por `ControlLayout::identity_for_gamepad`.
- `ControlLayout::from_bindings` — bindings explícitos por categoria.

Cada dispositivo pode ter layout próprio; nada é global/implícito.

### 3. Inversão só para analógicos (garantia de tipo)

- `ButtonBinding` tem apenas `source: ButtonId` — inversão de botão é
  **inexpressível** no tipo.
- `AnalogBinding` tem `source: PhysicalSource` (somente `Axis`/`Trigger`;
  `ButtonId` é impossível por tipo) + `transform: AxisTransform`
  (`Normal`/`Inverted`, sem curvas nesta fase).

### 4. Sem sobrescrita silenciosa; rejeição explícita

- Mesmo controle lógico duas vezes → `CoreError::DuplicateBinding`.
- Mesma fonte física duas vezes na mesma categoria →
  `CoreError::DuplicateBinding`.
- Fonte incompatível com a categoria do controle (ex.: fonte `Trigger`
  num binding de eixo) → `CoreError::InvalidBindingSource`.
- Conflitos entre categorias `ButtonId`/`AxisId`/`TriggerId` são
  impossíveis por tipo (newtypes distintos).

### 5. `ControlLayout` determinístico

`BTreeMap` por categoria: iteração e igualdade determinísticas. O layout
é um valor simples por dispositivo (sem catálogo por vendor/product
nesta fase).

### 6. `translate` é função pura

`translate(&InputEvent, &ControlLayout) -> Option<ControlChange>`:
apenas nomeia o controle lógico e aplica `AxisTransform`. **Não** cria
estado nem segundo redutor (o `DeviceState` da Fase 2 permanece como
está). Eventos sem binding → `None`; eventos de ciclo de vida → `None`.
Correspondência estrita por categoria (evento `Axis` só casa com
binding de eixo; `Trigger` só com gatilho).

### 7. Integração aditiva no adaptador SDL

`backends/sdl/mapping.rs` ganha `sdl_gamepad_layout()` (tabelas de
índices canônicos + `identity_for_gamepad`). As conversões existentes
(`button_id`, `axis_conversion`, normalizações) **não mudam**: o caminho
de runtime do backend permanece intacto. A correspondência entre a
tabela e as funções de conversão é fixada por teste
(`sdl_layout_matches_existing_conversions`), evitando deriva sem
duplicar regras.

### 8. Escopo

Não implementados (fases futuras): remapeamento completo, deadzones,
curvas de resposta, catálogo por fabricante, perfis por jogo,
emulação virtual, GUI, integração com Hydra Launcher. `Mapping {}`
permanece intacto.

## Consequências

- `core/control.rs` novo; `CoreError` ganha `DuplicateBinding` e
  `InvalidBindingSource`.
- `backends/sdl/mod.rs` reexporta `sdl_gamepad_layout` (aditivo).
- Nenhum consumidor de runtime usa o layout ainda (chega com o
  remapeamento/emulação); a API está pronta e testada.
- `#![forbid(unsafe_code)]` preservado; nenhuma dependência nova.