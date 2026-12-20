//! Teste de integração do backend SDL com o **joystick virtual** do
//! SDL3 (sem hardware físico).
//!
//! # Ressalva B: sem skip silencioso
//!
//! Se a inicialização do SDL falhar, este teste **não passa
//! silenciosamente**: imprime o marcador explícito
//! `SDL-TEST: SKIPPED — {motivo}` (passa, mas de forma reconhecida).
//! Quando executa de verdade, imprime `SDL-TEST: RUN`. O CI roda este
//! teste com `--nocapture` e falha se o autorrelato `SDL-TEST: RUN`
//! não aparecer — no CI o SDL é garantido (`libsdl3-dev`), logo skip
//! não é aceitável lá.
//!
//! # Por que um único teste?
//!
//! O `EventPump` do SDL é um **singleton global** (apenas um pode
//! existir por vez) e `SdlSource` o possui. Vários `#[test]` rodando
//! em paralelo ( cada um criando um `SdlSource`) competiriam pelo
//! singleton. Este arquivo tem **uma** função de teste que executa
//! todos os cenários em sequência:
//!
//! 1. conexão (joystick virtual → evento `Connected`);
//! 2. botões (pressionar/soltar → `Button`);
//! 3. eixos e gatilhos (`Axis`/`Trigger` com valores normalizados);
//! 4. listagem (`enumerate` classifica como gamepad, não descarta);
//! 5. desconexão esperada (`close` → `Disconnected`);
//! 6. remoção física após `close` (sem `Lost` duplicado);
//! 7. reconexão com **novo** `DeviceId` (identidade de sessão);
//! 8. remoção física → `Lost` + limpeza (nenhum dispositivo residual).
//!
//! # Observações sobre o joystick virtual do SDL
//!
//! - O joystick virtual só é tratado como *gamepad* quando a descrição
//!   usa `JoystickType::Gamepad` (mapeamento robusto interno do SDL).
//! - Com 6 eixos mascarados (LeftX..RightTrigger) e botões 0..3, o
//!   índice do eixo/botão virtual coincide com o índice do eixo/botão
//!   de gamepad — o teste usa exatamente esse alinhamento.
//! - O SDL envia eventos iniciais (valor 0) para todos os eixos na
//!   primeira mudança de qualquer eixo; as asserções toleram eventos
//!   extras (procuram pelo evento esperado, não contam o total).

#![cfg(feature = "sdl-tests")]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hydra_input::backends::sdl::SdlSource;
use hydra_input::core::device::{DeviceId, DeviceKind};
use hydra_input::core::event::{InputEvent, Timestamp};
use hydra_input::core::input::{AxisId, ButtonId, TriggerId};
use hydra_input::ports::clock::Clock;
use hydra_input::ports::source::DeviceSource;
use sdl3::gamepad::{Axis, Button};
use sdl3::joystick::{JoystickType, VirtualJoystickConnection, VirtualJoystickDescription};
use sdl3::JoystickSubsystem;

/// Timeout generoso para eventos aparecerem (o pump do SDL é síncrono
/// por padrão; a folga tolera atualizações assíncronas sem flakez).
const WAIT_TIMEOUT: Duration = Duration::from_secs(2);

/// Janela curta para asserções negativas ("nenhum evento X").
const NEGATIVE_WINDOW: Duration = Duration::from_millis(100);

/// Clock compartilhado: o teste guarda uma cópia (`Arc`) para avançar o
/// tempo e verificar que os timestamps dos eventos vêm do relógio
/// **injetado** (não do relógio do sistema).
#[derive(Clone)]
struct SharedClock(Arc<AtomicI64>);

impl SharedClock {
    fn new() -> Self {
        Self(Arc::new(AtomicI64::new(0)))
    }

    fn advance(&self, nanos: i64) {
        self.0.fetch_add(nanos, Ordering::Relaxed);
    }
}

impl Clock for SharedClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_nanos(self.0.load(Ordering::Relaxed))
    }
}

