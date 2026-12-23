//! Arithmétique réelle à 256 bits (~77 chiffres), affichée sur 16 ou 32 chiffres.

use crate::engine::{Arith, CalcError, Op, Percent, Res};
use astro_float::{BigFloat, Consts, Radix, RoundingMode, Sign};

const P: usize = 256;
const RM: RoundingMode = RoundingMode::ToEven;
/// Au-delà de 10^±9999 on considère qu'il y a dépassement (comme Windows).
const MAX_EXP10: i32 = 9999;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Angle {
    Deg,
    Rad,
    Grad,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trig {
    Sin,
    Cos,
    Tan,
}

pub struct Real {
    cc: Consts,
    /// Nombre de chiffres significatifs affichés.
    pub digits: usize,
    /// Force la notation scientifique (touche F-E).
    pub force_exp: bool,
    pub angle: Angle,
    eps: BigFloat,
    half: BigFloat,
}

pub fn int(n: i64) -> BigFloat {
    BigFloat::from_i64(n, P)
}

impl Real {
    pub fn new() -> Self {
        let mut cc = Consts::new().expect("cache de constantes");
        let eps = BigFloat::parse("1e-60", Radix::Dec, P, RM, &mut cc);
        Self {
            eps,
            cc,
            digits: 16,
            force_exp: false,
            angle: Angle::Deg,
            half: BigFloat::from_f64(0.5, P),
        }
    }

    pub fn pi(&mut self) -> BigFloat {
        self.cc.pi(P, RM)
    }

    pub fn e(&mut self) -> BigFloat {
        self.cc.e(P, RM)
    }

    fn round(&self, v: &BigFloat) -> BigFloat {
        let r = v.abs().add(&self.half, P, RM).floor();
        if v.is_negative() { r.neg() } else { r }
    }

    /// Vérifie le résultat et absorbe le bruit d'arrondi près des entiers.
    fn clean(&self, v: BigFloat) -> Res<BigFloat> {
        if v.is_nan() {
            return Err(CalcError::Undefined);
        }
        if v.is_inf() {
            return Err(CalcError::Overflow);
        }
        if v.is_zero() {
            return Ok(int(0));
        }
        // exponent() est binaire : 10^10000 ~ 2^33219
        if v.exponent().is_some_and(|e| e > 33219) {
            return Err(CalcError::Overflow);
        }
        if v.exponent().is_some_and(|e| e < -33219) {
            return Ok(int(0));
        }
        if v.abs() > self.half {
            let r = self.round(&v);
            let diff = v.sub(&r, P, RM).abs();
            if diff <= self.eps.mul(&v.abs(), P, RM) {
                return Ok(r);
            }
        }
        Ok(v)
    }

    /// a ± b, en annulant le résidu d'une soustraction de valeurs quasi égales.
    fn add(&self, a: &BigFloat, b: &BigFloat) -> Res<BigFloat> {
        let r = a.add(b, P, RM);
        let scale = a.abs().max(&b.abs());
        if r.abs() < scale.mul(&self.eps, P, RM) {
            return Ok(int(0));
        }
        self.clean(r)
    }

    pub fn div(&self, a: &BigFloat, b: &BigFloat) -> Res<BigFloat> {
        if b.is_zero() {
            return Err(if a.is_zero() { CalcError::Undefined } else { CalcError::DivisionByZero });
        }
        self.clean(a.div(b, P, RM))
    }

    /// Reste du signe du diviseur (modulo mathématique).
    fn modulo(&self, a: &BigFloat, b: &BigFloat) -> Res<BigFloat> {
        if b.is_zero() {
            return Err(CalcError::Undefined);
        }
        let r = a.rem(b);
        if !r.is_zero() && r.is_negative() != b.is_negative() { self.add(&r, b) } else { self.clean(r) }
    }

    fn is_odd(&self, n: &BigFloat) -> bool {
        !n.rem(&int(2)).is_zero()
    }

    pub fn exp(&mut self, x: &BigFloat) -> Res<BigFloat> {
        if x.abs() > int(23100) {
            return if x.is_negative() { Ok(int(0)) } else { Err(CalcError::Overflow) };
        }
        let r = x.exp(P, RM, &mut self.cc);
        self.clean(r)
    }

    pub fn ln(&mut self, x: &BigFloat) -> Res<BigFloat> {
        if x.is_zero() || x.is_negative() {
            return Err(CalcError::InvalidInput);
        }
        let r = x.ln(P, RM, &mut self.cc);
        self.clean(r)
    }

    pub fn log10(&mut self, x: &BigFloat) -> Res<BigFloat> {
        if x.is_zero() || x.is_negative() {
            return Err(CalcError::InvalidInput);
        }
        let r = x.log10(P, RM, &mut self.cc);
        self.clean(r)
    }

    pub fn pow(&mut self, x: &BigFloat, y: &BigFloat) -> Res<BigFloat> {
        if y.is_zero() {
            return Ok(int(1));
        }
        if x.is_zero() {
            return if y.is_negative() { Err(CalcError::DivisionByZero) } else { Ok(int(0)) };
        }
        let negative = x.is_negative();
        if negative && !y.is_int() {
            return Err(CalcError::InvalidInput);
        }
        let ax = x.abs();
        let magnitude = ax.ln(64, RM, &mut self.cc).mul(y, 64, RM);
        if magnitude.abs() > int(23100) {
            return if magnitude.is_negative() { Ok(int(0)) } else { Err(CalcError::Overflow) };
        }
        let r = ax.pow(y, P, RM, &mut self.cc);
        let r = self.clean(r)?;
        Ok(if negative && self.is_odd(y) { r.neg() } else { r })
    }

    pub fn root(&mut self, x: &BigFloat, n: &BigFloat) -> Res<BigFloat> {
        if n.is_zero() {
            return Err(CalcError::InvalidInput);
        }
        let inv = int(1).div(n, P, RM);
        if x.is_negative() && !x.is_zero() {
            if !n.is_int() || !self.is_odd(n) {
                return Err(CalcError::InvalidInput);
            }
            return Ok(self.pow(&x.abs(), &inv)?.neg());
        }
        self.pow(x, &inv)
    }

    pub fn sqrt(&mut self, x: &BigFloat) -> Res<BigFloat> {
        if x.is_negative() && !x.is_zero() {
            return Err(CalcError::InvalidInput);
        }
        self.clean(x.sqrt(P, RM))
    }

    pub fn mul(&self, a: &BigFloat, b: &BigFloat) -> Res<BigFloat> {
        self.clean(a.mul(b, P, RM))
    }

    pub fn floor(&self, x: &BigFloat) -> BigFloat {
        x.floor()
    }

    pub fn ceil(&self, x: &BigFloat) -> BigFloat {
        x.ceil()
    }

    pub fn factorial(&mut self, x: &BigFloat) -> Res<BigFloat> {
        if !x.is_int() || (x.is_negative() && !x.is_zero()) {
            return Err(CalcError::InvalidInput);
        }
        if *x > int(3249) {
            return Err(CalcError::Overflow);
        }
        let mut r = int(1);
        let mut i = int(2);
        while i <= *x {
            r = r.mul(&i, P, RM);
            i = i.add(&int(1), P, RM);
        }
        self.clean(r)
    }

    /// Un tour complet dans l'unité courante, ou `None` en radians.
    fn turn(&self) -> Option<i64> {
        match self.angle {
            Angle::Deg => Some(360),
            Angle::Grad => Some(400),
            Angle::Rad => None,
        }
    }

    pub fn trig(&mut self, f: Trig, x: &BigFloat) -> Res<BigFloat> {
        let rad = match self.turn() {
            Some(t) => {
                // Réduction exacte, donc zéros exacts : sin(180°) = 0
                let r = self.modulo(x, &int(t))?;
                let (quarter, half) = (int(t / 4), int(t / 2));
                let sin_zero = r.rem(&half).is_zero();
                let cos_zero = !sin_zero && r.rem(&quarter).is_zero();
                match f {
                    Trig::Sin | Trig::Tan if sin_zero => return Ok(int(0)),
                    Trig::Cos if cos_zero => return Ok(int(0)),
                    Trig::Tan if cos_zero => return Err(CalcError::InvalidInput),
                    _ => {}
                }
                r.mul(&self.pi(), P, RM).div(&half, P, RM)
            }
            None => x.clone(),
        };
        let r = match f {
            Trig::Sin => rad.sin(P, RM, &mut self.cc),
            Trig::Cos => rad.cos(P, RM, &mut self.cc),
            Trig::Tan => rad.tan(P, RM, &mut self.cc),
        };
        // En radians, sin(π) laisse un résidu proportionnel à l'erreur sur π.
        if rad.abs() > self.half {
            if r.abs() < self.eps {
                return Ok(int(0));
            }
            if f == Trig::Tan && r.abs().mul(&self.eps, P, RM) > int(1) {
                return Err(CalcError::InvalidInput);
            }
        }
        self.clean(r)
    }

    pub fn arc(&mut self, f: Trig, x: &BigFloat) -> Res<BigFloat> {
        if f != Trig::Tan && x.abs() > int(1) {
            return Err(CalcError::InvalidInput);
        }
        let r = match f {
            Trig::Sin => x.asin(P, RM, &mut self.cc),
            Trig::Cos => x.acos(P, RM, &mut self.cc),
            Trig::Tan => x.atan(P, RM, &mut self.cc),
        };
        let r = match self.turn() {
            Some(t) => r.mul(&int(t / 2), P, RM).div(&self.pi(), P, RM),
            None => r,
        };
        self.clean(r)
    }

    pub fn hyp(&mut self, f: Trig, x: &BigFloat) -> Res<BigFloat> {
        if x.abs() > int(23100) {
            return match f {
                Trig::Tan => Ok(if x.is_negative() { int(-1) } else { int(1) }),
                _ => Err(CalcError::Overflow),
            };
        }
        let r = match f {
            Trig::Sin => x.sinh(P, RM, &mut self.cc),
            Trig::Cos => x.cosh(P, RM, &mut self.cc),
            Trig::Tan => x.tanh(P, RM, &mut self.cc),
        };
        self.clean(r)
    }

    pub fn arc_hyp(&mut self, f: Trig, x: &BigFloat) -> Res<BigFloat> {
        let valid = match f {
            Trig::Sin => true,
            Trig::Cos => *x >= int(1),
            Trig::Tan => x.abs() < int(1),
        };
        if !valid {
            return Err(CalcError::InvalidInput);
        }
        let r = match f {
            Trig::Sin => x.asinh(P, RM, &mut self.cc),
            Trig::Cos => x.acosh(P, RM, &mut self.cc),
            Trig::Tan => x.atanh(P, RM, &mut self.cc),
        };
        self.clean(r)
    }

    /// Chiffres arrondis à `n` positions et exposant tels que v = d,ddd × 10^exp.
    fn decimal(&mut self, v: &BigFloat, n: usize) -> Option<(bool, Vec<u8>, i32)> {
        let (sign, mut d, e) = v.convert_to_radix(Radix::Dec, RM, &mut self.cc).ok()?;
        let mut exp = e - 1;
        let lead = d.iter().take_while(|&&x| x == 0).count();
        d.drain(..lead);
        exp -= lead as i32;
        if d.len() > n {
            let up = d[n] >= 5;
            d.truncate(n);
            if up {
                let mut i = n;
                loop {
                    if i == 0 {
                        d.insert(0, 1);
                        d.truncate(n);
                        exp += 1;
                        break;
                    }
                    i -= 1;
                    if d[i] == 9 {
                        d[i] = 0;
                    } else {
                        d[i] += 1;
                        break;
                    }
                }
            }
        }
        while d.last() == Some(&0) {
            d.pop();
        }
        Some((sign == Sign::Neg, d, exp))
    }
}

/// Groupe la partie entière par milliers et passe à la virgule décimale.
pub fn localize(s: &str) -> String {
    let (mantissa, exp) = match s.find('e') {
        Some(i) => s.split_at(i),
        None => (s, ""),
    };
    let (sign, mantissa) = match mantissa.strip_prefix('-') {
        Some(m) => ("-", m),
        None => ("", mantissa),
    };
    let (whole, frac) = match mantissa.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (mantissa, None),
    };
    let mut out = String::from(sign);
    out.push_str(&group(whole, 3));
    if let Some(f) = frac {
        out.push(',');
        out.push_str(f);
    }
    out.push_str(exp);
    out
}

