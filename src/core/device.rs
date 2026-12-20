use std::fmt;

/// Identificador estável de um dispositivo dentro de uma sessão.
///
/// Newtype opaco: a composição concreta (caminho no sistema, vendor +
/// product, serial etc.) é definida pelo backend de origem. O núcleo
/// nunca interpreta o valor, apenas o compara e usa como chave.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(u64);

impl DeviceId {
    /// Cria um identificador a partir de um valor bruto.
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Valor bruto do identificador (para logs e apresentação).
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Como um dispositivo está conectado.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum BusKind {
    /// Conectado por USB (cabo ou dongle).
    Usb,
    /// Conectado por Bluetooth.
    Bluetooth,
    /// Dispositivo virtual criado por este ou outro software.
    Virtual,
    /// Tipo de barramento ainda não determinado.
    #[default]
    Unknown,
}

impl fmt::Display for BusKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            BusKind::Usb => "USB",
            BusKind::Bluetooth => "Bluetooth",
            BusKind::Virtual => "Virtual",
            BusKind::Unknown => "Desconhecido",
        };
        f.write_str(label)
    }
}

/// Descrição de um dispositivo físico observável.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Identificador estável do dispositivo na sessão.
    pub id: DeviceId,
    /// Nome reportado pelo sistema (ex.: nome do produto).
    pub name: String,
    /// Barramento de conexão.
    pub bus: BusKind,
}
