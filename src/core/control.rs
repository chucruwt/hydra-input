//! Abstração lógica de controles (Fase 3: *Control Mapping Foundation*).
//!
//! O núcleo ganha um **vocabulário lógico** estável — "South",
//! "LeftStickX", "LT" — separado dos índices físicos opacos
//! ([`ButtonId`](crate::core::input::ButtonId),
//! [`AxisId`](crate::core::input::AxisId),
//! [`TriggerId`](crate::core::input::TriggerId)), que continuam a ser
//! definidos por cada backend.
//!
//! # Garantias
//!
//! - **Nenhuma suposição universal de layout**: o núcleo não conhece os
//!   índices de nenhum backend. Quem descreve o layout fornece os
//!   identificadores físicos explicitamente
//!   ([`GamepadBindings`](GamepadBindings) / [`ControlLayout::from_bindings`]).
//! - **Semântica por tipo**: botões não aceitam inversão
//!   ([`ButtonBinding`](ButtonBinding) não tem transform); a inversão só
//!   existe em bindings analógicos
//!   ([`AnalogBinding`](AnalogBinding) + [`AxisTransform`]).
//! - **Sem sobrescrita silenciosa**: bindings duplicados (mesmo controle
//!   lógico ou mesma fonte física) são rejeitados com
//!   [`CoreError::DuplicateBinding`](crate::core::error::CoreError::DuplicateBinding);
//!   fontes incompatíveis com a categoria do controle são rejeitadas com
//!   [`CoreError::InvalidBindingSource`](crate::core::error::CoreError::InvalidBindingSource).
//! - **Determinismo**: `ControlLayout` usa `BTreeMap` (ordem estável);
//!   [`translate`](translate) é uma função pura, sem estado nem redutor.
//!
//! O remapeamento completo, deadzones e curvas de resposta permanecem
//! para fases futuras (ver ADR 0007).

use std::collections::{BTreeMap, BTreeSet};

use crate::core::error::CoreError;
use crate::core::event::InputEvent;
use crate::core::input::{AxisId, ButtonId, TriggerId};

/// Botão lógico: função do controle, independente de índice físico.
///
/// # Estabilidade dos índices
///
/// Cada variante tem um `index()` **estável e único**: variantes novas
/// são sempre acrescentadas ao fim (enum `#[non_exhaustive]`) e índices
/// existentes nunca mudam. O índice serve para ordenação e comparações
/// determinísticas — **não** é um formato de serialização pública.
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LogicalButton {
    /// Face: botão sul (A/Cross).
    South = 0,
    /// Face: botão leste (B/Circle).
    East = 1,
    /// Face: botão oeste (X/Square).
    West = 2,
    /// Face: botão norte (Y/Triangle).
    North = 3,
    /// Voltar/Selecionar.
    Back = 4,
    /// Botão central/guia.
    Guide = 5,
    /// Iniciar/Opções.
    Start = 6,
    /// Clique do stick esquerdo (L3).
    LeftStick = 7,
    /// Clique do stick direito (R3).
    RightStick = 8,
    /// Ombro esquerdo (LB/L1).
    LeftShoulder = 9,
    /// Ombro direito (RB/R1).
    RightShoulder = 10,
    /// D-pad: cima.
    DpadUp = 11,
    /// D-pad: baixo.
    DpadDown = 12,
    /// D-pad: esquerda.
    DpadLeft = 13,
    /// D-pad: direita.
    DpadRight = 14,
    /// Botão auxiliar 1.
    Misc1 = 15,
    /// Botão auxiliar 2.
    Misc2 = 16,
    /// Botão auxiliar 3.
    Misc3 = 17,
    /// Botão auxiliar 4.
    Misc4 = 18,
    /// Botão auxiliar 5.
    Misc5 = 19,
    /// Botão auxiliar 6.
    Misc6 = 20,
}

impl LogicalButton {
    /// Índice estável do controle lógico (contrato documentado acima).
    pub const fn index(self) -> u16 {
        self as u16
    }
}

/// Eixo lógico analógico (stick): valor em `[-1.0, 1.0]`.
///
/// Mesma política de estabilidade de índices de
/// [`LogicalButton`](LogicalButton).
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LogicalAxis {
    /// Stick esquerdo, eixo X.
    LeftStickX = 0,
    /// Stick esquerdo, eixo Y.
    LeftStickY = 1,
    /// Stick direito, eixo X.
    RightStickX = 2,
    /// Stick direito, eixo Y.
    RightStickY = 3,
}

impl LogicalAxis {
    /// Índice estável do controle lógico.
    pub const fn index(self) -> u16 {
        self as u16
    }
}

