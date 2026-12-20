//! Montagem dos backends.
//!
//! Na Fase 1, [`build_source`] seleciona o backend de **leitura** de
//! acordo com as features ativadas:
//!
//! - feature `sdl`: [`SdlSource`](crate::backends::sdl::SdlSource) —
//!   leitura real via SDL3 (Gamepad API);
//! - caso contrário: [`NullSource`](crate::backends::null::NullSource) —
//!   backend no-op (roda sem hardware/SDL).
//!
//! O sink (emulação) não é montado aqui: a emulação real chega em fase
//! posterior (a Fase 1 não emula).

use crate::core::error::BackendError;
use crate::ports::source::DeviceSource;

/// Monta o backend de leitura (`DeviceSource`) conforme as features.
///
/// Erra apenas se o backend selecionado não puder ser inicializado (ex.:
/// o SDL não consegue iniciar). Com o backend `null` nunca erra.
pub fn build_source() -> Result<Box<dyn DeviceSource<Error = BackendError>>, BackendError> {
    #[cfg(feature = "sdl")]
    {
        Ok(Box::new(crate::backends::sdl::SdlSource::new()?))
    }
    #[cfg(not(feature = "sdl"))]
    {
        Ok(Box::new(crate::backends::null::NullSource::default()))
    }
}
