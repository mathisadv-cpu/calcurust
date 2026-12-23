//! Moteur de saisie et d'évaluation, indépendant du type de nombre et de l'interface.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CalcError {
    DivisionByZero,
    Undefined,
    InvalidInput,
    Overflow,
}

impl CalcError {
    pub fn message(self) -> &'static str {
        match self {
            CalcError::DivisionByZero => "Division par zéro impossible",
            CalcError::Undefined => "Résultat non défini",
            CalcError::InvalidInput => "Entrée non valide",
            CalcError::Overflow => "Dépassement de capacité",
        }
    }
}

pub type Res<T> = Result<T, CalcError>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Root,
    LogBase,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Shl,
    Shr,
}

impl Op {
    pub fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "−",
            Op::Mul => "×",
            Op::Div => "÷",
            Op::Mod => "mod",
            Op::Pow => "^",
            Op::Root => "yroot",
            Op::LogBase => "log base",
            Op::And => "AND",
            Op::Or => "OR",
            Op::Xor => "XOR",
            Op::Nand => "NAND",
            Op::Nor => "NOR",
            Op::Shl => "<<",
            Op::Shr => ">>",
        }
    }

    fn precedence(self) -> u8 {
        match self {
            Op::Or | Op::Nor => 1,
            Op::Xor => 2,
            Op::And | Op::Nand => 3,
            Op::Shl | Op::Shr => 4,
            Op::Add | Op::Sub => 5,
            Op::Mul | Op::Div | Op::Mod => 6,
            Op::Pow | Op::Root | Op::LogBase => 7,
        }
    }
}

/// Arithmétique utilisée par le moteur (réels à haute précision ou entiers machine).
pub trait Arith {
    type V: Clone;
    fn zero(&self) -> Self::V;
    fn binary(&mut self, op: Op, a: &Self::V, b: &Self::V) -> Res<Self::V>;
    fn negate(&mut self, v: &Self::V) -> Self::V;
    fn format(&mut self, v: &Self::V) -> String;
    /// Mise en forme de la saisie en cours, sans la modifier.
    fn format_input(&self, input: &str) -> String;
    /// `None` si la saisie dépasse ce que l'arithmétique accepte.
    fn parse(&mut self, input: &str) -> Option<Self::V>;
}

struct Pending<V> {
    value: V,
    /// Texte à afficher ; `None` pour un simple nombre.
    label: Option<String>,
    op: Op,
}

pub struct HistoryItem<V> {
    pub expr: String,
    pub value: V,
}

pub struct Engine<A: Arith> {
    pub arith: A,
    /// Sans priorité des opérateurs, comme le mode Standard de Windows.
    pub immediate: bool,
    pub memory: Vec<A::V>,
    pub history: Vec<HistoryItem<A::V>>,
    input: Option<String>,
    cur: A::V,
    label: Option<String>,
    operand_ready: bool,
    frames: Vec<Vec<Pending<A::V>>>,
    last: Option<(Op, A::V)>,
    done: Option<String>,
    error: Option<CalcError>,
}

impl<A: Arith> Engine<A> {
    pub fn new(arith: A, immediate: bool) -> Self {
        let zero = arith.zero();
        Self {
            arith,
            immediate,
            memory: Vec::new(),
            history: Vec::new(),
            input: Some("0".into()),
            cur: zero,
            label: None,
            operand_ready: true,
            frames: vec![Vec::new()],
            last: None,
            done: None,
            error: None,
        }
    }

    pub fn clear(&mut self) {
        self.input = Some("0".into());
        self.cur = self.arith.zero();
        self.label = None;
        self.operand_ready = true;
        self.frames = vec![Vec::new()];
        self.last = None;
        self.done = None;
        self.error = None;
    }

    pub fn clear_entry(&mut self) {
        if self.error.is_some() || self.done.is_some() {
            self.clear();
        } else {
            self.input = Some("0".into());
            self.cur = self.arith.zero();
            self.label = None;
            self.operand_ready = true;
        }
    }

