# ADR 0002 — uinput como backend real de emulação no Linux

## Status

Aceita (2026-12-20).

## Contexto

No Linux existem dois caminhos para criar dispositivos virtuais:
`/dev/uinput` (dispositivo real no sistema, visível a todos os jogos)
e o joystick virtual embutido do SDL (`SDL_AttachVirtualJoystick`,
visível apenas dentro de processos SDL).

## Decisão

**uinput é o backend real de emulação no Linux.** O SDL Virtual
Joystick é usado principalmente para **testes e cenários internos do
SDL** (ex.: validar o pipeline de emulação sem sair do processo).

## Consequências

- Crate `input-linux` (evdev + uinput, ativo) é a dependência do
  backend Linux; o crate `uinput` (abandonado desde 2018) foi descartado.
- Testes de loopback (uinput ↔ evdev) serão possíveis sem controle
  físico, gated pela feature `integration`.
- A emulação via SDL não substitui uinput para jogos nativos que lêem
  `/dev/input`.