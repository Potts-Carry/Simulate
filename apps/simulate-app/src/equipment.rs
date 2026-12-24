//! What a program that runs the simulator installs in its aircraft.

use std::rc::Rc;

use sim_avionics_bay::AvionicsMaker;

use crate::avionics_panel::AvionicsPanel;

/// The makers of a program's avionics, the first the preferred.
pub(crate) type Makers = Vec<Rc<dyn AvionicsMaker>>;
/// The panels of the makers, in the same order.
pub(crate) type Panels = Vec<Box<dyn AvionicsPanel>>;

/// The avionics a program adds to the simulator. With none, every aircraft has the
/// instruments it comes with.
#[derive(Default)]
pub struct Equipment {
    makers: Makers,
    panels: Panels,
    options: Vec<&'static str>,
}

impl Equipment {
    /// Adds the avionics of `maker` with the `panel` that shows them. The first maker that
    /// fits an aircraft equips it.
    #[must_use]
    pub fn with(mut self, maker: Rc<dyn AvionicsMaker>, panel: Box<dyn AvionicsPanel>) -> Self {
        self.makers.push(maker);
        self.panels.push(panel);
        self
    }

    /// Has the simulator pass over the command-line option `name`, such as `--volume`, and
    /// the value after it: the program reads them itself.
    #[must_use]
    pub fn with_own_option(mut self, name: &'static str) -> Self {
        self.options.push(name);
        self
    }

    /// The makers and, in the same order, their panels.
    pub(crate) fn into_parts(self) -> (Makers, Panels) {
        (self.makers, self.panels)
    }

    /// `arguments` without the options the program reads itself, each of which has a value
    /// after it or behind an equals sign.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn without_own_options(
        &self,
        arguments: impl IntoIterator<Item = String>,
    ) -> Vec<String> {
        let mut left = Vec::new();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let (name, value) = argument
                .split_once('=')
                .map_or((argument.as_str(), None), |(name, value)| {
                    (name, Some(value))
                });
            if !self.options.contains(&name) {
                left.push(argument);
            } else if value.is_none() {
                arguments.next();
            }
        }
        left
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::Equipment;

    #[test]
    fn the_simulator_does_not_see_the_options_of_the_program() {
        let given = [
            "--sky",
            "dusk",
            "--volume",
            "35",
            "--volume=70",
            "--demo=vz",
        ];
        let left = Equipment::default()
            .with_own_option("--volume")
            .without_own_options(given.map(str::to_owned));
        assert_eq!(left, ["--sky", "dusk", "--demo=vz"]);
    }
}
