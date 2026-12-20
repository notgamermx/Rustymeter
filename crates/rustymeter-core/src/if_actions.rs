//! Rainmeter measure `IfActions`: `IfAbove`/`IfBelow`/`IfEqual`, `IfCondition`, and `IfMatch`.

use crate::config_parser::{ConfigParser, SectionResolver};
use regex::Regex;

#[derive(Debug, Clone, Default)]
pub struct IfCondition {
    pub expr: String,
    pub true_action: String,
    pub false_action: String,
    pub last_result: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct IfActions {
    pub if_above_value: Option<f64>,
    pub if_above_action: String,
    pub if_above_committed: bool,

    pub if_below_value: Option<f64>,
    pub if_below_action: String,
    pub if_below_committed: bool,

    pub if_equal_value: Option<f64>,
    pub if_equal_action: String,
    pub if_equal_committed: bool,

    pub conditions: Vec<IfCondition>,
    pub condition_mode: bool,

    pub if_match: Option<String>,
    pub if_match_action: String,
    pub if_not_match_action: String,
    pub if_match_mode: bool,
    pub if_match_committed: Option<bool>,
}

impl IfActions {
    pub fn read_options(&mut self, parser: &ConfigParser, section: &str, resolver: Option<&dyn SectionResolver>) {
        if !parser.get_raw_with_inherit(section, "IfAboveValue", false).unwrap_or("").is_empty() {
            self.if_above_value = Some(parser.read_float(section, "IfAboveValue", 0.0, false, resolver));
        } else {
            self.if_above_value = None;
        }
        self.if_above_action = parser.read_action_string(section, "IfAboveAction", false);

        if !parser.get_raw_with_inherit(section, "IfBelowValue", false).unwrap_or("").is_empty() {
            self.if_below_value = Some(parser.read_float(section, "IfBelowValue", 0.0, false, resolver));
        } else {
            self.if_below_value = None;
        }
        self.if_below_action = parser.read_action_string(section, "IfBelowAction", false);

        if !parser.get_raw_with_inherit(section, "IfEqualValue", false).unwrap_or("").is_empty() {
            self.if_equal_value = Some(parser.read_float(section, "IfEqualValue", 0.0, false, resolver));
        } else {
            self.if_equal_value = None;
        }
        self.if_equal_action = parser.read_action_string(section, "IfEqualAction", false);

        self.condition_mode = parser.read_bool(section, "IfConditionMode", false, false, resolver);
        self.if_match_mode = parser.read_bool(section, "IfMatchMode", false, false, resolver);

        let m = parser.read_string(section, "IfMatch", "", false, resolver);
        self.if_match = if m.is_empty() { None } else { Some(m) };
        self.if_match_action = parser.read_action_string(section, "IfMatchAction", false);
        self.if_not_match_action = parser.read_action_string(section, "IfNotMatchAction", false);

        self.conditions.clear();
        for idx in 1..=32 {
            let suffix = if idx == 1 { String::new() } else { idx.to_string() };
            let cond_key = format!("IfCondition{suffix}");
            let cond = parser.read_string(section, &cond_key, "", false, resolver);
            if cond.is_empty() {
                if idx == 1 {
                    continue;
                }
                break;
            }
            let true_action = parser.read_action_string(section, &format!("IfTrueAction{suffix}"), false);
            let false_action = parser.read_action_string(section, &format!("IfFalseAction{suffix}"), false);
            self.conditions.push(IfCondition {
                expr: cond,
                true_action,
                false_action,
                last_result: None,
            });
        }
    }

    /// Evaluates conditions and returns a list of action command strings to execute.
    pub fn evaluate(
        &mut self,
        value: f64,
        str_value: &str,
        parser: &ConfigParser,
        resolver: Option<&dyn SectionResolver>,
    ) -> Vec<String> {
        let mut actions = Vec::new();

        if let Some(target) = self.if_above_value {
            if value > target {
                if !self.if_above_committed && !self.if_above_action.is_empty() {
                    actions.push(self.if_above_action.clone());
                }
                self.if_above_committed = true;
            } else {
                self.if_above_committed = false;
            }
        }
        if let Some(target) = self.if_below_value {
            if value < target {
                if !self.if_below_committed && !self.if_below_action.is_empty() {
                    actions.push(self.if_below_action.clone());
                }
                self.if_below_committed = true;
            } else {
                self.if_below_committed = false;
            }
        }
        if let Some(target) = self.if_equal_value {
            if (value - target).abs() < 1e-9 {
                if !self.if_equal_committed && !self.if_equal_action.is_empty() {
                    actions.push(self.if_equal_action.clone());
                }
                self.if_equal_committed = true;
            } else {
                self.if_equal_committed = false;
            }
        }

        for cond in &mut self.conditions {
            let result = parser
                .parse_formula(&cond.expr, resolver)
                .map(|v| v != 0.0)
                .unwrap_or(false);
            let should_fire = self.condition_mode || cond.last_result != Some(result);
            if should_fire {
                let act = if result { &cond.true_action } else { &cond.false_action };
                if !act.is_empty() {
                    actions.push(act.clone());
                }
            }
            cond.last_result = Some(result);
        }

        if let Some(pattern) = &self.if_match {
            if let Ok(re) = Regex::new(pattern) {
                let matched = re.is_match(str_value);
                let should_fire = self.if_match_mode || self.if_match_committed != Some(matched);
                if should_fire {
                    let act = if matched { &self.if_match_action } else { &self.if_not_match_action };
                    if !act.is_empty() {
                        actions.push(act.clone());
                    }
                }
                self.if_match_committed = Some(matched);
            }
        }

        actions
    }
}
