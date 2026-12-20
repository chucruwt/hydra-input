//! `SdlSource`: leitura de controles via SDL3 (somente a Gamepad API).
//!
//! # Modelo
//!
//! O backend é um **adaptador**: traduz descoberta e estado do SDL em
//! [`InputEvent`] do core. A descoberta segue o modelo orientado a
//! eventos do SDL, complementado por [`enumerate`](DeviceSource::enumerate)
//! (varredura imediata):
//!
//! - Dispositivos presentes na inicialização são descobertos via
//!   [`enumerate`](DeviceSource::enumerate) (o SDL não emite
//!   `GamepadAdded` para eles).
//! - Dispositivos conectados depois são anunciados por `GamepadAdded` /
//!   `GamepadRemoved`, drenados por [`poll_events`](DeviceSource::poll_events).
//!
//! # Somente a Gamepad API
//!
//! Decisão da Fase 1: os eventos de entrada vêm **exclusivamente** da
//! Gamepad API do SDL (`SDL_EVENT_GAMEPAD_*`); eventos `Joy*` são
//! ignorados, evitando duplicidade. Joysticks **sem mapeamento de
//! gamepad** (ausentes de `SDL_GetGamepads`) são listados por
//! [`enumerate`](DeviceSource::enumerate) com
//! [`DeviceKind::Joystick`](crate::core::device::DeviceKind::Joystick) —
//! nunca descartados silenciosamente — mas não geram eventos de entrada
//! nesta fase (leitura bruta de joystick chega em fase posterior).
//!
//! # Thread e tempo
//!
//! `SdlSource` **não é `Send`**: o SDL exige a main thread (mitigado em
//! testes pela feature `test-mode` do crate `sdl3`) e o `EventPump` é um
//! singleton. Os timestamps vêm do [`Clock`] injetado (determinístico
//! com [`MockClock`](crate::ports::clock::MockClock)), não do timestamp
//! do SDL.

use sdl3::event::Event;
use sdl3::joystick::{ConnectionState, JoystickId};
use sdl3::{EventPump, GamepadSubsystem, JoystickSubsystem, Sdl};

use crate::backends::sdl::mapping::{axis_conversion, button_id, AxisConversion};
use crate::backends::sdl::registry::Registry;
use crate::core::device::{BusKind, DeviceId, DeviceInfo, DeviceKind};
use crate::core::error::BackendError;
use crate::core::event::InputEvent;
use crate::ports::clock::{Clock, SystemClock};
use crate::ports::source::DeviceSource;

/// Fonte de leitura de controles via SDL3.
///
/// Constructores: [`new`](SdlSource::new) (relógio de sistema) e
/// [`with_clock`](SdlSource::with_clock) (relógio injetado, para testes).
pub struct SdlSource {
    /// Contexto SDL (mantido vivo; `Clone` por contagem de refs).
    _sdl: Sdl,
    /// Subsistema de gamepad (eventos + abertura).
    gamepads: GamepadSubsystem,
    /// Subsistema de joystick (enumeração de não-mapeados).
    joysticks: JoystickSubsystem,
    /// Bomba de eventos (singleton do SDL).
    event_pump: EventPump,
    /// Registro de dispositivos da sessão.
    registry: Registry,
    /// Relógio para timestamps dos eventos.
    clock: Box<dyn Clock>,
    /// Eventos de ciclo de vida enfileirados internamente (ex.:
    /// `Disconnected` de [`close`](DeviceSource::close)), entregues na
    /// próxima [`poll_events`](DeviceSource::poll_events).
    pending: Vec<InputEvent>,
}

impl SdlSource {
    /// Cria a fonte com o relógio de sistema.
    ///
    /// Inicializa os subsistemas de gamepad, joystick e eventos do SDL.
    /// Erra se o SDL não puder ser inicializado (ex.: ambiente sem
    /// suporte) — quem chama decide se falha ou pula o teste.
    pub fn new() -> Result<Self, BackendError> {
        Self::with_clock(Box::new(SystemClock::new()))
    }

    /// Cria a fonte com um [`Clock`] injetado (testes determinísticos).
    pub fn with_clock(clock: Box<dyn Clock>) -> Result<Self, BackendError> {
        let sdl = sdl3::init()?;
        let gamepads = sdl.gamepad()?;
        let joysticks = sdl.joystick()?;
        let event_pump = sdl.event_pump()?;
        Ok(Self {
            _sdl: sdl,
            gamepads,
            joysticks,
            event_pump,
            registry: Registry::new(),
            clock,
            pending: Vec::new(),
        })
    }

