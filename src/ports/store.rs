use crate::core::profile::{ConfigProfile, GameId};

/// Persistência de perfis de configuração por jogo.
pub trait ProfileStore {
    /// Erro nativo deste store.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Carrega o perfil de `game_id`, se existir.
    fn load(&self, game_id: &GameId) -> Result<Option<ConfigProfile>, Self::Error>;

    /// Salva (cria ou substitui) um perfil.
    fn save(&self, profile: &ConfigProfile) -> Result<(), Self::Error>;

    /// Lista os jogos que possuem perfil salvo.
    fn list(&self) -> Result<Vec<GameId>, Self::Error>;
}