    /// Abandonne le calcul en cours mais garde la valeur affichée.
    pub fn reset_keep_value(&mut self) {
        if self.error.is_some() {
            return self.clear();
        }
        let v = self.cur.clone();
        self.clear();
        self.input = None;
        self.cur = v;
    }

    pub fn error(&self) -> Option<CalcError> {
        self.error
    }

    pub fn value(&self) -> &A::V {
        &self.cur
    }

    pub fn open_parens(&self) -> usize {
        self.frames.len() - 1
    }

    pub fn has_entry(&self) -> bool {
        self.error.is_none() && self.done.is_none() && self.input.as_deref() != Some("0")
    }

    pub fn display(&mut self) -> String {
        if let Some(e) = self.error {
            return e.message().into();
        }
        match &self.input {
            Some(s) => self.arith.format_input(s),
            None => self.arith.format(&self.cur),
        }
    }

    pub fn expression(&mut self) -> String {
        if let Some(d) = &self.done {
            return d.clone();
        }
        let mut s = self.pending_text(0);
        if let Some(l) = self.label.as_ref().filter(|_| self.operand_ready) {
            s.push_str(l);
        }
        s
    }

    fn pending_text(&mut self, from: usize) -> String {
        let mut s = String::new();
        for i in from..self.frames.len() {
            if i > from {
                s.push('(');
            }
            for p in &self.frames[i] {
                match &p.label {
                    Some(l) => s.push_str(l),
                    None => s.push_str(&self.arith.format(&p.value)),
                }
                s.push(' ');
                s.push_str(p.op.symbol());
                s.push(' ');
            }
        }
        s
    }

    fn operand_text(&mut self) -> String {
        match &self.label {
            Some(l) => l.clone(),
            None => self.arith.format(&self.cur),
        }
    }

    pub fn set_error(&mut self, e: CalcError) {
        self.done = Some(self.pending_text(0));
        self.error = Some(e);
        self.input = None;
    }

    fn edit_input(&mut self, f: impl FnOnce(&mut String)) {
        if self.error.is_some() {
            self.clear();
        }
        let fresh = self.input.is_none() || self.done.is_some();
        let mut s = match &self.input {
            Some(s) if !fresh => s.clone(),
            _ => "0".to_string(),
        };
        f(&mut s);
        if let Some(v) = self.arith.parse(&s) {
            self.cur = v;
            self.input = Some(s);
            self.label = None;
            self.operand_ready = true;
            self.done = None;
        }
    }

    pub fn digit(&mut self, c: char) {
        self.edit_input(|s| {
            if s == "0" {
                s.clear();
            } else if s == "-0" {
                s.truncate(1);
            }
            s.push(c);
        });
    }

    pub fn decimal_point(&mut self) {
        self.edit_input(|s| {
            if !s.contains(['.', 'e']) {
                s.push('.');
            }
        });
    }

    pub fn exponent(&mut self) {
        self.edit_input(|s| {
            if !s.contains('e') {
                s.push_str("e+");
            }
        });
    }

    pub fn backspace(&mut self) {
        if self.error.is_some() {
            self.clear();
        } else if self.done.is_some() {
            self.done = None;
        } else if self.input.is_some() {
            self.edit_input(|s| {
                s.pop();
                if s.ends_with('e') {
                    s.pop();
                }
                if s.is_empty() || s == "-" {
                    *s = "0".into();
                }
            });
        }
    }

    pub fn negate(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.done.is_none() && self.input.is_some() {
            self.edit_input(|s| {
                if let Some(i) = s.find('e') {
                    let sign = if s[i + 1..].starts_with('-') { "+" } else { "-" };
                    s.replace_range(i + 1..i + 2, sign);
                } else if let Some(rest) = s.strip_prefix('-') {
                    *s = rest.into();
                } else if s != "0" {
                    s.insert(0, '-');
                }
            });
        } else {
            self.unary("negate", |a, v| Ok(a.negate(v)));
        }
    }

