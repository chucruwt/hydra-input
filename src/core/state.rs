/// Estado consolidado de um único dispositivo.
///
/// O estado é sempre rastreado **por dispositivo**: não existe estado
/// global achatado. Isso torna a limpeza pós-desconexão trivial —
/// basta remover a entrada do dispositivo (política em
/// [`app::registry`](crate::app::registry)).
///
/// Na Fase 0 é um placeholder opaco: os campos serão preenchidos na
/// Fase 2 (redução de eventos). Por ora, "estado neutro" == "estado
/// vazio".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceState {}

impl DeviceState {
    /// Estado neutro: nenhum botão pressionado, eixos em repouso.
    ///
    /// É o ponto de partida de qualquer dispositivo e o ponto de reset
    /// após desconexão — garante que nenhum dispositivo desconectado
    /// deixe uma entrada "presa" no dispositivo virtual correspondente.
    pub fn neutral() -> Self {
        Self::default()
    }
}
