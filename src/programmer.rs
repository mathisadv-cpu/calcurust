//! Arithmétique entière du mode Programmeur (complément à deux, 8 à 64 bits).

use crate::engine::{Arith, CalcError, Op, Res};
use crate::real::group;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    Hex = 16,
    Dec = 10,
    Oct = 8,
    Bin = 2,
}

impl Base {
    pub const ALL: [Base; 4] = [Base::Hex, Base::Dec, Base::Oct, Base::Bin];

    pub fn name(self) -> &'static str {
        match self {
            Base::Hex => "HEX",
            Base::Dec => "DEC",
            Base::Oct => "OCT",
            Base::Bin => "BIN",
        }
    }
}

pub struct Int {
    pub base: Base,
    pub bits: u32,
}

impl Int {
    pub fn new() -> Self {
        Self { base: Base::Dec, bits: 64 }
    }

    pub fn word_name(&self) -> &'static str {
        match self.bits {
            64 => "QWORD",
            32 => "DWORD",
            16 => "WORD",
            _ => "BYTE",
        }
    }

    fn mask(&self) -> u64 {
        u64::MAX >> (64 - self.bits)
    }

    /// Tronque à la taille de mot et étend le signe.
    pub fn wrap(&self, v: i64) -> i64 {
        let shift = 64 - self.bits;
        (v << shift) >> shift
    }

    pub fn unsigned(&self, v: i64) -> u64 {
        v as u64 & self.mask()
    }

    pub fn format_in(&self, v: i64, base: Base) -> String {
        let u = self.unsigned(v);
        match base {
            Base::Hex => group(&format!("{u:X}"), 4),
            Base::Dec if v < 0 => format!("-{}", group(&v.unsigned_abs().to_string(), 3)),
            Base::Dec => group(&v.to_string(), 3),
            Base::Oct => group(&format!("{u:o}"), 3),
            Base::Bin => {
                let s = format!("{u:b}");
                let width = if u == 0 { 1 } else { s.len().div_ceil(4) * 4 };
                group(&format!("{u:0width$b}"), 4)
            }
        }
    }

    pub fn not(&self, v: i64) -> i64 {
        self.wrap(!v)
    }

    pub fn toggle_bit(&self, v: i64, bit: u32) -> i64 {
        self.wrap(v ^ (1i64 << bit))
    }

    pub fn rotate(&self, v: i64, left: bool) -> i64 {
        let u = self.unsigned(v);
        let r = if left {
            (u << 1) | (u >> (self.bits - 1))
        } else {
            (u >> 1) | (u << (self.bits - 1))
        };
        self.wrap(r as i64)
    }
}

impl Arith for Int {
    type V = i64;

    fn zero(&self) -> i64 {
        0
    }

    fn binary(&mut self, op: Op, &a: &i64, &b: &i64) -> Res<i64> {
        let too_far = b < 0 || b >= self.bits as i64;
        let r = match op {
            Op::Add => a.wrapping_add(b),
            Op::Sub => a.wrapping_sub(b),
            Op::Mul => a.wrapping_mul(b),
            Op::Div | Op::Mod if b == 0 => {
                return Err(if a == 0 || op == Op::Mod {
                    CalcError::Undefined
                } else {
                    CalcError::DivisionByZero
                });
            }
            Op::Div => a.wrapping_div(b),
            Op::Mod => a.wrapping_rem(b),
            Op::And => a & b,
            Op::Or => a | b,
            Op::Xor => a ^ b,
            Op::Nand => !(a & b),
            Op::Nor => !(a | b),
            Op::Shl if too_far => 0,
            Op::Shl => a << b,
            Op::Shr if too_far => a >> 63,
            Op::Shr => a >> b,
            Op::Pow | Op::Root | Op::LogBase => return Err(CalcError::InvalidInput),
        };
        Ok(self.wrap(r))
    }

    fn negate(&mut self, v: &i64) -> i64 {
        self.wrap(v.wrapping_neg())
    }

    fn format(&mut self, v: &i64) -> String {
        self.format_in(*v, self.base)
    }

    fn format_input(&self, input: &str) -> String {
        let n = if matches!(self.base, Base::Hex | Base::Bin) { 4 } else { 3 };
        match input.strip_prefix('-') {
            Some(s) => format!("-{}", group(s, n)),
            None => group(input, n),
        }
    }

    fn parse(&mut self, input: &str) -> Option<i64> {
        let radix = self.base as u32;
        if self.base == Base::Dec || input.starts_with('-') {
            let v = i64::from_str_radix(input, radix).ok()?;
            (self.wrap(v) == v).then_some(v)
        } else {
            let u = u64::from_str_radix(input, radix).ok()?;
            (u <= self.mask()).then(|| self.wrap(u as i64))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;

    #[test]
    fn wrapping_and_bases() {
        let mut e = Engine::new(Int::new(), false);
        e.arith.bits = 8;
        "127".chars().for_each(|c| e.digit(c));
        e.digit('9'); // refusé : dépasse un octet signé
        assert_eq!(*e.value(), 127);
        e.op(Op::Add);
        e.digit('1');
        e.equals();
        assert_eq!(*e.value(), -128);
        assert_eq!(e.arith.format_in(-128, Base::Hex), "80");
        assert_eq!(e.arith.format_in(5, Base::Bin), "0101");
        assert_eq!(e.arith.rotate(-128, true), 1);
        assert_eq!(e.arith.not(0), -1);
    }

    #[test]
    fn hex_input_and_logic() {
        let mut e = Engine::new(Int::new(), false);
        e.arith.base = Base::Hex;
        "FFFFFFFFFFFFFFFF".chars().for_each(|c| e.digit(c));
        assert_eq!(*e.value(), -1);
        e.op(Op::And);
        "F0".chars().for_each(|c| e.digit(c));
        e.op(Op::Or);
        e.digit('A');
        e.equals();
        assert_eq!(e.display(), "FA");
        assert!(e.arith.binary(Op::Div, &i64::MIN, &-1).is_ok());
        assert_eq!(e.arith.binary(Op::Shr, &-8, &1), Ok(-4));
    }
}