    /// Remplace l'opérande courant par une valeur (constante, mémoire, historique...).
    pub fn set_value(&mut self, v: A::V, label: Option<&str>) {
        if self.error.is_some() {
            self.clear();
        }
        self.done = None;
        self.input = None;
        self.cur = v;
        self.label = label.map(Into::into);
        self.operand_ready = true;
    }

    pub fn unary(&mut self, name: &str, f: impl FnOnce(&mut A, &A::V) -> Res<A::V>) {
        if self.error.is_some() {
            return;
        }
        let inner = self.operand_text();
        // Évite les doubles parenthèses : sin((1 + 2)) -> sin(1 + 2)
        let label = if self.label.is_some() && inner.starts_with('(') {
            format!("{name}{inner}")
        } else {
            format!("{name}({inner})")
        };
        match f(&mut self.arith, &self.cur) {
            Ok(v) => self.set_value(v, Some(&label)),
            Err(e) => self.set_error(e),
        }
    }

    pub fn percent(&mut self)
    where
        A: Percent,
    {
        if self.error.is_some() {
            return;
        }
        let base = match self.frames.last().and_then(|f| f.last()) {
            Some(p) if matches!(p.op, Op::Add | Op::Sub) => {
                let frame = self.frames.last().unwrap();
                match Self::partial(&mut self.arith, self.immediate, frame) {
                    Ok(v) => Some(v),
                    Err(e) => return self.set_error(e),
                }
            }
            _ => None,
        };
        match self.arith.percent(base.as_ref(), &self.cur) {
            Ok(v) => {
                let label = self.arith.format(&v);
                self.set_value(v, Some(&label));
            }
            Err(e) => self.set_error(e),
        }
    }

    pub fn op(&mut self, op: Op) {
        if self.error.is_some() {
            return;
        }
        let replace = !self.operand_ready && !self.frames.last().unwrap().is_empty();
        if replace {
            self.frames.last_mut().unwrap().last_mut().unwrap().op = op;
        } else {
            let p = Pending { value: self.cur.clone(), label: self.label.take(), op };
            self.frames.last_mut().unwrap().push(p);
        }
        self.done = None;
        self.input = None;
        self.label = None;
        self.operand_ready = false;
        match Self::partial(&mut self.arith, self.immediate, self.frames.last().unwrap()) {
            Ok(v) => self.cur = v,
            Err(e) => self.set_error(e),
        }
    }

    pub fn open_paren(&mut self) {
        if self.error.is_some() || self.done.is_some() {
            self.clear();
            self.operand_ready = false;
        }
        // Multiplication implicite : 5( -> 5 × (
        if self.operand_ready && (self.label.is_some() || self.input.as_deref() != Some("0")) {
            self.op(Op::Mul);
        }
        if self.error.is_some() || self.frames.len() > 200 {
            return;
        }
        self.frames.push(Vec::new());
        self.input = None;
        self.cur = self.arith.zero();
        self.label = None;
        self.operand_ready = false;
    }

    pub fn close_paren(&mut self) {
        if self.error.is_some() || self.frames.len() < 2 {
            return;
        }
        let text = self.pending_text(self.frames.len() - 1) + &self.operand_text();
        let frame = self.frames.pop().unwrap();
        match Self::eval(&mut self.arith, self.immediate, &frame, &self.cur) {
            Ok(v) => self.set_value(v, Some(&format!("({text})"))),
            Err(e) => self.set_error(e),
        }
    }

