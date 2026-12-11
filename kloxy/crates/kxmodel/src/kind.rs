//! What a device is: its class (terminal, motor, protection …) the domain logic works with, its role as a placement,
//! the family its symbols share, and which texts a device can have. How a format writes these values (EWF: symbol kind
//! `MGer_M`, object kind `sKen`) only its adapter knows (`kxewf::model`).

/// Role of a placement in its device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Role {
    /// main symbol, carries the tag (the first terminal of a strip, the coil, the motor)
    Main,
    /// part symbol of the same device (further terminals of a strip, further cores of a cable)
    Part,
    /// the device shown elsewhere (contact of a contactor, box in the principle diagram, PLC box)
    Linked,
    /// part of such a view (references of the rails, channel rows of a PLC card)
    LinkedPart,
    /// everything else
    #[default]
    Other,
}

impl Role {
    /// Part of a device that has its tag at the main symbol.
    pub fn is_part(self) -> bool {
        matches!(self, Role::Part | Role::LinkedPart)
    }
}

/// The symbols that make up one device together: a main symbol and its part symbols share the family (the terminals of
/// a strip, the cores of a cable). Empty when the format names none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Family(String);

impl Family {
    pub fn new(name: impl Into<String>) -> Family {
        Family(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The part before the underscore (`Kon` of `Kon_K`): what the symbols are for in general.
    pub fn group(&self) -> &str {
        self.0.split_once('_').map_or(self.0.as_str(), |(g, _)| g)
    }

    /// The part after the underscore (`K` of `Kon_K`), empty when there is none.
    pub fn letter(&self) -> &str {
        self.0.split_once('_').map_or("", |(_, l)| l)
    }
}

/// Kind of a field device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// motor, pump, fan
    Motor,
    /// sensor, switch, measuring resistor
    Sensor,
    /// valve, actuator, damper
    Actuator,
    /// heater, light
    Heater,
}

/// What a device is for: the classes sheet layout, field outlets, checks and AI work with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Class {
    /// terminal
    Terminal,
    /// cable or cable core
    Cable,
    /// fuse, circuit breaker, motor protection
    Protection,
    /// coil of a contactor or relay
    Coil,
    /// switch, push button, contact
    Switch,
    /// field device
    Field(FieldKind),
    /// input or output of a PLC in the field diagram
    PlcChannel,
    /// PLC card, CPU, channel row of a card
    PlcModule,
    /// break, reference to another sheet
    Break,
    /// other device: main switch, power supply, box, rail
    Equipment,
    /// everything else (accessory, graphic with a symbol kind …)
    #[default]
    Other,
}

impl Class {
    pub fn is_field(self) -> bool {
        matches!(self, Class::Field(_))
    }

    /// Reference (PLC channel or break): shows a signal or a wire that goes on elsewhere.
    pub fn is_reference(self) -> bool {
        matches!(self, Class::PlcChannel | Class::Break)
    }
}

/// Justification of a text in its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Text of a device.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Field {
    /// tag
    Tag,
    /// type / article
    Type,
    /// description
    Desc,
    /// text 1 (AKS), text 2, text 3 …
    Text(u8),
    /// place
    Place,
    /// location / cross reference
    Location,
    /// pin
    Pin,
    /// note
    Note,
    /// source / reference target
    Source,
    /// potential / point
    Point,
    /// ordinary text in the symbol (without a text kind), e.g. the label of a pin
    Label,
    /// another text kind, named as read
    Other(String),
}
