//! Implementações dos comandos da CLI (Fase 1).
//!
//! Retornam o código de saída do processo: `0` em sucesso, `1` em erro.
//! Os comandos são genéricos sobre [`DeviceSource`]: funcionam com o
//! backend SDL (leitura real) ou o no-op, sem conhecer a implementação.

use std::time::{Duration, Instant};

use crate::core::device::DeviceInfo;
use crate::core::error::BackendError;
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
/// contrário, monitora continuamente (até Ctrl-C).
pub fn monitor(source: &mut Source, duration: Option<u64>, once: bool) -> i32 {
    if once {
        return drain_once(source);
    }
    let start = Instant::now();
    let tick = Duration::from_millis(50);
    loop {
        match source.poll_events() {
            Ok(events) => {
                for event in &events {
                    println!("{event:?}");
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
fn drain_once(source: &mut Source) -> i32 {
    match source.poll_events() {
        Ok(events) if events.is_empty() => {
            println!("nenhum evento pendente");
            0
        }
        Ok(events) => {
            for event in &events {
                println!("{event:?}");
            }
            0
        }
        Err(err) => {
            eprintln!("erro: {err}");
            1
        }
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
