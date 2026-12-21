//! Interface de linha de comando.
//!
//! Os comandos são genéricos sobre o trait [`DeviceSource`]: funcionam
//! com o backend SDL (leitura real, feature `sdl`) ou o no-op, sem
//! conhecer a implementação. `monitor` aceita `--duration` para um
//! tempo limitado e `--once` para uma única drenagem. `--state` imprime
//! as transições do estado físico (redutor da Fase 2); `--logical`
//! imprime as mudanças do estado lógico traduzido (Fase 4) — os dois
//! podem ser combinados.

use clap::{Parser, Subcommand};

use crate::app::config::build_source;

mod commands;

#[derive(Debug, Parser)]
#[command(
    name = "hydra-input",
    version,
    about = "Gerenciamento de controles para jogos (Fase 4: pipeline de estado lógico)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Lista os dispositivos detectados no momento.
    ///
    /// Joysticks sem mapeamento de gamepad aparecem com sua classe
    /// indicada — não são descartados.
    List,
    /// Drena e imprime os eventos dos dispositivos.
    Monitor {
        /// Dura (em segundos) do monitoramento; sem isto, monitora
        /// continuamente (até Ctrl-C).
        #[arg(long, value_name = "SEGS")]
        duration: Option<u64>,
        /// Drena uma única vez e sai.
        #[arg(long)]
        once: bool,
        /// Imprime as transições de estado físico (redutor do núcleo) em
        /// vez dos eventos crus.
        #[arg(long)]
        state: bool,
        /// Imprime as mudanças do estado lógico traduzido (controles
        /// lógicos), em vez dos eventos crus. Combinável com `--state`.
        #[arg(long)]
        logical: bool,
    },
}

/// Ponto de entrada usado pelo binário.
pub fn run() {
    let cli = Cli::parse();
    let mut source = match build_source() {
        Ok(source) => source,
        Err(err) => {
            eprintln!("erro ao inicializar o backend: {err}");
            std::process::exit(1);
        }
    };
    let code = match cli.command {
        Command::List => commands::list(&mut source),
        Command::Monitor {
            duration,
            once,
            state,
            logical,
        } => commands::monitor(&mut source, duration, once, state, logical),
    };
    std::process::exit(code);
}