/// Gatilho lógico unidirecional: valor em `[0.0, 1.0]`.
///
/// Mesma política de estabilidade de índices de
/// [`LogicalButton`](LogicalButton).
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LogicalTrigger {
    /// Gatilho esquerdo (LT/L2).
    Left = 0,
    /// Gatilho direito (RT/R2).
    Right = 1,
}

impl LogicalTrigger {
    /// Índice estável do controle lógico.
    pub const fn index(self) -> u16 {
        self as u16
    }
}

/// Fonte física de um controle **analógico** (eixo ou gatilho).
///
/// Só existem as duas variantes analógicas: um botão **nunca** pode ser
/// fonte de um binding analógico (garantia de tipo, não de runtime).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PhysicalSource {
    /// Eixo físico (`InputEvent::Axis`).
    Axis(AxisId),
    /// Gatilho físico (`InputEvent::Trigger`).
    Trigger(TriggerId),
}

/// Transformação de valor aplicada a um binding analógico.
///
/// Fase 3: apenas direção (`Normal`/`Inverted`). Curvas de resposta e
/// deadzones chegam em fase posterior.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AxisTransform {
    /// Valor inalterado.
    Normal,
    /// Valor negado (`-value`); ex.: eixo Y invertido.
    Inverted,
}

impl AxisTransform {
    /// Aplica a transformação ao valor.
    pub const fn apply(self, value: f32) -> f32 {
        match self {
            Self::Normal => value,
            Self::Inverted => -value,
        }
    }
}

/// Binding de um **botão** lógico: apenas a fonte física.
///
/// Não tem transform: inversão de botão é inexpressável no tipo.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ButtonBinding {
    /// Identificador físico do botão (definido pelo backend).
    pub source: ButtonId,
}

/// Binding de um controle **analógico** (eixo ou gatilho): fonte física
/// + direção.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AnalogBinding {
    /// Identificador físico da fonte (definido pelo backend).
    pub source: PhysicalSource,
    /// Direção do valor (aplicada por [`translate`](translate)).
    pub transform: AxisTransform,
}

/// Descrição de layout fornecida pelo chamador: pares
/// (controle lógico, identificador físico).
///
/// O núcleo **não conhece** os índices de nenhum backend: quem descreve
/// o layout (o adaptador correspondente) fornece os identificadores
/// físicos explicitamente. Não existe "layout padrão universal".
#[derive(Copy, Clone, Debug)]
pub struct GamepadBindings<'a> {
    /// Botões lógicos e seus identificadores físicos.
    pub buttons: &'a [(LogicalButton, ButtonId)],
    /// Eixos lógicos e seus identificadores físicos.
    pub axes: &'a [(LogicalAxis, AxisId)],
    /// Gatilhos lógicos e seus identificadores físicos.
    pub triggers: &'a [(LogicalTrigger, TriggerId)],
}

/// Layout de um dispositivo: controle lógico → binding.
///
/// Value simples por dispositivo (decisão D2 da Fase 3): não há catálogo
/// por vendor/product nesta fase. Containers ordenados (`BTreeMap`)
/// garantem iteração e igualdade determinísticas.
///
/// A Fase 4 (ADR 0008) acrescenta **índices reversos** (fonte física →
/// controle lógico), projetados **após** a validação de duplicações de
/// [`from_bindings`](Self::from_bindings). Como essa validação já garante
/// unicidade de fonte física por categoria, cada índice é uma projeção
/// 1:1 do mapa lógico — nunca há colisão. Servem para tornar
/// [`translate`](translate) O(log n) em vez de O(n), **sem alterar** sua
/// assinatura pública nem seu comportamento.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlLayout {
    buttons: BTreeMap<LogicalButton, ButtonBinding>,
    axes: BTreeMap<LogicalAxis, AnalogBinding>,
    triggers: BTreeMap<LogicalTrigger, AnalogBinding>,
    /// Botão físico → botão lógico (1:1; construído pós-validação).
    button_index: BTreeMap<ButtonId, LogicalButton>,
    /// Eixo físico → eixo lógico (1:1; construído pós-validação).
    axis_index: BTreeMap<AxisId, LogicalAxis>,
    /// Gatilho físico → gatilho lógico (1:1; construído pós-validação).
    trigger_index: BTreeMap<TriggerId, LogicalTrigger>,
}