    pub fn equals(&mut self) {
        if self.error.is_some() {
            return self.clear();
        }
        let expr;
        let result;
        if let (Some(_), Some((op, b))) = (&self.done, self.last.clone()) {
            // « = » répété : on réapplique la dernière opération.
            expr = format!(
                "{} {} {} =",
                self.arith.format(&self.cur),
                op.symbol(),
                self.arith.format(&b)
            );
            result = self.arith.binary(op, &self.cur, &b);
        } else {
            while self.frames.len() > 1 {
                self.close_paren();
                if self.error.is_some() {
                    return;
                }
            }
            expr = self.pending_text(0) + &self.operand_text() + " =";
            let frame = &self.frames[0];
            self.last = frame.last().map(|p| (p.op, self.cur.clone()));
            result = Self::eval(&mut self.arith, self.immediate, frame, &self.cur);
        }
        match result {
            Ok(v) => {
                self.frames = vec![Vec::new()];
                self.history.push(HistoryItem { expr: expr.clone(), value: v.clone() });
                if self.history.len() > 200 {
                    self.history.remove(0);
                }
                self.set_value(v, None);
                self.done = Some(expr);
            }
            Err(e) => {
                self.set_error(e);
                self.done = Some(expr);
            }
        }
    }

    /// Transforme toutes les valeurs stockées (changement de taille de mot).
    pub fn map_values(&mut self, f: impl Fn(&A::V) -> A::V) {
        self.input = None;
        self.cur = f(&self.cur);
        for p in self.frames.iter_mut().flatten() {
            p.value = f(&p.value);
        }
        for m in &mut self.memory {
            *m = f(m);
        }
        if let Some((_, v)) = &mut self.last {
            *v = f(v);
        }
    }

    /// Fige la saisie en valeur (nécessaire avant un changement de base).
    pub fn commit_input(&mut self) {
        self.input = None;
    }

    fn reduces(immediate: bool, left: Op, right: Op) -> bool {
        let (l, r) = (left.precedence(), right.precedence());
        // L'exponentiation est associative à droite : 2^3^2 = 2^9
        immediate || l > r || (l == r && left != Op::Pow)
    }

    fn eval(a: &mut A, imm: bool, frame: &[Pending<A::V>], last: &A::V) -> Res<A::V> {
        let (mut vals, mut ops) = Self::reduce(a, imm, frame)?;
        vals.push(last.clone());
        while let Some(op) = ops.pop() {
            Self::apply(a, &mut vals, op)?;
        }
        Ok(vals.pop().unwrap())
    }

    fn partial(a: &mut A, imm: bool, frame: &[Pending<A::V>]) -> Res<A::V> {
        Ok(Self::reduce(a, imm, frame)?.0.pop().unwrap())
    }

    fn reduce(a: &mut A, imm: bool, frame: &[Pending<A::V>]) -> Res<(Vec<A::V>, Vec<Op>)> {
        let (mut vals, mut ops) = (Vec::new(), Vec::<Op>::new());
        for p in frame {
            vals.push(p.value.clone());
            while let Some(&top) = ops.last() {
                if !Self::reduces(imm, top, p.op) {
                    break;
                }
                ops.pop();
                Self::apply(a, &mut vals, top)?;
            }
            ops.push(p.op);
        }
        Ok((vals, ops))
    }

    fn apply(a: &mut A, vals: &mut Vec<A::V>, op: Op) -> Res<()> {
        let r = vals.pop().unwrap();
        let l = vals.pop().unwrap();
        vals.push(a.binary(op, &l, &r)?);
        Ok(())
    }

    // --- Mémoire ---

    pub fn memory_store(&mut self) {
        if self.error.is_none() {
            self.memory.push(self.cur.clone());
        }
    }

    pub fn memory_add(&mut self, op: Op) {
        if self.error.is_some() {
            return;
        }
        let m = self.memory.pop().unwrap_or_else(|| self.arith.zero());
        match self.arith.binary(op, &m, &self.cur) {
            Ok(v) => self.memory.push(v),
            Err(_) => self.memory.push(m),
        }
    }

    pub fn memory_recall(&mut self, i: usize) {
        if let Some(v) = self.memory.get(i).cloned() {
            self.set_value(v, None);
        }
    }
}

pub trait Percent: Arith {
    /// `base` est présent pour « a + b % » et « a − b % ».
    fn percent(&mut self, base: Option<&Self::V>, v: &Self::V) -> Res<Self::V>;
}
