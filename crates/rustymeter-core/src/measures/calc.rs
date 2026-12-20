use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};

pub struct CalcMeasure {
    base: MeasureBase,
    formula: String,
    counter: u64,
}

impl CalcMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "Calc"),
            formula: String::new(),
            counter: 0,
        }
    }
}

impl Measure for CalcMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.formula = parser.read_string(&self.base.name, "Formula", "", false, resolver);
    }

    fn update(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.counter = self.counter.wrapping_add(1);
        let replaced = self
            .formula
            .replace("Counter", &self.counter.to_string())
            .replace("counter", &self.counter.to_string());
        let val = parser.parse_formula(&replaced, resolver).unwrap_or(0.0);
        self.base.apply_value(val);
        self.base.initialized = true;
    }
}
