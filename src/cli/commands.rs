//! Implementações dos comandos da CLI (Fase 0).
//!
//! Retornam o código de saída do processo: `0` em sucesso, `1` em erro.

use crate::backends::null::NullSource;
use crate::ports::source::DeviceSource;

/// `hydra-input list`
pub fn list(source: &NullSource) -> i32 {
    match source.enumerate() {
        Ok(devices) if devices.is_empty() => {
            println!("nenhum dispositivo (backend nulo; detecção real chega na Fase 1)");
            0
        }
        Ok(devices) => {
            for info in devices {
                println!("{}  {}  [{}]", info.id.raw(), info.name, info.bus);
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
pub fn monitor(source: &mut NullSource) -> i32 {
    match source.poll_events() {
        Ok(events) if events.is_empty() => {
            println!(
                "nenhum evento pendente (backend nulo; monitoramento contínuo chega na Fase 1)"
            );
            0
        }
        Ok(events) => {
            for event in events {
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
