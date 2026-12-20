# ADR 0005 — Leitura via SDL3: escopo, contrato de descoberta e testes

## Status

Aceita (2026-12-20).

## Contexto

A Fase 1 implementa a leitura real de controles. O backend SDL3 expõe
dois caminhos para o mesmo hardware físico: a **Joystick API** (bruta)
e a **Gamepad API** (mapeada). Além disso, três pontos exigiam decisão
explícita:

- **Ressalva A** — joysticks **sem mapeamento de gamepad** existem e
  não podem ser descartados silenciosamente.
- **Ressalva B** — testes virtuais não podem passar silenciosamente
  quando a init do SDL falhar.
- **Ressalva C** — o contrato `DeviceSource` (`open(&[DeviceId])` vs.
  descoberta por eventos) precisava de semântica não ambígua.

## Decisões

### 1. Somente a Gamepad API (Fase 1)

Eventos de entrada vêm **exclusivamente** da Gamepad API do SDL3
(`SDL_EVENT_GAMEPAD_*`); eventos `Joy*` são ignorados. Motivos:

- Evita duplicidade: o mesmo hardware geraria eventos pela Joystick
  API *e* pela Gamepad API.
- O mapeamento de gamepad já normaliza botões/eixos/gatilhos para um
  layout canônico — é a base natural do `ButtonId`/`AxisId`/`TriggerId`
  do núcleo.
- A leitura bruta de joystick (para dispositivos sem mapeamento) chega
  em fase posterior, quando houver consumo real.

### 2. Joysticks sem mapeamento de gamepad (ressalva A)

O SDL3 só lista em `SDL_GetGamepads`/`SDL_IsGamepad` os dispositivos
presentes no *game controller database* (banco de mapeamentos do SDL).
Joysticks sem mapeamento **não aparecem como gamepad** — mas existem.

Decisão: a enumeração percorre `SDL_GetJoysticks` (todos os
dispositivos) e classifica cada um:

- `is_gamepad(which)` → `DeviceKind::Gamepad` com metadados completos
  (vendor/product/GUID/barramento) e eventos de entrada;
- caso contrário → `DeviceKind::Joystick`, **listado, não descartado**,
  com nome/GUID quando obtíveis. Na Fase 1 não gera eventos de entrada
  (limitação aceita e documentada; leitura bruta é fase posterior).

Nunca há descarte silencioso: todo dispositivo visível ao SDL aparece
em `enumerate`.

### 3. Contrato `DeviceSource` e modelo de descoberta (ressalva C)

O trait foi mantido, mas com a semântica documentada (e
`enumerate` passou a `&mut self` — a descoberta do SDL exige registro
de estado, o que torna a varredura mutável):

- `enumerate()` — **varredura imediata**: registra os dispositivos
  visíveis (atribuindo `DeviceId` de sessão) e retorna um snapshot.
  Idempotente (dispositivos conhecidos mantêm o ID). **Não emite
  eventos de ciclo de vida.**
- `poll_events()` — entrega as **mudanças** desde a última drenagem.
  Dispositivos vistos em eventos mas ainda não registrados são
  registrados automaticamente (descoberta orientada a eventos).
- `open(ids)` — caminho **imperativo alternativo**: garante a
  observação de `DeviceId`s específicos (útil para pré-abrir
  dispositivos obtidos via `enumerate`). `DeviceId`s desconhecidos são
  **ignorados** (não são erro): podem ser anunciados mais tarde por
  `poll_events`. Idempotente.
- `close(id)` — desconexão **esperada**: libera o dispositivo e
  enfileira `InputEvent::Disconnected` (entregue na próxima
  `poll_events`).
- Remoção física (`GamepadRemoved`) → `InputEvent::Lost` (inesperada).

**Qualquer mudança de interface exige ADR + testes de contrato** (o
teste `null_source_respects_contract` é o contrato de referência).

### 4. Identidade de sessão (`DeviceId`)

`DeviceId` é identidade **de sessão**, não global: atribuído na
primeira visão do dispositivo (enumeração ou evento), estável enquanto
o dispositivo permanece presente, e **novo após reconexão** (o mesmo
`JoystickId` reaparece com ID diferente). IDs começam em 1 (0 não é
sentinela). Identidade estável por GUID fica para fase posterior.

### 5. Layout físico (índices SDL canônicos)

Mapeamento 1:1 (identidade de índices, **não** remapeamento nem
redução — ambos chegam em fases posteriores):

- `ButtonId` = índice do botão SDL (South = 0);
- `AxisId` = índice do stick SDL (LeftX = 0 … RightY = 3), valor
  normalizado em `[-1.0, 1.0]` (divisor 32767, com clamp);
- `TriggerId` compacto (0 = Left, 1 = Right) a partir dos eixos SDL 4/5,
  valor normalizado em `[0.0, 1.0]` (defensivo contra faixa cheia).

### 6. Testes virtuais e skip explícito (ressalva B)

- Feature `sdl-tests = ["sdl", "sdl3/test-mode"]`: a feature
  `test-mode` do crate `sdl3` permite inicializar o SDL fora da main
  thread (o libtest roda testes em threads próprias).
- O teste de integração usa o **joystick virtual do SDL**
  (`SDL_AttachVirtualJoystick`) — sem hardware físico. Só é tratado
  como gamepad quando a descrição usa `JoystickType::Gamepad` (mapeamento
  robusto interno do SDL); o teste usa exatamente esse caminho.
- **Skip nunca silencioso**: se a init do SDL falhar, o teste imprime
  `SDL-TEST: SKIPPED — {motivo}` e passa de forma reconhecida; se
  executa, imprime `SDL-TEST: RUN`. O CI roda com `--nocapture` e
  **falha se o autorrelato `SDL-TEST: RUN` não aparecer** — no CI o SDL
  é garantido (`libsdl3-dev`), logo skip só é aceitável localmente.
- `EventPump` é singleton do SDL: o teste de integração é **uma única
  função** cobrindo todos os cenários em sequência (sem competição
  entre testes em paralelo).

## Consequências

- `src/backends/sdl/` deixa de ser stub: `SdlSource` implementa
  `DeviceSource` (detecção, identificação, botões, eixos, gatilhos,
  ciclo de vida).
- `enumerate` passou a `&mut self` no trait — todos os implementadores
  atualizados; mudança de contrato justificada nesta ADR.
- Joysticks sem mapeamento aparecem em `list` com a classe indicada —
  o usuário vê que o dispositivo existe, mesmo sem eventos de entrada.
- Limitações aceitas para a Fase 1: sem leitura bruta de joystick, sem
  estado de conexão para joysticks não-mapeados, `DeviceId` não estável
  entre sessões.
- A CLI passa a montar o backend via `app::config::build_source()`
  (SDL quando a feature está ativa; no-op caso contrário).