//! Conversão de erros do SDL3 para o [`BackendError`] do núcleo.
//!
//! O adaptador SDL usa estes `From` para propagar falhas do SDL com o
//! tipo de erro único do core (`BackendError::Sdl`), mantendo a CLI e a
//! aplicação independentes do crate `sdl3`.

use crate::core::error::BackendError;

impl From<sdl3::Error> for BackendError {
    fn from(err: sdl3::Error) -> Self {
        BackendError::Sdl(err.to_string())
    }
}

impl From<sdl3::IntegerOrSdlError> for BackendError {
    fn from(err: sdl3::IntegerOrSdlError) -> Self {
        BackendError::Sdl(err.to_string())
    }
}