/// Insère une espace insécable tous les `n` caractères en partant de la droite.
pub fn group(s: &str, n: usize) -> String {
    let len = s.chars().count();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (len - i) % n == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    out
}

impl Arith for Real {
    type V = BigFloat;

    fn zero(&self) -> BigFloat {
        int(0)
    }

    fn binary(&mut self, op: Op, a: &BigFloat, b: &BigFloat) -> Res<BigFloat> {
        match op {
            Op::Add => self.add(a, b),
            Op::Sub => self.add(a, &b.neg()),
            Op::Mul => self.mul(a, b),
            Op::Div => self.div(a, b),
            Op::Mod => self.modulo(a, b),
            Op::Pow => self.pow(a, b),
            Op::Root => self.root(a, b),
            Op::LogBase => {
                let (n, d) = (self.ln(a)?, self.ln(b)?);
                self.div(&n, &d)
            }
            _ => Err(CalcError::InvalidInput),
        }
    }

    fn negate(&mut self, v: &BigFloat) -> BigFloat {
        if v.is_zero() { int(0) } else { v.neg() }
    }

    fn format(&mut self, v: &BigFloat) -> String {
        if v.is_zero() {
            return if self.force_exp { "0e+0".into() } else { "0".into() };
        }
        let n = self.digits;
        let Some((neg, d, exp)) = self.decimal(v, n) else {
            return CalcError::Overflow.message().into();
        };
        if exp > MAX_EXP10 {
            return CalcError::Overflow.message().into();
        }
        let digits: String = d.iter().map(|x| (b'0' + x) as char).collect();
        let mut s = String::from(if neg { "-" } else { "" });
        // Notation décimale tant qu'aucun chiffre significatif n'est perdu.
        let small_ok = exp >= -4 || (exp < 0 && d.len() as i32 - exp <= n as i32);
        if self.force_exp || exp >= n as i32 || !small_ok {
            s.push_str(&digits[..1]);
            if digits.len() > 1 {
                s.push('.');
                s.push_str(&digits[1..]);
            }
            s.push_str(&format!("e{exp:+}"));
        } else if exp < 0 {
            s.push_str("0.");
            s.push_str(&"0".repeat((-exp - 1) as usize));
            s.push_str(&digits);
        } else {
            let whole = exp as usize + 1;
            if digits.len() <= whole {
                s.push_str(&digits);
                s.push_str(&"0".repeat(whole - digits.len()));
            } else {
                s.push_str(&digits[..whole]);
                s.push('.');
                s.push_str(&digits[whole..]);
            }
        }
        localize(&s)
    }

