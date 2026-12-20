use crate::core::input::{AxisId, ButtonId, TriggerId};
use crate::core::state::DeviceState;

/// Referência opaca a um dispositivo virtual já criado por um sink.
///
/// Somente o sink que o emitiu pode interpretá-lo. A aplicação associa
/// cada [`DeviceId`](crate::core::device::DeviceId) físico ao seu
/// par virtual — ver [`app::registry`](crate::app::registry).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct VirtualHandle(pub u64);

/// Classe lógica de um dispositivo virtual.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VirtualDeviceKind {
    /// Gamepad (alvo da emulação).
    Gamepad,
    /// Joystick genérico.
    Joystick,
}

/// Entradas que um dispositivo virtual expõe ao sistema operacional.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceCapabilities {
    /// Botões suportados.
    pub buttons: Vec<ButtonId>,
    /// Eixos suportados.
    pub axes: Vec<AxisId>,
    /// Gatilhos suportados.
    pub triggers: Vec<TriggerId>,
    /// Suporta "hats" (direcional como hat).
    pub hat: bool,
}

/// Identificadores USB/HID opcionais (ex.: para emular um alvo
/// específico).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirtualIdentity {
    /// Vendor ID USB.
    pub vendor_id: u16,
    /// Product ID USB.
    pub product_id: u16,
}

/// Descrição declarativa de um dispositivo virtual a criar.
///
/// A aplicação descreve **o que** criar; cada backend decide **como**
/// (uinput no Linux como backend real de emulação; joystick virtual do
/// SDL para testes internos).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirtualDeviceSpec {
    /// Nome visível ao sistema operacional.
    pub name: String,
    /// Classe lógica do dispositivo.
    pub kind: VirtualDeviceKind,
    /// Capacidades expostas ao sistema operacional.
    pub capabilities: DeviceCapabilities,
    /// Identificadores opcionais para emular um alvo específico.
    pub identity: Option<VirtualIdentity>,
}

impl VirtualDeviceSpec {
    /// Construtor canônico de um gamepad padrão.
    pub fn gamepad(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: VirtualDeviceKind::Gamepad,
            capabilities: DeviceCapabilities::default(),
            identity: None,
        }
    }
}

/// Sink de dispositivos virtuais (emulação).
///
/// Na Fase 0 apenas [`NullSink`](crate::backends::null::NullSink) é
/// implementado; o backend real de emulação chega em fase posterior.
pub trait VirtualDeviceSink {
    /// Erro nativo deste sink.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Cria um dispositivo virtual conforme `spec`.
    fn create(&mut self, spec: VirtualDeviceSpec) -> Result<VirtualHandle, Self::Error>;

    /// Aplica um estado ao dispositivo virtual correspondente.
    fn apply(&mut self, handle: VirtualHandle, state: &DeviceState) -> Result<(), Self::Error>;

    /// Destroi um dispositivo virtual. Usado, entre outros casos, na
    /// desconexão do dispositivo físico correspondente.
    fn destroy(&mut self, handle: VirtualHandle) -> Result<(), Self::Error>;
}
