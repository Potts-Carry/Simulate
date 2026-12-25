use crate::MagnetoSwitch;

mod nodes;

pub(super) use nodes::SystemNodes;

impl MagnetoSwitch {
    /// The value of `propulsion/magneto_cmd`.
    pub(super) fn magneto_cmd(self) -> f64 {
        match self {
            Self::Start => f64::from(Self::Both as u8),
            other => f64::from(other as u8),
        }
    }
}
