//! Interface de linha de comando.
//!
//! Na Fase 0 os comandos usam apenas o backend no-op: o objetivo é
//! provar que o projeto roda sem hardware. A detecção e o monitoramento
//! reais chegam na Fase 1.

use clap::{Parser, Subcommand};

use crate::app::config::null_backend;

mod commands;

#[derive(Debug, Parser)]
#[command(
    name = "hydra-input",
    version,
    about = "Gerenciamento de controles para jogos (Fase 0: fundação)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Lista os dispositivos detectados no momento.
    List,
    /// Imprime os eventos pendentes uma vez (monitoramento contínuo
    /// chega na Fase 1).
    Monitor,
}

/// Ponto de entrada usado pelo binário.
pub fn run() {
    let cli = Cli::parse();
    let mut backend = null_backend();
    let code = match cli.command {
        Command::List => commands::list(&backend.source),
        Command::Monitor => commands::monitor(&mut backend.source),
    };
    std::process::exit(code);
}
