# ADR 0003 — Emulação no Windows permanece em aberto

## Status

Aberta (registrada em 2026-12-20).

## Contexto

No Windows, a emulação real de gamepad exige, hoje, um driver de
kernel de terceiros (ViGEmBus é a opção dominante no ecossistema).
Isso implica: instalação com privilégios administrativos, assinatura
de driver e manutenção por terceiros. O crate Rust `vigem-client`
(0.1.4) existe mas está sem releases desde 2022.

## Decisão

**Não assumimos ViGEmBus como solução definitiva.** A questão
permanece aberta até investigarmos alternativas atuais e seus riscos.
Nenhuma dependência Windows é adicionada na Fase 0.

## Consequências

- A arquitetura apenas exige que `VirtualDeviceSink` seja plugável.
- Antes de decidir, será necessário investigar: estado atual do
  ecossistema de drivers no Windows, alternativas ao ViGEmBus, riscos
  de instalação/assinatura e experiência de usuário na instalação.
- Degressão graciosa: sem backend de emulação disponível no Windows,
  a ferramenta avisa e desabilita a emulação, mantendo leitura e
  perfis.