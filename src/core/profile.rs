use serde::{Deserialize, Serialize};

/// Identifica um jogo (ex.: nome do executável ou id do launcher).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GameId(pub String);

/// Perfil de configuração individual por jogo.
///
/// Serializado como TOML (legível por humanos, fácil de editar à mão).
/// O campo `schema_version` permite evoluir o formato sem quebrar
/// perfis antigos.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigProfile {
    /// Versão do schema do perfil (atualmente [`CURRENT_SCHEMA_VERSION`](Self::CURRENT_SCHEMA_VERSION)).
    pub schema_version: u32,
    /// Jogo ao qual o perfil se aplica.
    pub game: GameId,
}

impl ConfigProfile {
    /// Versão atual do schema de perfis.
    pub const CURRENT_SCHEMA_VERSION: u32 = 1;
}