    /// instante atual do relógio injetado.
    fn now(&self) -> crate::core::event::Timestamp {
        self.clock.now()
    }

    /// Nome de um gamepad SDL, com fallback estável se a consulta falhar.
    fn gamepad_name(&self, which: JoystickId) -> String {
        self.gamepads
            .name_for_id(which)
            .unwrap_or_else(|_| format!("Gamepad {}", which.raw()))
    }

    /// Registra (se novo) e abre o gamepad `which`; retorna seu
    /// `DeviceId`. Idempotente: um `which` já registrado mantém o mesmo
    /// `DeviceId` e não é reaberto se o handle já existir.
    fn register_gamepad(&mut self, which: JoystickId) -> DeviceId {
        if let Some(id) = self.registry.device_of(which) {
            // Já conhecido: garante handle aberto (se ainda não tem).
            if self.registry.get(id).is_none_or(|t| t.gamepad.is_none()) {
                self.try_open_gamepad(id, which);
            }
            return id;
        }
        // Novo gamepad: abre (para `connection_state` e handle), coleta
        // metadados e registra.
        let gamepad = self.gamepads.open(which).ok();
        let bus = gamepad
            .as_ref()
            .and_then(|g| g.connection_state().ok())
            .map(bus_from_connection)
            .unwrap_or(BusKind::Unknown);
        let mut info = DeviceInfo::new(DeviceId::default(), self.gamepad_name(which), bus);
        info.vendor_id = self.gamepads.vendor_for_id(which);
        info.product_id = self.gamepads.product_for_id(which);
        let guid = self.gamepads.guid_for_id(which);
        info.guid = if guid.is_zero() {
            None
        } else {
            Some(guid.string())
        };
        info.kind = Some(DeviceKind::Gamepad);
        let id = self.registry.register(which, info);
        if let Some(gamepad) = gamepad {
            self.registry.attach_gamepad(id, gamepad);
        }
        id
    }

    /// Registra (se novo) um joystick **sem mapeamento de gamepad**.
    ///
    /// Abre o joystick brevemente apenas para coletar nome/GUID reais; o
    /// handle é descartado (joysticks não-mapeados não geram eventos de
    /// entrada na Fase 1). Nunca descarta o dispositivo silenciosamente:
    /// em caso de falha ao abrir, usa um nome de fallback.
    fn register_joystick(&mut self, which: JoystickId) -> DeviceId {
        if let Some(id) = self.registry.device_of(which) {
            return id;
        }
        let mut info = DeviceInfo::new(
            DeviceId::default(),
            format!("Joystick {}", which.raw()),
            BusKind::Unknown,
        );
        info.kind = Some(DeviceKind::Joystick);
        if let Ok(joy) = self.joysticks.open(which) {
            info.name = joy.name();
            let guid = joy.guid();
            if !guid.is_zero() {
                info.guid = Some(guid.string());
            }
            // `joy` descartado ao fim do bloco: sem handle persistente.
        } else {
            tracing::debug!(
                which = which.raw(),
                "SDL: joystick sem mapeamento sem nome/GUID"
            );
        }
        self.registry.register(which, info)
    }

    /// Tenta abrir o gamepad `which` e anexa o handle ao dispositivo `id`
    /// atualizando o barramento. Falha é registrada (não propagate): o
    /// dispositivo permanece listado.
    fn try_open_gamepad(&mut self, id: DeviceId, which: JoystickId) {
        match self.gamepads.open(which) {
            Ok(gamepad) => {
                let bus = gamepad
                    .connection_state()
                    .map(bus_from_connection)
                    .unwrap_or(BusKind::Unknown);
                if let Some(tracked) = self.registry.get_mut(id) {
                    tracked.info.bus = bus;
                    tracked.gamepad = Some(gamepad);
                }
            }
            Err(err) => {
                tracing::warn!(which = which.raw(), error = %err, "SDL: falha ao abrir gamepad");
            }
        }
    }

    /// Garante que o gamepad `which` esteja conhecido; retorna seu
    /// `DeviceId` (registrando-o se inédito, sem emitir `Connected`).
    fn ensure_known_gamepad(&mut self, which: JoystickId) -> DeviceId {
        match self.registry.device_of(which) {
            Some(id) => id,
            None => self.register_gamepad(which),
        }
    }

