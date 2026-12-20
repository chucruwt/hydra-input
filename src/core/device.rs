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

/// Classe lógica de um dispositivo de entrada.
///
/// Definida na Fase 1 junto com os backends de leitura: um *gamepad* é
/// um controle reconhecido pelo sistema de entrada (possui mapeamento
/// completo de botões/eixos/gatilhos); um *joystick* genérico é um
/// dispositivo lido apenas em nível bruto. Na Fase 1 o backend SDL só
/// emite eventos de entrada para gamepads — joysticks sem mapeamento
/// são **listados** (não descartados), mas sem eventos de entrada.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum DeviceKind {
    /// Controle com mapeamento de gamepad (eventos de entrada completos).
    Gamepad,
    /// Joystick genérico sem mapeamento de gamepad (somente listagem na
    /// Fase 1; leitura bruta chega em fase posterior).
    Joystick,
    /// Classe ainda não determinada pelo backend.
    #[default]
    Unknown,
}

impl fmt::Display for DeviceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            DeviceKind::Gamepad => "Gamepad",
            DeviceKind::Joystick => "Joystick (sem mapeamento)",
            DeviceKind::Unknown => "Desconhecido",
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
    /// Vendor ID USB, quando o backend consegue identificá-lo.
    pub vendor_id: Option<u16>,
    /// Product ID USB, quando o backend consegue identificá-lo.
    pub product_id: Option<u16>,
    /// Identificador globalmente único reportado pelo backend (ex.: o
    /// GUID do SDL). `None` quando o backend não fornece.
    pub guid: Option<String>,
    /// Classe lógica do dispositivo (gamepad, joystick genérico etc.).
    pub kind: Option<DeviceKind>,
}

impl DeviceInfo {
    /// Cria uma descrição básica com os campos opcionais em `None`.
    pub fn new(id: DeviceId, name: impl Into<String>, bus: BusKind) -> Self {
        Self {
            id,
            name: name.into(),
            bus,
            vendor_id: None,
            product_id: None,
            guid: None,
            kind: None,
        }
    }
}
