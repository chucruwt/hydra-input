//! Implementações dos comandos da CLI (Fases 1–4).
//!
//! Retornam o código de saída do processo: `0` em sucesso, `1` em erro.
//! Os comandos são genéricos sobre [`DeviceSource`]: funcionam com o
//! backend SDL (leitura real) ou o no-op, sem conhecer a implementação.

use std::time::{Duration, Instant};

use crate::app::pipeline::Pipeline;
use crate::core::device::DeviceInfo;
use crate::core::error::{BackendError, CoreError};
use crate::core::event::InputEvent;
use crate::core::logical::LogicalDiff;
use crate::core::state::{Lifecycle, StateDiff};
use crate::ports::source::DeviceSource;

/// Fonte observada pela CLI (trait object sobre o contrato).
type Source = dyn DeviceSource<Error = BackendError>;

/// `hydra-input list`
///
/// Lista os dispositivos detectados no momento (com classe, barramento,
/// vendor/product e GUID quando disponíveis). Joysticks sem mapeamento
/// de gamepad aparecem com a classe indicada — não são descartados.
pub fn list(source: &mut Source) -> i32 {
    match source.enumerate() {
        Ok(devices) if devices.is_empty() => {
            println!("nenhum dispositivo detectado");
            0
        }
        Ok(devices) => {
            for info in &devices {
                println!("{}", format_device(info));
            }
            0
        }
        Err(err) => {
            eprintln!("erro: {err}");
            1
        }
    }
}

/// `hydra-input monitor`
///
/// Drena e imprime os eventos dos dispositivos. Com `once`, drena uma
/// única vez; com `duration`, monitora por `duration` segundos; caso
/// contrário, monitora continuamente (até Ctrl-C). Com `state`, passa a
/// imprimir as **transições de estado físico** (redutor da Fase 2); com
/// `logical`, as **mudanças do estado lógico traduzido** (Fase 4). Os
/// dois podem ser combinados; sem nenhum dos dois, o comportamento é
/// imprimir os eventos crus (inalterado).
pub fn monitor(
    source: &mut Source,
    duration: Option<u64>,
    once: bool,
    state: bool,
    logical: bool,
) -> i32 {
    if once {
        return drain_once(source, state, logical);
    }
    let start = Instant::now();
    let tick = Duration::from_millis(50);
    let mut pipeline = Pipeline::new();
    loop {
        match source.poll_events() {
            Ok(events) => {
                if state || logical {
                    if let Err(err) = render_batch(&mut pipeline, &events, state, logical) {
                        eprintln!("erro: {err}");
                        return 1;
                    }
                } else {
                    for event in &events {
                        println!("{event:?}");
                    }
                }
            }
            Err(err) => {
                eprintln!("erro: {err}");
                return 1;
            }
        }
        if let Some(secs) = duration {
            if start.elapsed() >= Duration::from_secs(secs) {
                return 0;
            }
        }
        std::thread::sleep(tick);
    }
}

/// Drena os eventos pendentes uma única vez.
fn drain_once(source: &mut Source, state: bool, logical: bool) -> i32 {
    match source.poll_events() {
        Ok(events) if events.is_empty() => {
            println!("nenhum evento pendente");
            0
        }
        Ok(events) => {
            if state || logical {
                let mut pipeline = Pipeline::new();
                match render_batch(&mut pipeline, &events, state, logical) {
                    Ok(0) => println!("nenhuma mudança"),
                    Ok(_) => {}
                    Err(err) => {
                        eprintln!("erro: {err}");
                        return 1;
                    }
                }
            } else {
                for event in &events {
                    println!("{event:?}");
                }
            }
            0
        }
        Err(err) => {
            eprintln!("erro: {err}");
            1
        }
    }
}

/// Processa cada evento no pipeline e imprime os diffs solicitados.
///
/// Diffs vazios não geram saída (sem notificações falsas). Retorna a
/// quantidade de diffs impressos ou o erro de algum ramo (ex.:
/// [`CoreError::DeviceMismatch`], valor inválido).
fn render_batch(
    pipeline: &mut Pipeline,
    events: &[InputEvent],
    state: bool,
    logical: bool,
) -> Result<usize, CoreError> {
    let mut printed = 0;
    for event in events {
        // Fase 4: a fonte SDL só emite `Connected` para gamepads (a
        // Gamepad API não anuncia joysticks sem mapeamento), logo a CLI —
        // que conhece o backend via feature — associa explicitamente o
        // layout canônico do SDL. Sem a feature `sdl`, nada é associado
        // (no-op).
        #[cfg(feature = "sdl")]
        if matches!(event, InputEvent::Connected { .. }) {
            match crate::backends::sdl::sdl_gamepad_layout() {
                Ok(layout) => {
                    pipeline.set_layout(event.device(), layout);
                }
                Err(err) => {
                    tracing::warn!(error = %err, "CLI: falha ao montar o layout canônico SDL");
                }
            }
        }

        let diff = pipeline.process(event)?;
        if state && !diff.physical.is_empty() {
            print_diff(&diff.physical);
            printed += 1;
        }
        if logical && !diff.logical.is_empty() {
            print_logical_diff(&diff.logical);
            printed += 1;
        }
    }
    Ok(printed)
}

/// Imprime um [`StateDiff`] uma linha por mudança, em ordem
/// determinística (botões → eixos → gatilhos → ciclo de vida).
fn print_diff(diff: &StateDiff) {
    for button in &diff.pressed {
        println!("[dev {}] +botão {}", diff.device.raw(), button.0);
    }
    for button in &diff.released {
        println!("[dev {}] -botão {}", diff.device.raw(), button.0);
    }
    for (axis, value) in &diff.axes {
        println!("[dev {}] eixo {} = {value}", diff.device.raw(), axis.0);
    }
    for (trigger, value) in &diff.triggers {
        println!(
            "[dev {}] gatilho {} = {value}",
            diff.device.raw(),
            trigger.0
        );
    }
    if let Some(lifecycle) = diff.lifecycle {
        let label = match lifecycle {
            Lifecycle::Connected => "conectado",
            Lifecycle::Disconnected => "desconectado",
            Lifecycle::Lost => "perdido",
        };
        println!("[dev {}] {label}", diff.device.raw());
    }
}

/// Imprime um [`LogicalDiff`] uma linha por mudança, em ordem
/// determinística (botões → eixos → gatilhos). Usa os nomes lógicos
/// (ex.: `South`, `LeftStickX`) via `Debug` dos enums.
fn print_logical_diff(diff: &LogicalDiff) {
    for button in &diff.pressed {
        println!("[dev {}] +{button:?}", diff.device.raw());
    }
    for button in &diff.released {
        println!("[dev {}] -{button:?}", diff.device.raw());
    }
    for (axis, value) in &diff.axes {
        println!("[dev {}] {axis:?} = {value}", diff.device.raw());
    }
    for (trigger, value) in &diff.triggers {
        println!("[dev {}] {trigger:?} = {value}", diff.device.raw());
    }
}

/// Formata um [`DeviceInfo`] para a saída de `list`.
fn format_device(info: &DeviceInfo) -> String {
    let mut line = format!("{}  {}  [{}]", info.id.raw(), info.name, info.bus);
    if let Some(kind) = info.kind {
        line.push_str(&format!("  {kind}"));
    }
    if let (Some(vendor), Some(product)) = (info.vendor_id, info.product_id) {
        line.push_str(&format!("  {vendor:04x}:{product:04x}"));
    }
    if let Some(guid) = info.guid.as_deref() {
        line.push_str(&format!("  guid={guid}"));
    }
    line
}