/// Drena eventos até `pred` ser verdadeiro (ou o timeout esgotar).
///
/// Retorna todos os eventos coletados; quem chama faz as asserções.
fn pump_until(
    source: &mut SdlSource,
    timeout: Duration,
    pred: impl Fn(&[InputEvent]) -> bool,
) -> Vec<InputEvent> {
    let deadline = Instant::now() + timeout;
    let mut collected = Vec::new();
    loop {
        let events = source.poll_events().expect("poll_events não deve falhar");
        collected.extend(events);
        if pred(&collected) || Instant::now() >= deadline {
            return collected;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Drena eventos durante uma janela fixa (para asserções negativas).
fn drain_for(source: &mut SdlSource, window: Duration) -> Vec<InputEvent> {
    let deadline = Instant::now() + window;
    let mut collected = Vec::new();
    while Instant::now() < deadline {
        collected.extend(source.poll_events().expect("poll_events não deve falhar"));
        std::thread::sleep(Duration::from_millis(10));
    }
    collected
}

/// Asserta que `events` contém um `Connected` de `device` no instante
/// `at`; retorna os eventos para encadeamento.
fn assert_connected(events: &[InputEvent], device: DeviceId, at: Timestamp) {
    assert!(
        events.iter().any(|e| matches!(
            e,
            InputEvent::Connected { device: d, at: t } if *d == device && *t == at
        )),
        "Connected de {device:?} em {at:?} não encontrado; eventos: {events:?}"
    );
}

/// Asserta que `events` contém um evento `Button` esperado.
fn assert_button(events: &[InputEvent], device: DeviceId, button: ButtonId, pressed: bool) {
    assert!(
        events.iter().any(|e| matches!(
            e,
            InputEvent::Button { device: d, button: b, pressed: p, .. }
                if *d == device && *b == button && *p == pressed
        )),
        "Button({button:?}, pressed={pressed}) de {device:?} não encontrado; eventos: {events:?}"
    );
}

/// Asserta que `events` contém um `Axis` com o valor esperado.
fn assert_axis(events: &[InputEvent], device: DeviceId, axis: AxisId, value: f32) {
    assert!(
        events.iter().any(|e| matches!(
            e,
            InputEvent::Axis { device: d, axis: a, value: v, .. }
                if *d == device && *a == axis && (*v - value).abs() < f32::EPSILON
        )),
        "Axis({axis:?}, {value}) de {device:?} não encontrado; eventos: {events:?}"
    );
}

/// Asserta que `events` contém um `Trigger` com o valor esperado.
fn assert_trigger(events: &[InputEvent], device: DeviceId, trigger: TriggerId, value: f32) {
    assert!(
        events.iter().any(|e| matches!(
            e,
            InputEvent::Trigger { device: d, trigger: t, value: v, .. }
                if *d == device && *t == trigger && (*v - value).abs() < f32::EPSILON
        )),
        "Trigger({trigger:?}, {value}) de {device:?} não encontrado; eventos: {events:?}"
    );
}

/// Asserta que `events` contém `Lost`/`Disconnected` de `device`.
fn assert_lifecycle(events: &[InputEvent], device: DeviceId, kind: &str) {
    let wanted = match kind {
        "Lost" => events
            .iter()
            .any(|e| matches!(e, InputEvent::Lost { device: d, .. } if *d == device)),
        "Disconnected" => events
            .iter()
            .any(|e| matches!(e, InputEvent::Disconnected { device: d, .. } if *d == device)),
        other => panic!("kind desconhecido: {other}"),
    };
    assert!(
        wanted,
        "{kind} de {device:?} não encontrado; eventos: {events:?}"
    );
}

/// Descrição do joystick virtual de teste: um **gamepad** com 6 eixos
/// (LeftX..RightTrigger) e 4 botões (South..North). O alinhamento de
/// índices (virtual ↔ gamepad) é garantido pelo mapeamento robusto do
/// SDL para joysticks virtuais.
fn test_joystick_desc(name: &str) -> VirtualJoystickDescription {
    VirtualJoystickDescription::new()
        .name(name)
        .joystick_type(JoystickType::Gamepad)
        .with_axes([
            Axis::LeftX,
            Axis::LeftY,
            Axis::RightX,
            Axis::RightY,
            Axis::TriggerLeft,
            Axis::TriggerRight,
        ])
        .with_buttons([Button::South, Button::East, Button::West, Button::North])
}

#[test]
fn sdl_virtual_joystick_lifecycle() {
    // ---- Setup (ressalva B: skip explícito, nunca silencioso) ----
    let clock = SharedClock::new();
    let source = SdlSource::with_clock(Box::new(clock.clone()));
    let mut source = match source {
        Ok(source) => source,
        Err(err) => {
            println!("SDL-TEST: SKIPPED — init SDL falhou: {err}");
            return;
        }
    };
    // Subsistema de joystick próprio para anexar o joystick virtual.
    // Mantido vivo até o fim da função (referência de contagem).
    let sdl = match sdl3::init() {
        Ok(sdl) => sdl,
        Err(err) => {
            println!("SDL-TEST: SKIPPED — init SDL falhou: {err}");
            return;
        }
    };
    let joysticks: JoystickSubsystem = match sdl.joystick() {
        Ok(joysticks) => joysticks,
        Err(err) => {
            println!("SDL-TEST: SKIPPED — init do subsistema de joystick falhou: {err}");
            return;
        }
    };

    // ---- Fase 1: conexão (joystick virtual → Connected) ----
    clock.advance(1_000_000); // t = 1 ms
    let conn1: VirtualJoystickConnection = joysticks
        .attach_virtual_joystick(test_joystick_desc("Hydra Test Pad 1"))
        .expect("attach_virtual_joystick do SDL falhou (inesperado no CI)");
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter()
            .any(|e| matches!(e, InputEvent::Connected { .. }))
    });
    let id1 = connected_device(&events).expect("Connected esperado");
    assert_connected(&events, id1, clock.now());

    // Handle próprio para injetar entrada no joystick virtual.
    let joy1 = joysticks
        .open(conn1.id())
        .expect("abrir joystick virtual 1");

    // ---- Fase 2: botões ----
    clock.advance(1_000_000); // t = 2 ms
    joy1.set_virtual_button(0, true)
        .expect("set_virtual_button(0, true)");
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter().any(|e| {
            matches!(e, InputEvent::Button { device: d, button: b, pressed: true, .. }
                if *d == id1 && *b == ButtonId(0))
        })
    });
    assert_button(&events, id1, ButtonId(0), true);

    joy1.set_virtual_button(0, false)
        .expect("set_virtual_button(0, false)");
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter().any(|e| {
            matches!(e, InputEvent::Button { device: d, button: b, pressed: false, .. }
                if *d == id1 && *b == ButtonId(0))
        })
    });
    assert_button(&events, id1, ButtonId(0), false);

    // ---- Fase 3: eixos e gatilhos ----
    clock.advance(1_000_000); // t = 3 ms
    joy1.set_virtual_axis(0, 32767) // LeftX completo
        .expect("set_virtual_axis(0, 32767)");
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter().any(|e| {
            matches!(e, InputEvent::Axis { device: d, axis: a, .. }
                if *d == id1 && *a == AxisId(0))
        })
    });
    assert_axis(&events, id1, AxisId(0), 1.0);

    joy1.set_virtual_axis(4, 32767) // Gatilho esquerdo completo
        .expect("set_virtual_axis(4, 32767)");
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter().any(|e| {
            matches!(e, InputEvent::Trigger { device: d, trigger: t, .. }
                if *d == id1 && *t == TriggerId(0))
        })
    });
    assert_trigger(&events, id1, TriggerId(0), 1.0);

    // ---- Fase 4: listagem (classificação, não descarte) ----
    let devices = source.enumerate().expect("enumerate");
    assert_eq!(
        devices.len(),
        1,
        "esperava exatamente 1 dispositivo: {devices:?}"
    );
    let info = &devices[0];
    assert_eq!(info.id, id1, "enumerate manteve o DeviceId da sessão");
    assert_eq!(
        info.kind,
        Some(DeviceKind::Gamepad),
        "classe esperada: Gamepad"
    );
    assert_eq!(info.name, "Hydra Test Pad 1");
    assert!(info.guid.is_some(), "SDL fornece GUID para joysticks");

    // ---- Fase 5: desconexão esperada (close → Disconnected) ----
    clock.advance(1_000_000); // t = 4 ms
    source.close(id1).expect("close do dispositivo 1");
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter()
            .any(|e| matches!(e, InputEvent::Disconnected { device: d, .. } if *d == id1))
    });
    assert_lifecycle(&events, id1, "Disconnected");

    // ---- Fase 6: remoção física após close (sem Lost duplicado) ----
    drop(conn1); // detach do joystick virtual 1
    let events = drain_for(&mut source, NEGATIVE_WINDOW);
    assert!(
        !events
            .iter()
            .any(|e| { matches!(e, InputEvent::Lost { device: d, .. } if *d == id1) }),
        "não deveria haver Lost para {id1:?} (já fechado): {events:?}"
    );

    // ---- Fase 7: reconexão com novo DeviceId (identidade de sessão) ----
    clock.advance(1_000_000); // t = 5 ms
    let conn2: VirtualJoystickConnection = joysticks
        .attach_virtual_joystick(test_joystick_desc("Hydra Test Pad 2"))
        .expect("attach_virtual_joystick 2");
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter()
            .any(|e| matches!(e, InputEvent::Connected { .. }))
    });
    let id2 = connected_device(&events).expect("Connected esperado (reconexão)");
    assert_ne!(id2, id1, "reconexão deve atribuir um NOVO DeviceId");

    // ---- Fase 8: remoção física → Lost + limpeza ----
    drop(conn2); // detach do joystick virtual 2
    let events = pump_until(&mut source, WAIT_TIMEOUT, |evs| {
        evs.iter()
            .any(|e| matches!(e, InputEvent::Lost { device: d, .. } if *d == id2))
    });
    assert_lifecycle(&events, id2, "Lost");

    // Limpeza pós-desconexão: nenhum dispositivo residual.
    let devices = source.enumerate().expect("enumerate final");
    assert!(
        devices.is_empty(),
        "esperava limpeza total, veio: {devices:?}"
    );

    println!("SDL-TEST: RUN — ciclo de vida completo verificado (conexão, botões, eixos/gatilhos, close, reconexão, Lost, limpeza)");
}

/// Extrai o `DeviceId` do primeiro `Connected` da lista.
fn connected_device(events: &[InputEvent]) -> Option<DeviceId> {
    events.iter().find_map(|e| match e {
        InputEvent::Connected { device, .. } => Some(*device),
        _ => None,
    })
}