impl ControlLayout {
    /// Layout com bindings de **identidade** (1:1, `AxisTransform::Normal`),
    /// construído a partir dos identificadores físicos fornecidos pelo
    /// chamador em [`GamepadBindings`].
    ///
    /// O núcleo não conhece índices físicos: a função apenas monta o mapa
    /// identidade a partir do que recebeu. Bindings duplicados são
    /// rejeitados com [`CoreError::DuplicateBinding`].
    pub fn identity_for_gamepad(bindings: GamepadBindings<'_>) -> Result<Self, CoreError> {
        let buttons: Vec<(LogicalButton, ButtonBinding)> = bindings
            .buttons
            .iter()
            .map(|&(logical, source)| (logical, ButtonBinding { source }))
            .collect();
        let axes: Vec<(LogicalAxis, AnalogBinding)> = bindings
            .axes
            .iter()
            .map(|&(logical, source)| {
                (
                    logical,
                    AnalogBinding {
                        source: PhysicalSource::Axis(source),
                        transform: AxisTransform::Normal,
                    },
                )
            })
            .collect();
        let triggers: Vec<(LogicalTrigger, AnalogBinding)> = bindings
            .triggers
            .iter()
            .map(|&(logical, source)| {
                (
                    logical,
                    AnalogBinding {
                        source: PhysicalSource::Trigger(source),
                        transform: AxisTransform::Normal,
                    },
                )
            })
            .collect();
        Self::from_bindings(&buttons, &axes, &triggers)
    }

    /// Layout construído a partir de bindings explícitos.
    ///
    /// Rejeita explicitamente (nunca sobrescreve em silêncio):
    ///
    /// - mesmo controle lógico associado duas vezes →
    ///   [`CoreError::DuplicateBinding`];
    /// - mesma fonte física usada duas vezes na mesma categoria →
    ///   [`CoreError::DuplicateBinding`];
    /// - fonte incompatível com a categoria do controle (ex.: fonte
    ///   `Trigger` num binding de eixo lógico) →
    ///   [`CoreError::InvalidBindingSource`].
    ///
    /// Conflitos entre categorias são impossíveis por tipo: `ButtonId`,
    /// `AxisId` e `TriggerId` são newtypes distintos, logo uma fonte
    /// física de uma categoria nunca colide com outra.
    pub fn from_bindings(
        buttons: &[(LogicalButton, ButtonBinding)],
        axes: &[(LogicalAxis, AnalogBinding)],
        triggers: &[(LogicalTrigger, AnalogBinding)],
    ) -> Result<Self, CoreError> {
        let mut map_buttons = BTreeMap::new();
        let mut map_axes = BTreeMap::new();
        let mut map_triggers = BTreeMap::new();
        let mut seen_buttons = BTreeSet::new();
        let mut seen_axes = BTreeSet::new();
        let mut seen_triggers = BTreeSet::new();

        for &(logical, binding) in buttons {
            if map_buttons.insert(logical, binding).is_some() {
                return Err(CoreError::DuplicateBinding {
                    detail: format!("botão lógico {logical:?} associado duas vezes"),
                });
            }
            if !seen_buttons.insert(binding.source) {
                return Err(CoreError::DuplicateBinding {
                    detail: format!(
                        "fonte física do botão {logical:?} duplicada (ButtonId({}))",
                        binding.source.0
                    ),
                });
            }
        }

        for &(logical, binding) in axes {
            if !matches!(binding.source, PhysicalSource::Axis(_)) {
                return Err(CoreError::InvalidBindingSource {
                    detail: format!(
                        "eixo lógico {logical:?} exige fonte Axis, veio {:?}",
                        binding.source
                    ),
                });
            }
            if map_axes.insert(logical, binding).is_some() {
                return Err(CoreError::DuplicateBinding {
                    detail: format!("eixo lógico {logical:?} associado duas vezes"),
                });
            }
            if !seen_axes.insert(binding.source) {
                return Err(CoreError::DuplicateBinding {
                    detail: format!(
                        "fonte física do eixo {logical:?} duplicada ({:?})",
                        binding.source
                    ),
                });
            }
        }

        for &(logical, binding) in triggers {
            if !matches!(binding.source, PhysicalSource::Trigger(_)) {
                return Err(CoreError::InvalidBindingSource {
                    detail: format!(
                        "gatilho lógico {logical:?} exige fonte Trigger, veio {:?}",
                        binding.source
                    ),
                });
            }
            if map_triggers.insert(logical, binding).is_some() {
                return Err(CoreError::DuplicateBinding {
                    detail: format!("gatilho lógico {logical:?} associado duas vezes"),
                });
            }
            if !seen_triggers.insert(binding.source) {
                return Err(CoreError::DuplicateBinding {
                    detail: format!(
                        "fonte física do gatilho {logical:?} duplicada ({:?})",
                        binding.source
                    ),
                });
            }
        }

        // Índices reversos (Fase 4): projeções 1:1 construídas APÓS as
        // validações acima. A unicidade de fonte física por categoria já
        // foi provada, logo as chaves dos índices nunca colidem. Os ramos
        // `None` dos `filter_map` são inalcançáveis (a validação já
        // rejeitou fontes de categoria errada); usam `filter_map` para não
        // panicar mesmo que o invariante fosse violado.
        let button_index: BTreeMap<ButtonId, LogicalButton> = map_buttons
            .iter()
            .map(|(&logical, binding)| (binding.source, logical))
            .collect();
        let axis_index: BTreeMap<AxisId, LogicalAxis> = map_axes
            .iter()
            .filter_map(|(&logical, binding)| match binding.source {
                PhysicalSource::Axis(axis) => Some((axis, logical)),
                PhysicalSource::Trigger(_) => None, // impossível: validado acima
            })
            .collect();
        let trigger_index: BTreeMap<TriggerId, LogicalTrigger> = map_triggers
            .iter()
            .filter_map(|(&logical, binding)| match binding.source {
                PhysicalSource::Trigger(trigger) => Some((trigger, logical)),
                PhysicalSource::Axis(_) => None, // impossível: validado acima
            })
            .collect();

        Ok(Self {
            buttons: map_buttons,
            axes: map_axes,
            triggers: map_triggers,
            button_index,
            axis_index,
            trigger_index,
        })
    }