    fn format_input(&self, input: &str) -> String {
        localize(input)
    }

    fn parse(&mut self, input: &str) -> Option<BigFloat> {
        let (mantissa, exp) = input.split_once('e').unwrap_or((input, "0"));
        let digits = mantissa.chars().filter(char::is_ascii_digit).count();
        let leading = mantissa.trim_start_matches(['-', '0', '.']);
        let significant = leading.chars().filter(char::is_ascii_digit).count();
        let exp: i32 = match exp {
            "+" | "-" => 0,
            e => e.parse().ok()?,
        };
        if significant > self.digits || digits > self.digits + 20 || exp.abs() > MAX_EXP10 {
            return None;
        }
        let s = format!("{}e{exp}", mantissa.trim_end_matches('.'));
        let v = BigFloat::parse(&s, Radix::Dec, P, RM, &mut self.cc);
        if v.is_nan() || v.is_inf() {
            return None;
        }
        Some(if v.is_zero() { int(0) } else { v })
    }
}

impl Percent for Real {
    fn percent(&mut self, base: Option<&BigFloat>, v: &BigFloat) -> Res<BigFloat> {
        let r = self.div(v, &int(100))?;
        match base {
            Some(b) => self.mul(b, &r),
            None => Ok(r),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;

    fn engine(immediate: bool) -> Engine<Real> {
        let mut e = Engine::new(Real::new(), immediate);
        e.arith.digits = if immediate { 16 } else { 32 };
        e
    }

    fn feed(e: &mut Engine<Real>, keys: &str) -> String {
        for c in keys.chars() {
            match c {
                '0'..='9' => e.digit(c),
                ',' => e.decimal_point(),
                '+' => e.op(Op::Add),
                '-' => e.op(Op::Sub),
                '*' => e.op(Op::Mul),
                '/' => e.op(Op::Div),
                '^' => e.op(Op::Pow),
                'm' => e.op(Op::Mod),
                'y' => e.op(Op::Root),
                '(' => e.open_paren(),
                ')' => e.close_paren(),
                '=' => e.equals(),
                '%' => e.percent(),
                'n' => e.negate(),
                'e' => e.exponent(),
                '<' => e.backspace(),
                'r' => e.unary("√", Real::sqrt),
                '!' => e.unary("fact", Real::factorial),
                's' => e.unary("sin", |a, v| a.trig(Trig::Sin, v)),
                't' => e.unary("tan", |a, v| a.trig(Trig::Tan, v)),
                'p' => {
                    let v = e.arith.pi();
                    e.set_value(v, Some("π"));
                }
                _ => panic!("touche {c}"),
            }
        }
        e.display().replace('\u{a0}', " ")
    }

    fn std(k: &str) -> String {
        feed(&mut engine(true), k)
    }
    fn sci(k: &str) -> String {
        feed(&mut engine(false), k)
    }

    #[test]
    fn decimals_are_exact() {
        assert_eq!(std("0,1+0,2="), "0,3");
        assert_eq!(std("0,3-0,1-0,2="), "0");
        assert_eq!(std("1/3*3-1="), "0");
        assert_eq!(std("2r*2r="), "2");
        assert_eq!(sci("2r^2-2="), "0");
        assert_eq!(std("1/3="), "0,3333333333333333");
        assert_eq!(std("2/3="), "0,6666666666666667");
    }

    #[test]
    fn precedence() {
        assert_eq!(std("2+3*4="), "20");
        assert_eq!(sci("2+3*4="), "14");
        assert_eq!(sci("(2+3)*4="), "20");
        assert_eq!(sci("2^3^2="), "512");
        assert_eq!(sci("2(3+4="), "14");
        assert_eq!(sci("10-2-3="), "5");
        assert_eq!(sci("2+3+*4="), "14");
    }

    #[test]
    fn windows_behaviours() {
        assert_eq!(std("5+3==="), "14");
        assert_eq!(std("5+="), "10");
        assert_eq!(std("200+10%="), "220");
        assert_eq!(std("200*10%="), "20");
        assert_eq!(std("5+3=2"), "2");
        assert_eq!(std("5+3=+2="), "10");
        assert_eq!(std("12<<"), "0");
        assert_eq!(std("5n-3="), "-8");
        assert_eq!(std("5-*3="), "15");
    }

    #[test]
    fn errors_then_recovery() {
        assert_eq!(std("5/0="), "Division par zéro impossible");
        assert_eq!(std("0/0="), "Résultat non défini");
        assert_eq!(std("5/0=7"), "7");
        assert_eq!(std("9nr"), "Entrée non valide");
        assert_eq!(sci("9e9999*10="), "Dépassement de capacité");
    }

    #[test]
    fn functions() {
        assert_eq!(sci("30s"), "0,5");
        assert_eq!(sci("180s"), "0");
        assert_eq!(sci("45t"), "1");
        assert_eq!(sci("90t"), "Entrée non valide");
        assert_eq!(sci("0!"), "1");
        assert_eq!(sci("20!"), "2 432 902 008 176 640 000");
        assert_eq!(sci("8ny3="), "-2");
        assert_eq!(sci("2n^3="), "-8");
        assert_eq!(sci("7nm3="), "2");
        assert_eq!(sci("p"), "3,1415926535897932384626433832795");
        let mut e = engine(false);
        e.arith.angle = Angle::Rad;
        assert_eq!(feed(&mut e, "ps"), "0");
    }

    #[test]
    fn formatting() {
        assert_eq!(std("1234567,50"), "1 234 567,50");
        assert_eq!(std("1e5="), "100 000");
        assert_eq!(std("1e20="), "1e+20");
        assert_eq!(std("1,5e3n="), "0,0015");
        assert_eq!(std("9999999999999999+1="), "1e+16");
        assert_eq!(std("12345678901234567890"), "1 234 567 890 123 456");
    }

    #[test]
    fn expression_text() {
        let mut e = engine(false);
        feed(&mut e, "2*(1+2)r+");
        assert_eq!(e.expression(), "2 × √(1 + 2) + ");
        feed(&mut e, "4=");
        assert_eq!(e.expression(), "2 × √(1 + 2) + 4 =");
        assert_eq!(e.history.len(), 1);
    }
}