    /// Metadados de um dispositivo já registrado (com o `DeviceId`
    /// correto).
    fn info_of(&self, id: DeviceId) -> DeviceInfo {
        self.registry
            .get(id)
            .map(|t| t.info.clone())
            .unwrap_or_else(|| DeviceInfo::new(id, "?", BusKind::Unknown))
    }
}

impl DeviceSource for SdlSource {
    type Error = BackendError;

    fn enumerate(&mut self) -> Result<Vec<DeviceInfo>, Self::Error> {
        let mut infos = Vec::new();
        for which in self.joysticks.joysticks()? {
            let id = if self.gamepads.is_gamepad(which) {
                self.register_gamepad(which)
            } else {
                self.register_joystick(which)
            };
            infos.push(self.info_of(id));
        }
        if self.registry.is_empty() {
            tracing::debug!("SDL: nenhum dispositivo detectado");
        } else {
            tracing::debug!(count = self.registry.len(), "SDL: dispositivos rastreados");
        }
        Ok(infos)
    }

    fn open(&mut self, ids: &[DeviceId]) -> Result<(), Self::Error> {
        for &id in ids {
            // Leniente: ids desconhecidos são ignorados (podem ser
            // anunciados por poll_events mais tarde).
            let is_gamepad = self
                .registry
                .get(id)
                .is_some_and(|t| t.info.kind == Some(DeviceKind::Gamepad));
            if is_gamepad && self.registry.get(id).is_some_and(|t| t.gamepad.is_none()) {
                if let Some(which) = self.registry.which_of(id) {
                    self.try_open_gamepad(id, which);
                }
            }
        }
        Ok(())
    }

    fn poll_events(&mut self) -> Result<Vec<InputEvent>, Self::Error> {
        self.event_pump.pump_events();
        // Drena primeiro os eventos de ciclo de vida enfileirados
        // internamente (ex.: `Disconnected` de `close`).
        let mut events = std::mem::take(&mut self.pending);
        while let Some(event) = self.event_pump.poll_event() {
            let at = self.now();
            match event {
                Event::GamepadAdded { which, .. } => {
                    let was_known = self.registry.device_of(which).is_some();
                    let id = self.register_gamepad(which);
                    if !was_known {
                        events.push(InputEvent::Connected { device: id, at });
                    }
                }
                Event::GamepadRemoved { which, .. } => {
                    if let Some(id) = self.registry.unregister(which) {
                        events.push(InputEvent::Lost { device: id, at });
                    }
                }
                Event::GamepadButtonDown { which, button, .. } => {
                    let device = self.ensure_known_gamepad(which);
                    events.push(InputEvent::Button {
                        device,
                        button: button_id(button),
                        pressed: true,
                        at,
                    });
                }
                Event::GamepadButtonUp { which, button, .. } => {
                    let device = self.ensure_known_gamepad(which);
                    events.push(InputEvent::Button {
                        device,
                        button: button_id(button),
                        pressed: false,
                        at,
                    });
                }
                Event::GamepadAxisMotion {
                    which, axis, value, ..
                } => {
                    let device = self.ensure_known_gamepad(which);
                    if let Some(conversion) = axis_conversion(axis, value) {
                        match conversion {
                            AxisConversion::Axis { axis, value } => events.push(InputEvent::Axis {
                                device,
                                axis,
                                value,
                                at,
                            }),
                            AxisConversion::Trigger { trigger, value } => {
                                events.push(InputEvent::Trigger {
                                    device,
                                    trigger,
                                    value,
                                    at,
                                })
                            }
                        }
                    }
                }
                // Demais eventos (Joy*, teclado, mouse, ...) são
                // ignorados: somente a Gamepad API nesta fase.
                _ => {}
            }
        }
        Ok(events)
    }

    fn close(&mut self, id: DeviceId) -> Result<(), Self::Error> {
        // Remove o dispositivo (descarta o handle do gamepad via Drop) e
        // enfileira a desconexão esperada.
        if self.registry.remove_device(id).is_some() {
            let at = self.now();
            self.pending
                .push(InputEvent::Disconnected { device: id, at });
        }
        Ok(())
    }
}

/// Mapeia o estado de conexão do SDL para o [`BusKind`] do core.
fn bus_from_connection(state: ConnectionState) -> BusKind {
    match state {
        ConnectionState::Wired => BusKind::Usb,
        ConnectionState::Wireless => BusKind::Bluetooth,
        ConnectionState::Unknown | ConnectionState::Invalid => BusKind::Unknown,
    }
}
