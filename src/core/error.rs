use thiserror::Error;

/// Erros originados pelo núcleo (tipos e regras puras).
#[derive(Debug, Error)]
pub enum CoreError {
    /// Perfil inválido ou incompatível.
    #[error("perfil inválido: {0}")]
    InvalidProfile(String),
}

/// Erros reportados pelos backends.
///
/// Cada backend tem erros nativos próprios; esta enum os unifica para
/// que a aplicação trate qualquer backend por um único tipo. As
/// variantes são gateadas por feature/plataforma: apenas backends
/// habilitados aparecem na enum.
#[derive(Debug, Error)]
pub enum BackendError {
    /// Backend no-op (testes, plataformas sem suporte).
    #[error("backend nulo: {0}")]
    Null(String),

    /// Backend SDL (leitura e joystick virtual interno).
    #[cfg(feature = "sdl")]
    #[error("backend SDL: {0}")]
    Sdl(String),

    /// Backend Linux (leitura de baixo nível e emulação real).
    #[cfg(all(feature = "linux", target_os = "linux"))]
    #[error("backend Linux: {0}")]
    Linux(String),
}