    /// Binding do botão lógico, se presente.
    pub fn button(&self, logical: LogicalButton) -> Option<&ButtonBinding> {
        self.buttons.get(&logical)
    }

    /// Binding do eixo lógico, se presente.
    pub fn axis(&self, logical: LogicalAxis) -> Option<&AnalogBinding> {
        self.axes.get(&logical)
    }

    /// Binding do gatilho lógico, se presente.
    pub fn trigger(&self, logical: LogicalTrigger) -> Option<&AnalogBinding> {
        self.triggers.get(&logical)
    }
}

/// Mudança de controle lógico derivada de um evento físico.
///
/// Contém `f32`: deriva `PartialEq` (não `Eq`), coerente com a comparação
/// numérica exata da Fase 2.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlChange {
    /// Botão pressionado ou solto.
    Button {
        /// Controle lógico afetado.
        logical: LogicalButton,
        /// `true` ao pressionar, `false` ao soltar.
        pressed: bool,
    },
    /// Eixo com novo valor (já transformado).
    Axis {
        /// Controle lógico afetado.
        logical: LogicalAxis,
        /// Novo valor, em `[-1.0, 1.0]`.
        value: f32,
    },
    /// Gatilho com novo valor (já transformado).
    Trigger {
        /// Controle lógico afetado.
        logical: LogicalTrigger,
        /// Novo valor, em `[0.0, 1.0]`.
        value: f32,
    },
}

/// Traduz um evento físico em uma mudança de controle lógico.
///
/// Função **pura** (decisão D3 da Fase 3): não cria estado nem segundo
/// redutor — apenas nomeia o controle lógico. Aplica
/// [`AxisTransform`](AxisTransform) nos bindings analógicos.
///
/// Retorno:
///
/// - `Some(ControlChange)` quando o evento tem binding no layout;
/// - `None` quando não há binding ou o evento é de ciclo de vida
///   (`Connected`/`Disconnected`/`Lost`/`Snapshot` — não há controle
///   lógico correspondente nesta fase).
///
/// A correspondência é por categoria: eventos `Axis` só casam com
/// bindings de eixo (fonte `Axis`); eventos `Trigger` só casam com
/// bindings de gatilho (fonte `Trigger`).
///
/// Desde a Fase 4 (ADR 0008) a busca usa os **índices reversos** do
/// layout (O(log n)) em vez de varredura linear; o comportamento é
/// idêntico ao da Fase 3 (fixado por teste). A assinatura pública não
/// mudou.
pub fn translate(event: &InputEvent, layout: &ControlLayout) -> Option<ControlChange> {
    match event {
        InputEvent::Button {
            button, pressed, ..
        } => layout
            .button_index
            .get(button)
            .map(|&logical| ControlChange::Button {
                logical,
                pressed: *pressed,
            }),
        InputEvent::Axis { axis, value, .. } => {
            let logical = layout.axis_index.get(axis).copied()?;
            layout
                .axes
                .get(&logical)
                .map(|binding| ControlChange::Axis {
                    logical,
                    value: binding.transform.apply(*value),
                })
        }
        InputEvent::Trigger { trigger, value, .. } => {
            let logical = layout.trigger_index.get(trigger).copied()?;
            layout
                .triggers
                .get(&logical)
                .map(|binding| ControlChange::Trigger {
                    logical,
                    value: binding.transform.apply(*value),
                })
        }
        InputEvent::Connected { .. }
        | InputEvent::Disconnected { .. }
        | InputEvent::Lost { .. }
        | InputEvent::Snapshot { .. } => None,
    }
}
