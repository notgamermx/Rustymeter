//! Rainmeter-compatible mathematical expression parser & evaluator.

use std::f64::consts::{E, PI};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMode {
    EntireString,
    MatchingClosingBracket,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MathError(pub String);

impl std::fmt::Display for MathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for MathError {}

pub type GetValueFn<'a> = &'a dyn Fn(&str) -> Option<f64>;

pub struct MathParser;

impl MathParser {
    pub fn check(formula: &str) -> Result<(), MathError> {
        let mut depth = 0i32;
        for ch in formula.chars() {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth < 0 {
                    return Err(MathError("Unexpected closing bracket".into()));
                }
            }
        }
        if depth != 0 {
            return Err(MathError("Unclosed bracket".into()));
        }
        Self::parse(formula, ParseMode::EntireString, None).map(|_| ())
    }

    pub fn parse_simple(formula: &str) -> Result<f64, MathError> {
        Self::parse(formula, ParseMode::EntireString, None).map(|(v, _)| v)
    }

    pub fn parse_with_resolver(
        formula: &str,
        mode: ParseMode,
        get_value: GetValueFn<'_>,
    ) -> Result<(f64, usize), MathError> {
        Self::parse(formula, mode, Some(get_value))
    }

    pub fn parse(
        formula: &str,
        mode: ParseMode,
        get_value: Option<GetValueFn<'_>>,
    ) -> Result<(f64, usize), MathError> {
        let mut p = Parser {
            src: formula,
            pos: 0,
            get_value,
        };
        p.skip_ws();
        let val = if mode == ParseMode::MatchingClosingBracket {
            if !p.eat_char('(') {
                return Err(MathError("Expected '('".into()));
            }
            let v = p.parse_ternary()?;
            p.skip_ws();
            if !p.eat_char(')') {
                return Err(MathError("Expected ')'".into()));
            }
            v
        } else {
            let v = p.parse_ternary()?;
            p.skip_ws();
            if p.pos < p.src.len() {
                return Err(MathError(format!(
                    "Unexpected token at position {}: {:?}",
                    p.pos,
                    &p.src[p.pos..]
                )));
            }
            v
        };
        Ok((val, p.pos))
    }

    pub fn is_delimiter(ch: char) -> bool {
        ch.is_whitespace()
            || matches!(
                ch,
                '(' | ')' | ',' | '+' | '-' | '*' | '/' | '%' | '^' | '&' | '|' | '~' | '!' | '<' | '>' | '=' | '?' | ':'
            )
    }
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    get_value: Option<GetValueFn<'a>>,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn eat_char(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.pos += expected.len_utf8();
            true
        } else {
            false
        }
    }

    fn eat_str(&mut self, expected: &str) -> bool {
        if self.rest().starts_with(expected) {
            self.pos += expected.len();
            true
        } else {
            false
        }
    }

    fn parse_ternary(&mut self) -> Result<f64, MathError> {
        let cond = self.parse_logical_or()?;
        self.skip_ws();
        if self.eat_char('?') {
            let t = self.parse_ternary()?;
            self.skip_ws();
            if !self.eat_char(':') {
                return Err(MathError("Expected ':' in conditional expression".into()));
            }
            let f = self.parse_ternary()?;
            Ok(if cond != 0.0 { t } else { f })
        } else {
            Ok(cond)
        }
    }

    fn parse_logical_or(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_logical_and()?;
        loop {
            self.skip_ws();
            if self.eat_str("||") {
                let rhs = self.parse_logical_and()?;
                lhs = if lhs != 0.0 || rhs != 0.0 { 1.0 } else { 0.0 };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_logical_and(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_bitwise_or()?;
        loop {
            self.skip_ws();
            if self.eat_str("&&") {
                let rhs = self.parse_bitwise_or()?;
                lhs = if lhs != 0.0 && rhs != 0.0 { 1.0 } else { 0.0 };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_bitwise_or(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_bitwise_xor()?;
        loop {
            self.skip_ws();
            if self.rest().starts_with('|') && !self.rest().starts_with("||") {
                self.pos += 1;
                let rhs = self.parse_bitwise_xor()?;
                lhs = ((lhs as i64) | (rhs as i64)) as f64;
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_bitwise_xor(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_bitwise_and()?;
        loop {
            self.skip_ws();
            if self.eat_char('^') {
                let rhs = self.parse_bitwise_and()?;
                lhs = ((lhs as i64) ^ (rhs as i64)) as f64;
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_bitwise_and(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_equality()?;
        loop {
            self.skip_ws();
            if self.rest().starts_with('&') && !self.rest().starts_with("&&") {
                self.pos += 1;
                let rhs = self.parse_equality()?;
                lhs = ((lhs as i64) & (rhs as i64)) as f64;
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_equality(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_relational()?;
        loop {
            self.skip_ws();
            if self.eat_str("==") {
                let rhs = self.parse_relational()?;
                lhs = if lhs == rhs { 1.0 } else { 0.0 };
            } else if self.eat_str("!=") || self.eat_str("<>") {
                let rhs = self.parse_relational()?;
                lhs = if lhs != rhs { 1.0 } else { 0.0 };
            } else if self.rest().starts_with('=') && !self.rest().starts_with("==") {
                self.pos += 1;
                let rhs = self.parse_relational()?;
                lhs = if lhs == rhs { 1.0 } else { 0.0 };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_relational(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_shift()?;
        loop {
            self.skip_ws();
            if self.eat_str("<=") {
                let rhs = self.parse_shift()?;
                lhs = if lhs <= rhs { 1.0 } else { 0.0 };
            } else if self.eat_str(">=") {
                let rhs = self.parse_shift()?;
                lhs = if lhs >= rhs { 1.0 } else { 0.0 };
            } else if self.rest().starts_with('<') && !self.rest().starts_with("<<") {
                self.pos += 1;
                let rhs = self.parse_shift()?;
                lhs = if lhs < rhs { 1.0 } else { 0.0 };
            } else if self.rest().starts_with('>') && !self.rest().starts_with(">>") {
                self.pos += 1;
                let rhs = self.parse_shift()?;
                lhs = if lhs > rhs { 1.0 } else { 0.0 };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_shift(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_add()?;
        loop {
            self.skip_ws();
            if self.eat_str("<<") {
                let rhs = self.parse_add()?;
                let shift = (rhs as i64).clamp(0, 63) as u32;
                lhs = ((lhs as i64).wrapping_shl(shift)) as f64;
            } else if self.eat_str(">>") {
                let rhs = self.parse_add()?;
                let shift = (rhs as i64).clamp(0, 63) as u32;
                lhs = ((lhs as i64).wrapping_shr(shift)) as f64;
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_mul()?;
        loop {
            self.skip_ws();
            if self.eat_char('+') {
                lhs += self.parse_mul()?;
            } else if self.eat_char('-') {
                lhs -= self.parse_mul()?;
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_power()?;
        loop {
            self.skip_ws();
            if self.eat_str("**") {
                let rhs = self.parse_unary()?;
                lhs = lhs.powf(rhs);
            } else if self.eat_char('*') {
                lhs *= self.parse_power()?;
            } else if self.eat_char('/') {
                let rhs = self.parse_power()?;
                lhs = if rhs == 0.0 { 0.0 } else { lhs / rhs };
            } else if self.eat_char('%') {
                let rhs = self.parse_power()?;
                lhs = if rhs == 0.0 { 0.0 } else { lhs % rhs };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_power(&mut self) -> Result<f64, MathError> {
        let base = self.parse_unary()?;
        self.skip_ws();
        if self.eat_str("**") {
            let exp = self.parse_power()?;
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_unary(&mut self) -> Result<f64, MathError> {
        self.skip_ws();
        if self.eat_char('+') {
            self.parse_unary()
        } else if self.eat_char('-') {
            Ok(-self.parse_unary()?)
        } else if self.eat_char('~') {
            Ok((!(self.parse_unary()? as i64)) as f64)
        } else if self.rest().starts_with('!') && !self.rest().starts_with("!=") {
            self.pos += 1;
            let v = self.parse_unary()?;
            Ok(if v == 0.0 { 1.0 } else { 0.0 })
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Result<f64, MathError> {
        self.skip_ws();
        if self.eat_char('(') {
            let v = self.parse_ternary()?;
            self.skip_ws();
            if !self.eat_char(')') {
                return Err(MathError("Missing closing ')'".into()));
            }
            return Ok(v);
        }

        // Number literal (hex 0x, bin 0b, oct 0o, decimal with optional scientific notation)
        if let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '.' {
                return self.parse_number();
            }
            if c.is_ascii_alphabetic() || c == '_' {
                return self.parse_ident_or_call();
            }
        }

        Err(MathError(format!(
            "Unexpected character at position {}",
            self.pos
        )))
    }

    fn parse_number(&mut self) -> Result<f64, MathError> {
        let start = self.pos;
        if self.rest().starts_with("0x") || self.rest().starts_with("0X") {
            self.pos += 2;
            let hex_start = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_hexdigit()) {
                self.pos += 1;
            }
            let s = &self.src[hex_start..self.pos];
            return u64::from_str_radix(s, 16)
                .map(|v| v as f64)
                .map_err(|_| MathError(format!("Invalid hex literal: 0x{s}")));
        }
        if self.rest().starts_with("0b") || self.rest().starts_with("0B") {
            self.pos += 2;
            let bin_start = self.pos;
            while matches!(self.peek(), Some('0' | '1')) {
                self.pos += 1;
            }
            let s = &self.src[bin_start..self.pos];
            return u64::from_str_radix(s, 2)
                .map(|v| v as f64)
                .map_err(|_| MathError(format!("Invalid binary literal: 0b{s}")));
        }
        if self.rest().starts_with("0o") || self.rest().starts_with("0O") {
            self.pos += 2;
            let oct_start = self.pos;
            while matches!(self.peek(), Some('0'..='7')) {
                self.pos += 1;
            }
            let s = &self.src[oct_start..self.pos];
            return u64::from_str_radix(s, 8)
                .map(|v| v as f64)
                .map_err(|_| MathError(format!("Invalid octal literal: 0o{s}")));
        }

        let mut has_dot = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if c == '.' && !has_dot {
                has_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let save = self.pos;
            self.pos += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                self.pos = save;
            }
        }

        let s = &self.src[start..self.pos];
        s.parse::<f64>()
            .map_err(|_| MathError(format!("Invalid number: {s}")))
    }

    fn parse_ident_or_call(&mut self) -> Result<f64, MathError> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let name = &self.src[start..self.pos];
        let lower = name.to_ascii_lowercase();
        self.skip_ws();

        if self.eat_char('(') {
            let mut args = Vec::new();
            self.skip_ws();
            if !self.eat_char(')') {
                loop {
                    args.push(self.parse_ternary()?);
                    self.skip_ws();
                    if self.eat_char(',') {
                        continue;
                    }
                    if self.eat_char(')') {
                        break;
                    }
                    return Err(MathError(format!(
                        "Expected ',' or ')' in call to '{name}'"
                    )));
                }
            }
            return eval_function(&lower, &args);
        }

        // Constants
        match lower.as_str() {
            "pi" => return Ok(PI),
            "e" => return Ok(E),
            "rad" => return Ok(PI / 180.0),
            "deg" => return Ok(180.0 / PI),
            _ => {}
        }

        if let Some(resolver) = self.get_value {
            if let Some(v) = resolver(name) {
                return Ok(v);
            }
        }

        Err(MathError(format!("Unknown identifier: {name}")))
    }
}

fn eval_function(name: &str, args: &[f64]) -> Result<f64, MathError> {
    let require_one = || {
        if args.len() != 1 {
            Err(MathError(format!("{name} expects 1 argument")))
        } else {
            Ok(args[0])
        }
    };
    match name {
        "abs" => Ok(require_one()?.abs()),
        "acos" => Ok(require_one()?.acos()),
        "asin" => Ok(require_one()?.asin()),
        "atan" => Ok(require_one()?.atan()),
        "atan2" => {
            if args.len() != 2 {
                return Err(MathError("atan2 expects 2 arguments".into()));
            }
            Ok(args[0].atan2(args[1]))
        }
        "ceil" => Ok(require_one()?.ceil()),
        "clamp" => {
            if args.len() != 3 {
                return Err(MathError("clamp expects 3 arguments".into()));
            }
            Ok(args[0].clamp(args[1].min(args[2]), args[1].max(args[2])))
        }
        "cos" => Ok(require_one()?.cos()),
        "cosh" => Ok(require_one()?.cosh()),
        "deg" => Ok(require_one()?.to_degrees()),
        "e" => Ok(E),
        "exp" => Ok(require_one()?.exp()),
        "floor" => Ok(require_one()?.floor()),
        "fmod" => {
            if args.len() != 2 {
                return Err(MathError("fmod expects 2 arguments".into()));
            }
            Ok(if args[1] == 0.0 { 0.0 } else { args[0] % args[1] })
        }
        "frac" => Ok(require_one()?.fract()),
        "hypot" => {
            if args.len() != 2 {
                return Err(MathError("hypot expects 2 arguments".into()));
            }
            Ok(args[0].hypot(args[1]))
        }
        "ln" => Ok(require_one()?.ln()),
        "log" => Ok(require_one()?.log10()),
        "max" => {
            if args.is_empty() {
                return Err(MathError("max expects at least 1 argument".into()));
            }
            Ok(args.iter().copied().fold(f64::NEG_INFINITY, f64::max))
        }
        "min" => {
            if args.is_empty() {
                return Err(MathError("min expects at least 1 argument".into()));
            }
            Ok(args.iter().copied().fold(f64::INFINITY, f64::min))
        }
        "neg" => Ok(-require_one()?),
        "pi" => Ok(PI),
        "pow" => {
            if args.len() != 2 {
                return Err(MathError("pow expects 2 arguments".into()));
            }
            Ok(args[0].powf(args[1]))
        }
        "rad" => Ok(require_one()?.to_radians()),
        "round" => match args.len() {
            1 => Ok(args[0].round()),
            2 => {
                let p = 10.0f64.powi(args[1] as i32);
                Ok((args[0] * p).round() / p)
            }
            _ => Err(MathError("round expects 1 or 2 arguments".into())),
        },
        "sgn" => {
            let x = require_one()?;
            Ok(if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            })
        }
        "sin" => Ok(require_one()?.sin()),
        "sinh" => Ok(require_one()?.sinh()),
        "sqrt" => Ok(require_one()?.sqrt()),
        "tan" => Ok(require_one()?.tan()),
        "tanh" => Ok(require_one()?.tanh()),
        "trunc" => Ok(require_one()?.trunc()),
        _ => Err(MathError(format!("Unknown function: {name}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(MathParser::parse_simple("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(MathParser::parse_simple("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(MathParser::parse_simple("2 ** 10").unwrap(), 1024.0);
        assert_eq!(MathParser::parse_simple("10 % 3").unwrap(), 1.0);
        assert_eq!(MathParser::parse_simple("-5 + 8").unwrap(), 3.0);
    }

    #[test]
    fn bitwise_logical_ternary() {
        assert_eq!(MathParser::parse_simple("0xFF & 0x0F").unwrap(), 15.0);
        assert_eq!(MathParser::parse_simple("1 << 4").unwrap(), 16.0);
        assert_eq!(MathParser::parse_simple("16 >> 2").unwrap(), 4.0);
        assert_eq!(MathParser::parse_simple("5 > 3 ? 10 : 20").unwrap(), 10.0);
        assert_eq!(MathParser::parse_simple("5 < 3 ? 10 : 20").unwrap(), 20.0);
        assert_eq!(MathParser::parse_simple("(1 && 0) || (2 == 2)").unwrap(), 1.0);
    }

    #[test]
    fn functions_and_resolver() {
        assert_eq!(MathParser::parse_simple("Clamp(15, 0, 10)").unwrap(), 10.0);
        assert_eq!(MathParser::parse_simple("Round(3.14159, 2)").unwrap(), 3.14);
        assert_eq!(MathParser::parse_simple("Min(4, 2, 9)").unwrap(), 2.0);
        assert_eq!(MathParser::parse_simple("Max(4, 2, 9)").unwrap(), 9.0);
        assert!((MathParser::parse_simple("Sin(Rad(90))").unwrap() - 1.0).abs() < 1e-12);
        let (v, end) = MathParser::parse_with_resolver(
            "(MeasureA * 2) rest",
            ParseMode::MatchingClosingBracket,
            &|name| if name == "MeasureA" { Some(21.0) } else { None },
        )
        .unwrap();
        assert_eq!(v, 42.0);
        assert_eq!(&"(MeasureA * 2) rest"[end..], " rest");
    }
}
