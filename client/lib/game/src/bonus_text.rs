//! dx (d57o; playtest: "some of the items say special effect or just some generic description"): an item's rAthena
//! script in plain English, the way kRO's descriptions phrase it. Every bonus of the server's `doc/item_bonus.txt`
//! (bonus .. bonus5, autobonus 1-3, bonus_script, skill) and what usable items do (itemheal, sc_start, getitem...),
//! under their conditions (refine, base level, job, stats, skill levels, enchant grade, worn items: "Refine +7 or
//! higher: ATK +5%"), with values that scale ("ATK +2 per refine", "MATK +1 per 10 base INT"). Races, elements,
//! sizes, classes, statuses, jobs and weapon types by name; skills, items and monsters through [`Names`] (the game's
//! skill, item and monster names). What cannot be read is shown as itself in words ("Effect: set mado gear"), never
//! as a placeholder; [`leftovers`] counts those.
//!
//! A real parser (statements and expressions), not a line scan: `if / else if / else`, blocks, `switch`, `for` over
//! a `setarray`, variables (`.@r = getrefine();` then `bonus bAtk,5*.@r;`), `set`, `+=`.

use crate::item_bonus::{Stat, stats_of};
use std::collections::HashMap;

/// The names the text uses that the script only gives by constant or id
pub trait Names {
    /// A skill's name by its constant ("MG_FIREBOLT") or id ("19")
    fn skill(&self, _key: &str) -> Option<String> {
        None
    }
    /// An item's name by id ("501") or AegisName ("Red_Potion")
    fn item(&self, _key: &str) -> Option<String> {
        None
    }
    /// A monster's name by id ("1002") or AegisName ("PORING")
    fn monster(&self, _key: &str) -> Option<String> {
        None
    }
}

/// No names: the constants in words
pub struct NoNames;
impl Names for NoNames {}

/// The bundled server's databases (skill_db, item_db, mob_db) once read
pub struct DbNames;
impl Names for DbNames {
    fn skill(&self, key: &str) -> Option<String> {
        let db = crate::skill_db::SkillDb::get()?;
        let s = match key.parse::<u32>() {
            Ok(id) => db.skill(id),
            Err(_) => db.named(key),
        }?;
        (!s.description.is_empty()).then(|| s.description.clone())
    }
    fn item(&self, key: &str) -> Option<String> {
        let db = crate::item_db::ItemDb::get()?;
        match key.parse::<u32>() {
            Ok(id) => db.item(id).map(|e| e.name.clone()),
            Err(_) => db.all().find(|e| e.aegis == key).map(|e| e.name.clone()),
        }
    }
    fn monster(&self, key: &str) -> Option<String> {
        let db = crate::journal::mobs::MobDb::get()?;
        match key.parse::<u32>() {
            Ok(id) => db.mob(id).map(|m| m.name.clone()),
            Err(_) => db.by_aegis(key).map(|m| m.name.clone()),
        }
    }
}

/// The script in words, one line a thing it does; conditions in front ("Refine +7 or higher: ATK +5%")
pub fn lines(script: &str, names: &dyn Names) -> Vec<String> {
    let mut r = Reader::new(names);
    r.script(script);
    r.out
}

/// [`lines`], and how many statements were not understood (shown as themselves in words)
pub fn lines_counted(script: &str, names: &dyn Names) -> (Vec<String>, usize) {
    let mut r = Reader::new(names);
    r.script(script);
    (r.out, r.unread)
}

/// The statements of `script` not understood (each is still shown, as itself in words)
pub fn leftovers(script: &str) -> Vec<String> {
    let mut r = Reader::new(&NoNames);
    r.script(script);
    r.unread_list
}

/// The lines of the bonuses a comparison card does not already show as numbers: everything but top-level plain
/// stat bonuses (`bonus bStr,2;`)
pub fn special_lines(script: &str, names: &dyn Names) -> Vec<String> {
    let mut r = Reader::new(names);
    r.skip_plain = true;
    r.script(script);
    r.out
}

// ---------------------------------------------------------------------------------------------------------------
// Tokens

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(i64),
    Id(String),
    Str(String),
    P(&'static str),
}

const PUNCT: [&str; 34] = [
    "<<=", ">>=", "==", "!=", ">=", "<=", "&&", "||", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "++", "--",
    "+", "-", "*", "/", "%", "<", ">", "=", "!", "&", "|", "^", "~", "?", ":",
];

fn lex(s: &str) -> Vec<Tok> {
    let c: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if ch == '"' {
            let mut t = String::new();
            i += 1;
            while i < c.len() && c[i] != '"' {
                if c[i] == '\\' && i + 1 < c.len() {
                    i += 1;
                }
                t.push(c[i]);
                i += 1;
            }
            i += 1;
            out.push(Tok::Str(t));
            continue;
        }
        if ch.is_ascii_digit() {
            let start = i;
            if ch == '0' && matches!(c.get(i + 1), Some('x') | Some('X')) {
                i += 2;
                while i < c.len() && c[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let h: String = c[start + 2..i].iter().collect();
                out.push(Tok::Num(i64::from_str_radix(&h, 16).unwrap_or(0)));
                continue;
            }
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
            let n: String = c[start..i].iter().collect();
            out.push(Tok::Num(n.parse().unwrap_or(i64::MAX)));
            continue;
        }
        if ch.is_alphanumeric() || ch == '_' || ch == '.' || ch == '@' || ch == '$' || ch == '\'' || ch == '#' {
            let start = i;
            while i < c.len() && (c[i].is_alphanumeric() || matches!(c[i], '_' | '.' | '@' | '$' | '\'' | '#')) {
                i += 1;
            }
            out.push(Tok::Id(c[start..i].iter().collect()));
            continue;
        }
        if matches!(ch, '(' | ')' | '{' | '}' | '[' | ']' | ',' | ';') {
            out.push(Tok::P(match ch {
                '(' => "(",
                ')' => ")",
                '{' => "{",
                '}' => "}",
                '[' => "[",
                ']' => "]",
                ',' => ",",
                _ => ";",
            }));
            i += 1;
            continue;
        }
        let rest: String = c[i..(i + 3).min(c.len())].iter().collect();
        match PUNCT.iter().find(|p| rest.starts_with(**p)) {
            Some(p) => {
                out.push(Tok::P(p));
                i += p.chars().count();
            }
            None => i += 1,
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// Expressions and statements

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i64),
    Str(String),
    /// A constant or a variable
    Id(String),
    Call(String, Vec<Expr>),
    Index(String, Box<Expr>),
    Un(&'static str, Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Tern(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone)]
enum Stmt {
    Cmd(String, Vec<Expr>),
    Assign(String, Option<Expr>, &'static str, Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    /// subject, (case values (empty: default), body)
    Switch(Expr, Vec<(Vec<Expr>, Vec<Stmt>)>),
    /// init, condition, step, body
    For(Vec<Stmt>, Option<Expr>, Vec<Stmt>, Vec<Stmt>),
    Silent,
    /// Not parsed: the text
    Raw(String),
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

fn is_var(s: &str) -> bool {
    s.starts_with(".@") || s.starts_with('@') || s.starts_with('.') || s.starts_with('$') || s.starts_with('#')
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn peek_at(&self, k: usize) -> Option<&Tok> {
        self.t.get(self.i + k)
    }
    fn is_p(&self, p: &str) -> bool {
        matches!(self.peek(), Some(Tok::P(q)) if *q == p)
    }
    fn eat(&mut self, p: &str) -> bool {
        if self.is_p(p) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, p: &str) -> Option<()> {
        self.eat(p).then_some(())
    }
    fn is_id(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(x)) if x == w)
    }

    fn block(&mut self) -> Vec<Stmt> {
        let mut out = Vec::new();
        while self.peek().is_some() && !self.is_p("}") {
            let start = self.i;
            match self.stmt() {
                Some(s) => out.push(s),
                None => {
                    // not parsed: up to the next ; at this depth (or the block's end), kept as text
                    self.i = start;
                    let mut depth = 0i32;
                    let mut text = Vec::new();
                    while let Some(t) = self.peek().cloned() {
                        match &t {
                            Tok::P("{") | Tok::P("(") | Tok::P("[") => depth += 1,
                            Tok::P("}") | Tok::P(")") | Tok::P("]") => {
                                if depth == 0 {
                                    break;
                                }
                                depth -= 1;
                            }
                            Tok::P(";") if depth == 0 => {
                                self.i += 1;
                                break;
                            }
                            _ => {}
                        }
                        text.push(t);
                        self.i += 1;
                    }
                    if self.i == start {
                        self.i += 1;
                    }
                    if !text.is_empty() {
                        out.push(Stmt::Raw(tokens_text(&text)));
                    }
                }
            }
        }
        out
    }

    fn body(&mut self) -> Option<Vec<Stmt>> {
        if self.eat("{") {
            let b = self.block();
            self.expect("}")?;
            Some(b)
        } else {
            Some(vec![self.stmt()?])
        }
    }

    fn stmt(&mut self) -> Option<Stmt> {
        if self.eat(";") {
            return Some(Stmt::Silent);
        }
        if self.is_p("{") {
            let b = self.body()?;
            return Some(Stmt::If(Expr::Num(1), b, Vec::new()));
        }
        let Some(Tok::Id(w)) = self.peek().cloned() else { return None };
        match w.as_str() {
            "if" => {
                self.i += 1;
                self.expect("(")?;
                let c = self.expr()?;
                self.expect(")")?;
                let then = self.body()?;
                let els = if self.is_id("else") {
                    self.i += 1;
                    self.body()?
                } else {
                    Vec::new()
                };
                return Some(Stmt::If(c, then, els));
            }
            "switch" => {
                self.i += 1;
                self.expect("(")?;
                let subj = self.expr()?;
                self.expect(")")?;
                self.expect("{")?;
                let mut cases: Vec<(Vec<Expr>, Vec<Stmt>)> = Vec::new();
                while !self.is_p("}") {
                    self.peek()?;
                    if self.is_id("case") {
                        self.i += 1;
                        let v = self.expr()?;
                        self.expect(":")?;
                        // case A: case B: share a body
                        match cases.last_mut() {
                            Some((vals, body)) if body.is_empty() && !vals.is_empty() => vals.push(v),
                            _ => cases.push((vec![v], Vec::new())),
                        }
                    } else if self.is_id("default") {
                        self.i += 1;
                        self.expect(":")?;
                        cases.push((Vec::new(), Vec::new()));
                    } else {
                        let s = self.stmt()?;
                        cases.last_mut()?.1.push(s);
                    }
                }
                self.expect("}")?;
                return Some(Stmt::Switch(subj, cases));
            }
            "for" => {
                self.i += 1;
                self.expect("(")?;
                let mut init = Vec::new();
                if !self.is_p(";") {
                    init.push(self.simple()?);
                }
                self.expect(";")?;
                let cond = if self.is_p(";") { None } else { Some(self.expr()?) };
                self.expect(";")?;
                let mut step = Vec::new();
                if !self.is_p(")") {
                    step.push(self.simple()?);
                }
                self.expect(")")?;
                let body = self.body()?;
                return Some(Stmt::For(init, cond, step, body));
            }
            "while" => {
                self.i += 1;
                self.expect("(")?;
                let cond = self.expr()?;
                self.expect(")")?;
                let body = self.body()?;
                return Some(Stmt::For(Vec::new(), Some(cond), Vec::new(), body));
            }
            "end" | "return" | "break" | "close" => {
                self.i += 1;
                while !self.is_p(";") && self.peek().is_some() && !self.is_p("}") {
                    self.i += 1;
                }
                self.eat(";");
                return Some(Stmt::Silent);
            }
            _ => {}
        }
        let s = self.simple()?;
        if !self.eat(";") && !self.is_p("}") && self.peek().is_some() {
            return None;
        }
        Some(s)
    }

    /// An assignment, `x++`, or a command with its arguments (no `;`)
    fn simple(&mut self) -> Option<Stmt> {
        let Some(Tok::Id(w)) = self.peek().cloned() else { return None };
        // x = e, x += e, x[i] = e, x++
        let mut k = 1;
        let mut index = None;
        if matches!(self.peek_at(1), Some(Tok::P("["))) {
            let save = self.i;
            self.i += 2;
            let e = self.expr()?;
            if !self.eat("]") {
                self.i = save;
                return None;
            }
            index = Some(e);
            k = self.i - save;
            self.i = save;
        }
        if let Some(Tok::P(op)) = self.peek_at(k).cloned()
            && matches!(op, "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "++" | "--" | "&=" | "|=")
        {
            self.i += k + 1;
            let value = if matches!(op, "++" | "--") { Expr::Num(1) } else { self.expr()? };
            let op = match op {
                "++" => "+=",
                "--" => "-=",
                o => o,
            };
            return Some(Stmt::Assign(w, index, op, value));
        }
        self.i += 1;
        // `set .@x, e`
        if w == "set" {
            let call = self.eat("(");
            let Some(Tok::Id(v)) = self.peek().cloned() else { return None };
            self.i += 1;
            self.expect(",")?;
            let e = self.expr()?;
            if call {
                self.expect(")")?;
            }
            return Some(Stmt::Assign(v, None, "=", e));
        }
        // cmd(args) or cmd args
        let mut args = Vec::new();
        if self.is_p("(") {
            // `cmd(a,b);`: the whole argument list in parentheses, unless an operator follows the ')'
            let save = self.i;
            self.i += 1;
            let mut ok = true;
            if !self.is_p(")") {
                loop {
                    match self.expr() {
                        Some(e) => args.push(e),
                        None => {
                            ok = false;
                            break;
                        }
                    }
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            if ok && self.eat(")") && (self.is_p(";") || self.is_p("}") || self.peek().is_none()) {
                return Some(Stmt::Cmd(w, args));
            }
            self.i = save;
            args.clear();
        }
        if !(self.is_p(";") || self.is_p("}") || self.peek().is_none()) {
            loop {
                args.push(self.expr()?);
                if !self.eat(",") {
                    break;
                }
            }
        }
        Some(Stmt::Cmd(w, args))
    }

    fn expr(&mut self) -> Option<Expr> {
        self.ternary()
    }

    fn ternary(&mut self) -> Option<Expr> {
        let c = self.binary(0)?;
        if self.eat("?") {
            let a = self.ternary()?;
            self.expect(":")?;
            let b = self.ternary()?;
            return Some(Expr::Tern(Box::new(c), Box::new(a), Box::new(b)));
        }
        Some(c)
    }

    fn binary(&mut self, level: usize) -> Option<Expr> {
        const LEVELS: [&[&str]; 10] = [
            &["||"],
            &["&&"],
            &["|"],
            &["^"],
            &["&"],
            &["==", "!="],
            &["<", "<=", ">", ">="],
            &["<<", ">>"],
            &["+", "-"],
            &["*", "/", "%"],
        ];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut l = self.binary(level + 1)?;
        loop {
            let Some(Tok::P(op)) = self.peek().cloned() else { break };
            if !LEVELS[level].contains(&op) {
                break;
            }
            self.i += 1;
            let r = self.binary(level + 1)?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
        Some(l)
    }

    fn unary(&mut self) -> Option<Expr> {
        for op in ["-", "!", "~", "+"] {
            if self.eat(op) {
                let e = self.unary()?;
                return Some(if op == "+" { e } else { Expr::Un(op, Box::new(e)) });
            }
        }
        self.primary()
    }

    fn primary(&mut self) -> Option<Expr> {
        let t = self.peek()?.clone();
        self.i += 1;
        match t {
            Tok::Num(n) => Some(Expr::Num(n)),
            Tok::Str(s) => Some(Expr::Str(s)),
            Tok::P("(") => {
                let e = self.expr()?;
                self.expect(")")?;
                Some(e)
            }
            Tok::Id(w) => {
                if self.eat("(") {
                    let mut args = Vec::new();
                    if !self.is_p(")") {
                        loop {
                            args.push(self.expr()?);
                            if !self.eat(",") {
                                break;
                            }
                        }
                    }
                    self.expect(")")?;
                    return Some(Expr::Call(w, args));
                }
                if self.eat("[") {
                    let e = self.expr()?;
                    self.expect("]")?;
                    return Some(Expr::Index(w, Box::new(e)));
                }
                Some(Expr::Id(w))
            }
            _ => None,
        }
    }
}

fn tokens_text(t: &[Tok]) -> String {
    let mut out = String::new();
    for (k, tok) in t.iter().enumerate() {
        let s = match tok {
            Tok::Num(n) => n.to_string(),
            Tok::Id(w) => w.clone(),
            Tok::Str(s) => format!("\"{s}\""),
            Tok::P(p) => p.to_string(),
        };
        if k > 0 && !matches!(tok, Tok::P(",") | Tok::P(")") | Tok::P("]")) && !out.ends_with('(') && !out.ends_with('[') {
            out.push(' ');
        }
        out.push_str(&s);
    }
    out
}

fn parse(script: &str) -> Vec<Stmt> {
    let mut p = Parser { t: lex(script), i: 0 };
    let mut out = Vec::new();
    while p.peek().is_some() {
        out.extend(p.block());
        // a stray '}'
        p.eat("}");
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// Reading: variables, conditions, lines

struct Reader<'a> {
    names: &'a dyn Names,
    vars: HashMap<String, Expr>,
    arrays: HashMap<String, Vec<Expr>>,
    conds: Vec<Expr>,
    out: Vec<String>,
    unread: usize,
    unread_list: Vec<String>,
    skip_plain: bool,
    depth: usize,
    splits: usize,
}

impl<'a> Reader<'a> {
    fn new(names: &'a dyn Names) -> Reader<'a> {
        Reader {
            names,
            vars: HashMap::new(),
            arrays: HashMap::new(),
            conds: Vec::new(),
            out: Vec::new(),
            unread: 0,
            unread_list: Vec::new(),
            skip_plain: false,
            depth: 0,
            splits: 0,
        }
    }

    fn script(&mut self, script: &str) {
        let stmts = parse(script);
        self.stmts(&stmts);
    }

    fn stmts(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn push(&mut self, words: String) {
        let mut atoms = Vec::new();
        for c in self.conds.iter().filter(|c| **c != Expr::Num(1)) {
            and_atoms(c, &mut atoms);
        }
        let conds = merge_conditions(atoms);
        let line = if conds.is_empty() {
            words
        } else {
            let c = conds.iter().map(|c| cond_inner(c, self.names)).collect::<Vec<_>>().join(", ");
            format!("{}: {words}", capital(&c))
        };
        if !self.out.contains(&line) {
            self.out.push(line);
        }
    }

    fn not_read(&mut self, text: &str) {
        self.unread += 1;
        self.unread_list.push(text.to_string());
    }

    fn subst(&self, e: &Expr) -> Expr {
        self.subst_d(e, 0)
    }

    fn subst_d(&self, e: &Expr, d: usize) -> Expr {
        if d > 12 {
            return e.clone();
        }
        let s = |x: &Expr| Box::new(self.subst_d(x, d + 1));
        let out = match e {
            Expr::Id(v) if is_var(v) => match self.vars.get(v) {
                Some(x) => self.subst_d(x, d + 1),
                None => e.clone(),
            },
            Expr::Index(a, i) => {
                let i = self.subst_d(i, d + 1);
                match (self.arrays.get(a), fold(&i)) {
                    (Some(vals), Expr::Num(n)) if n >= 0 && (n as usize) < vals.len() => self.subst_d(&vals[n as usize], d + 1),
                    _ => Expr::Index(a.clone(), Box::new(i)),
                }
            }
            Expr::Call(f, a) if f == "getarraysize" => match a.first() {
                Some(Expr::Id(v)) if self.arrays.contains_key(v) => Expr::Num(self.arrays[v].len() as i64),
                _ => e.clone(),
            },
            Expr::Call(f, a) => Expr::Call(f.clone(), a.iter().map(|x| self.subst_d(x, d + 1)).collect()),
            Expr::Un(o, x) => Expr::Un(o, s(x)),
            Expr::Bin(o, l, r) => Expr::Bin(o, s(l), s(r)),
            Expr::Tern(c, a, b) => Expr::Tern(s(c), s(a), s(b)),
            _ => e.clone(),
        };
        fold(&out)
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Silent => {}
            Stmt::Raw(t) => {
                self.not_read(t);
                self.push(raw_words(t));
            }
            Stmt::Assign(v, idx, op, e) => {
                let e = self.subst(e);
                if let Some(i) = idx {
                    let at = fold(&self.subst(i));
                    if let (Some(arr), Expr::Num(n)) = (self.arrays.get_mut(v), at)
                        && n >= 0
                    {
                        let n = n as usize;
                        if arr.len() <= n {
                            arr.resize(n + 1, Expr::Num(0));
                        }
                        arr[n] = e;
                    }
                    return;
                }
                let value = match *op {
                    "=" => e,
                    o => {
                        let old = self.vars.get(v).cloned().unwrap_or(Expr::Num(0));
                        let bin = match o {
                            "+=" => "+",
                            "-=" => "-",
                            "*=" => "*",
                            "/=" => "/",
                            "%=" => "%",
                            "&=" => "&",
                            _ => "|",
                        };
                        fold(&Expr::Bin(bin, Box::new(old), Box::new(e)))
                    }
                };
                // a value set under a condition: the condition goes with it
                let value = match self.conds.iter().filter(|c| **c != Expr::Num(1)).cloned().reduce(|a, b| Expr::Bin("&&", Box::new(a), Box::new(b))) {
                    Some(c) if *op == "=" && self.vars.contains_key(v) => {
                        Expr::Tern(Box::new(c), Box::new(value), Box::new(self.vars[v].clone()))
                    }
                    _ => value,
                };
                self.vars.insert(v.clone(), value);
            }
            Stmt::If(c, then, els) => {
                let c = self.subst(c);
                match truth(&c) {
                    Some(true) => self.stmts(then),
                    Some(false) => self.stmts(els),
                    None => {
                        self.conds.push(c.clone());
                        self.stmts(then);
                        self.conds.pop();
                        if !els.is_empty() {
                            self.conds.push(negate(&c));
                            self.stmts(els);
                            self.conds.pop();
                        }
                    }
                }
            }
            Stmt::Switch(subj, cases) => {
                let subj = self.subst(subj);
                let mut others: Vec<Expr> = Vec::new();
                for (vals, body) in cases {
                    let c = if vals.is_empty() {
                        others.iter().map(negate).reduce(|a, b| Expr::Bin("&&", Box::new(a), Box::new(b))).unwrap_or(Expr::Num(1))
                    } else {
                        let c = vals
                            .iter()
                            .map(|v| Expr::Bin("==", Box::new(subj.clone()), Box::new(self.subst(v))))
                            .reduce(|a, b| Expr::Bin("||", Box::new(a), Box::new(b)))
                            .unwrap_or(Expr::Num(1));
                        others.push(c.clone());
                        c
                    };
                    self.conds.push(c);
                    self.stmts(body);
                    self.conds.pop();
                }
            }
            Stmt::For(init, cond, step, body) => {
                self.stmts(init);
                let mut n = 0;
                loop {
                    let go = match cond {
                        Some(c) => truth(&self.subst(c)),
                        None => Some(false),
                    };
                    match go {
                        Some(true) if n < 30 => {}
                        Some(_) => break,
                        None => {
                            if n == 0 {
                                // a loop over something not known: its body once, as "repeatedly"
                                self.stmts(body);
                            }
                            break;
                        }
                    }
                    self.stmts(body);
                    self.stmts(step);
                    n += 1;
                }
            }
            Stmt::Cmd(cmd, args) => self.command(cmd, args),
        }
    }

    fn command(&mut self, cmd: &str, args: &[Expr]) {
        if cmd == "setarray" {
            if let Some(Expr::Id(v)) = args.first() {
                let vals: Vec<Expr> = args[1..].iter().map(|a| self.subst(a)).collect();
                self.arrays.insert(v.clone(), vals);
            } else if let Some(Expr::Index(v, i)) = args.first()
                && let Expr::Num(start) = fold(&self.subst(i))
            {
                let arr = self.arrays.entry(v.clone()).or_default();
                for (k, a) in args[1..].iter().enumerate() {
                    let at = start as usize + k;
                    if arr.len() <= at {
                        arr.resize(at + 1, Expr::Num(0));
                    }
                    arr[at] = a.clone();
                }
            }
            return;
        }
        if matches!(cmd, "cleararray" | "deletearray" | "copyarray") {
            return;
        }
        let a: Vec<Expr> = args.iter().map(|x| self.subst(x)).collect();
        if self.skip_plain
            && cmd == "bonus"
            && self.conds.iter().all(|c| *c == Expr::Num(1))
            && let (Some(Expr::Id(k)), Some(Expr::Num(_))) = (a.first(), a.get(1))
            && stats_of(k).is_some()
        {
            return;
        }
        // a value with `c ? x : y` in it: a line for each side (bonuses add up)
        if matches!(cmd, "bonus" | "bonus2" | "bonus3" | "bonus4" | "bonus5" | "skill" | "itemskill") && a.len() >= 2 {
            let last = a.len() - 1;
            let vi = (1..a.len()).find(|&i| if i == last && cmd != "skill" { has_tern(&a[i]) } else { matches!(a[i], Expr::Tern(..)) });
            if let Some(vi) = vi
                && self.splits < 6
            {
                let sides = if vi == last && cmd.starts_with("bonus") {
                    split_value(&a[vi])
                } else if let Expr::Tern(c, x, y) = &a[vi] {
                    vec![(vec![(**c).clone()], (**x).clone()), (vec![negate(c)], (**y).clone())]
                } else {
                    Vec::new()
                };
                for (conds, v) in sides {
                    let mut b = a.clone();
                    b[vi] = v;
                    let n = conds.len();
                    self.conds.extend(conds);
                    self.splits += 1;
                    self.command(cmd, &b);
                    self.splits -= 1;
                    self.conds.truncate(self.conds.len() - n);
                }
                return;
            }
        }
        self.say(cmd, &a);
    }

    fn say(&mut self, cmd: &str, a: &[Expr]) {
        match command_words(cmd, a, self) {
            Words::Lines(ls) => {
                for l in ls {
                    self.push(l);
                }
            }
            Words::Silent => {}
            Words::Unknown => {
                let text = format!("{cmd} {}", a.iter().map(|x| expr_src(x)).collect::<Vec<_>>().join(","));
                self.not_read(text.trim());
                let w = if cmd.starts_with("bonus") {
                    match a.first() {
                        Some(Expr::Id(k)) => {
                            let rest: Vec<String> = a[1..].iter().map(|x| self.arg_words(x)).collect();
                            format!("{}: {}", capital(&spaced(k.trim_start_matches('b'))), rest.join(", "))
                        }
                        _ => format!("Effect: {}", spaced(cmd)),
                    }
                } else {
                    let rest: Vec<String> = a.iter().map(|x| self.arg_words(x)).filter(|s| !s.is_empty()).collect();
                    if rest.is_empty() { format!("Effect: {}", spaced(cmd)) } else { format!("Effect: {} ({})", spaced(cmd), rest.join(", ")) }
                };
                self.push(w);
            }
        }
    }

    /// An argument in words, whatever it is (for the lines of things not read)
    fn arg_words(&self, e: &Expr) -> String {
        match e {
            Expr::Num(n) => n.to_string(),
            Expr::Str(s) => s.clone(),
            Expr::Id(k) => constant_words(k),
            other => expr_words(other, self.names),
        }
    }

    /// A nested script (`autobonus "{ ... }"`, `bonus_script "{ ... }"`) in words, joined with "; "
    fn nested(&self, script: &str) -> String {
        let mut r = Reader::new(self.names);
        r.depth = self.depth + 1;
        if r.depth < 4 {
            r.script(script);
        }
        r.out.join("; ")
    }
}

fn and_atoms(c: &Expr, out: &mut Vec<Expr>) {
    match c {
        Expr::Bin("&&", l, r) => {
            and_atoms(l, out);
            and_atoms(r, out);
        }
        c => {
            if !out.contains(c) {
                out.push(c.clone())
            }
        }
    }
}

/// One condition's bounds on a quantity: (the quantity, at least, at most)
fn bound_of(c: &Expr) -> Option<(Expr, Option<i64>, Option<i64>)> {
    let Expr::Bin(op, l, r) = c else { return None };
    let (l, r, op) = match (&**l, &**r) {
        (Expr::Num(_), x) if !matches!(x, Expr::Num(_)) => (&**r, &**l, flip(op)),
        _ => (&**l, &**r, *op),
    };
    let Expr::Num(v) = r else { return None };
    quantity(l)?;
    let v = *v;
    Some(match op {
        ">=" => (l.clone(), Some(v), None),
        ">" => (l.clone(), Some(v + 1), None),
        "<=" => (l.clone(), None, Some(v)),
        "<" => (l.clone(), None, Some(v - 1)),
        "==" => (l.clone(), Some(v), Some(v)),
        _ => return None,
    })
}

/// The conditions of a line, simpler: bounds on one quantity merged ("refine +7 or higher, refine +9 or higher" →
/// "refine +9 or higher"; with "below +12" → "refine +9 to +11"), a third job and its job one condition
fn merge_conditions(atoms: Vec<Expr>) -> Vec<Expr> {
    let mut out: Vec<Expr> = Vec::new();
    let mut bounds: Vec<(Expr, Option<i64>, Option<i64>, usize)> = Vec::new();
    for a in atoms {
        if let Some((q, lo, hi)) = bound_of(&a) {
            if let Some(b) = bounds.iter_mut().find(|b| b.0 == q) {
                b.1 = match (b.1, lo) {
                    (Some(x), Some(y)) => Some(x.max(y)),
                    (x, y) => x.or(y),
                };
                b.2 = match (b.2, hi) {
                    (Some(x), Some(y)) => Some(x.min(y)),
                    (x, y) => x.or(y),
                };
                continue;
            }
            bounds.push((q, lo, hi, out.len()));
            out.push(Expr::Num(1));
            continue;
        }
        out.push(a);
    }
    for (q, lo, hi, at) in bounds {
        out[at] = match (lo, hi) {
            (Some(l), Some(h)) if l == h => Expr::Bin("==", Box::new(q), Box::new(Expr::Num(l))),
            (Some(l), Some(h)) => Expr::Call("__between".into(), vec![q, Expr::Num(l), Expr::Num(h)]),
            (Some(l), None) => Expr::Bin(">=", Box::new(q), Box::new(Expr::Num(l))),
            (None, Some(h)) => Expr::Bin("<", Box::new(q), Box::new(Expr::Num(h + 1))),
            (None, None) => Expr::Num(1),
        };
    }
    // eaclass()&EAJL_THIRD with BaseJob == Job_X: "as a third-job X"
    let third = Expr::Bin("&", Box::new(Expr::Call("eaclass".into(), Vec::new())), Box::new(Expr::Id("EAJL_THIRD".into())));
    if let Some(t) = out.iter().position(|a| *a == third)
        && let Some(j) = out.iter().position(|a| matches!(a, Expr::Bin("==", l, r) if matches!(&**l, Expr::Id(k) if k == "BaseJob") && matches!(&**r, Expr::Id(_))))
        && let Expr::Bin(_, _, r) = out[j].clone()
    {
        out[j] = Expr::Call("__thirdjob".into(), vec![*r]);
        out.remove(t);
    }
    out.retain(|a| *a != Expr::Num(1));
    out
}

fn has_tern(e: &Expr) -> bool {
    match e {
        Expr::Tern(..) => true,
        Expr::Un(_, x) => has_tern(x),
        Expr::Bin(_, l, r) => has_tern(l) || has_tern(r),
        _ => false,
    }
}

/// `k * (c ? a : b)` → `c ? k*a : k*b` (and `/ k`, `(c ? a : b) * k`)
fn distribute(e: &Expr) -> Expr {
    match e {
        Expr::Bin(op @ ("*" | "/"), l, r) => {
            let (l, r) = (distribute(l), distribute(r));
            match (&l, &r) {
                (Expr::Tern(c, a, b), k) if !has_tern(k) => Expr::Tern(
                    c.clone(),
                    Box::new(distribute(&Expr::Bin(op, a.clone(), Box::new(k.clone())))),
                    Box::new(distribute(&Expr::Bin(op, b.clone(), Box::new(k.clone())))),
                ),
                (k, Expr::Tern(c, a, b)) if *op == "*" && !has_tern(k) => Expr::Tern(
                    c.clone(),
                    Box::new(distribute(&Expr::Bin(op, Box::new(k.clone()), a.clone()))),
                    Box::new(distribute(&Expr::Bin(op, Box::new(k.clone()), b.clone()))),
                ),
                _ => Expr::Bin(op, Box::new(l), Box::new(r)),
            }
        }
        Expr::Bin(op, l, r) => Expr::Bin(op, Box::new(distribute(l)), Box::new(distribute(r))),
        Expr::Un(op, x) => match distribute(x) {
            Expr::Tern(c, a, b) if *op == "-" => Expr::Tern(c, Box::new(Expr::Un("-", a)), Box::new(Expr::Un("-", b))),
            x => Expr::Un(op, Box::new(x)),
        },
        Expr::Tern(c, a, b) => Expr::Tern(c.clone(), Box::new(distribute(a)), Box::new(distribute(b))),
        other => other.clone(),
    }
}

/// The additive parts of a sum, with their signs
fn sum_parts(e: &Expr, sign: bool, out: &mut Vec<(bool, Expr)>) {
    match e {
        Expr::Bin("+", l, r) => {
            sum_parts(l, sign, out);
            sum_parts(r, sign, out);
        }
        Expr::Bin("-", l, r) => {
            sum_parts(l, sign, out);
            sum_parts(r, !sign, out);
        }
        other => out.push((sign, other.clone())),
    }
}

/// A value with ternaries as (conditions, value) pairs that add up to it: `3 + (c ? 4 : 0)` → ([], 3), ([c], 4)
fn split_value(e: &Expr) -> Vec<(Vec<Expr>, Expr)> {
    let e = distribute(&fold(e));
    let mut parts = Vec::new();
    sum_parts(&e, true, &mut parts);
    let mut base: Option<Expr> = None;
    let mut out = Vec::new();
    let signed = |s: bool, x: Expr| if s { x } else { fold(&Expr::Un("-", Box::new(x))) };
    for (s, p) in parts {
        match p {
            Expr::Tern(c, a, b) => {
                for (cond, side) in [((*c).clone(), *a), (negate(&c), *b)] {
                    if fold(&side) == Expr::Num(0) {
                        continue;
                    }
                    for (mut cs, v) in split_value(&signed(s, side)) {
                        cs.insert(0, cond.clone());
                        out.push((cs, v));
                    }
                }
            }
            p => {
                let p = signed(s, p);
                base = Some(match base {
                    None => p,
                    Some(b) => fold(&Expr::Bin("+", Box::new(b), Box::new(p))),
                });
            }
        }
    }
    if let Some(b) = base
        && (fold(&b) != Expr::Num(0) || out.is_empty())
    {
        out.insert(0, (Vec::new(), b));
    }
    out
}

/// A script's own words for a statement it cannot read: "setmadogear 1" → "Effect: set mado gear (1)"
fn raw_words(t: &str) -> String {
    let (cmd, rest) = t.split_once(' ').unwrap_or((t, ""));
    let rest = rest.trim();
    if rest.is_empty() { format!("Effect: {}", spaced(cmd)) } else { format!("Effect: {} ({rest})", spaced(cmd)) }
}

enum Words {
    Lines(Vec<String>),
    Silent,
    Unknown,
}

// ---------------------------------------------------------------------------------------------------------------
// Constant folding and truth

fn fold(e: &Expr) -> Expr {
    match e {
        Expr::Id(k) if k.starts_with("ENCHANTGRADE_") => match &k["ENCHANTGRADE_".len()..] {
            "NONE" => Expr::Num(0),
            "D" => Expr::Num(1),
            "C" => Expr::Num(2),
            "B" => Expr::Num(3),
            "A" => Expr::Num(4),
            _ => e.clone(),
        },
        Expr::Un(op, x) => match (op, fold(x)) {
            (&"-", Expr::Num(n)) => Expr::Num(-n),
            (&"!", Expr::Num(n)) => Expr::Num((n == 0) as i64),
            (&"~", Expr::Num(n)) => Expr::Num(!n),
            (_, x) => Expr::Un(op, Box::new(x)),
        },
        Expr::Bin(op, l, r) => {
            let (l, r) = (fold(l), fold(r));
            if let (Expr::Num(a), Expr::Num(b)) = (&l, &r) {
                let (a, b) = (*a, *b);
                let v = match *op {
                    "+" => Some(a.saturating_add(b)),
                    "-" => Some(a.saturating_sub(b)),
                    "*" => Some(a.saturating_mul(b)),
                    "/" if b != 0 => Some(a / b),
                    "%" if b != 0 => Some(a % b),
                    "==" => Some((a == b) as i64),
                    "!=" => Some((a != b) as i64),
                    "<" => Some((a < b) as i64),
                    "<=" => Some((a <= b) as i64),
                    ">" => Some((a > b) as i64),
                    ">=" => Some((a >= b) as i64),
                    "&&" => Some((a != 0 && b != 0) as i64),
                    "||" => Some((a != 0 || b != 0) as i64),
                    "&" => Some(a & b),
                    "|" => Some(a | b),
                    "^" => Some(a ^ b),
                    "<<" if (0..63).contains(&b) => Some(a << b),
                    ">>" if (0..63).contains(&b) => Some(a >> b),
                    _ => None,
                };
                if let Some(v) = v {
                    return Expr::Num(v);
                }
            }
            // x && true, x || false
            match (*op, &l, &r) {
                ("&&", Expr::Num(0), _) | ("&&", _, Expr::Num(0)) => return Expr::Num(0),
                ("&&", Expr::Num(_), x) | ("&&", x, Expr::Num(_)) => return x.clone(),
                ("||", Expr::Num(n), _) | ("||", _, Expr::Num(n)) if *n != 0 => return Expr::Num(1),
                ("||", Expr::Num(0), x) | ("||", x, Expr::Num(0)) => return x.clone(),
                ("*", Expr::Num(1), x) | ("*", x, Expr::Num(1)) | ("+", Expr::Num(0), x) | ("+", x, Expr::Num(0)) => {
                    return x.clone();
                }
                ("-", x, Expr::Num(0)) | ("/", x, Expr::Num(1)) => return x.clone(),
                _ => {}
            }
            Expr::Bin(op, Box::new(l), Box::new(r))
        }
        Expr::Tern(c, a, b) => {
            let c = fold(c);
            match (truth(&c), c) {
                (Some(t), _) => fold(if t { a } else { b }),
                (None, c) => {
                    let (a, b) = (fold(a), fold(b));
                    if a == b { a } else { Expr::Tern(Box::new(c), Box::new(a), Box::new(b)) }
                }
            }
        }
        Expr::Call(f, a) => {
            let a: Vec<Expr> = a.iter().map(fold).collect();
            match (f.as_str(), a.as_slice()) {
                ("min", [Expr::Num(x), Expr::Num(y)]) => Expr::Num(*x.min(y)),
                ("max", [Expr::Num(x), Expr::Num(y)]) => Expr::Num(*x.max(y)),
                ("cap_value", [Expr::Num(x), Expr::Num(lo), Expr::Num(hi)]) => Expr::Num((*x).clamp(*lo, (*hi).max(*lo))),
                _ => Expr::Call(f.clone(), a),
            }
        }
        _ => e.clone(),
    }
}

fn truth(e: &Expr) -> Option<bool> {
    let e = fold(e);
    if let Expr::Num(n) = e {
        return Some(n != 0);
    }
    // `4 + (x >= 9)` (rAthena reads `4 + (x >= 9) ? 2 : 0` so): never 0
    match bounds(&e) {
        Some((lo, hi)) if lo > 0 || hi < 0 => Some(true),
        _ => None,
    }
}

/// The least and most an expression can be, when known (a comparison is 0 or 1)
fn bounds(e: &Expr) -> Option<(i64, i64)> {
    match e {
        Expr::Num(n) => Some((*n, *n)),
        Expr::Bin("==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||", _, _) | Expr::Un("!", _) => Some((0, 1)),
        Expr::Bin("+", l, r) => {
            let (a, b) = (bounds(l)?, bounds(r)?);
            Some((a.0 + b.0, a.1 + b.1))
        }
        Expr::Bin("-", l, r) => {
            let (a, b) = (bounds(l)?, bounds(r)?);
            Some((a.0 - b.1, a.1 - b.0))
        }
        _ => None,
    }
}

fn negate(e: &Expr) -> Expr {
    match e {
        Expr::Un("!", x) => (**x).clone(),
        Expr::Bin(op, l, r) => {
            let flip = match *op {
                "==" => Some("!="),
                "!=" => Some("=="),
                "<" => Some(">="),
                ">=" => Some("<"),
                ">" => Some("<="),
                "<=" => Some(">"),
                _ => None,
            };
            if let Some(f) = flip {
                return Expr::Bin(f, l.clone(), r.clone());
            }
            match *op {
                "&&" => Expr::Bin("||", Box::new(negate(l)), Box::new(negate(r))),
                "||" => Expr::Bin("&&", Box::new(negate(l)), Box::new(negate(r))),
                _ => Expr::Un("!", Box::new(e.clone())),
            }
        }
        Expr::Num(n) => Expr::Num((*n == 0) as i64),
        _ => Expr::Un("!", Box::new(e.clone())),
    }
}

/// The expression as the script wrote it (for the leftovers' list)
fn expr_src(e: &Expr) -> String {
    match e {
        Expr::Num(n) => n.to_string(),
        Expr::Str(s) => format!("\"{s}\""),
        Expr::Id(k) => k.clone(),
        Expr::Call(f, a) => format!("{f}({})", a.iter().map(expr_src).collect::<Vec<_>>().join(",")),
        Expr::Index(a, i) => format!("{a}[{}]", expr_src(i)),
        Expr::Un(o, x) => format!("{o}{}", expr_src(x)),
        Expr::Bin(o, l, r) => format!("({}{o}{})", expr_src(l), expr_src(r)),
        Expr::Tern(c, a, b) => format!("({}?{}:{})", expr_src(c), expr_src(a), expr_src(b)),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// What varies: refine, levels, stats, skill levels, enchant grade

/// A quantity a value or a condition depends on
#[derive(Debug, Clone, PartialEq)]
enum Q {
    /// This item's refine (`getrefine()`)
    Refine,
    /// A worn piece's refine (`getequiprefinerycnt(EQI_..)`)
    PieceRefine(String),
    BaseLevel,
    JobLevel,
    /// readparam(bStr): base STR
    Param(String),
    SkillLv(String),
    /// getenchantgrade(), or a piece's
    Grade(Option<String>),
    /// Several of the above added
    Sum(Vec<Q>),
}

fn quantity(e: &Expr) -> Option<Q> {
    match e {
        Expr::Call(f, a) => match f.as_str() {
            "getrefine" => Some(Q::Refine),
            "getequiprefinerycnt" => match a.first() {
                Some(Expr::Id(k)) => Some(Q::PieceRefine(k.clone())),
                Some(Expr::Num(n)) => Some(Q::PieceRefine(n.to_string())),
                _ => None,
            },
            "readparam" => match a.first() {
                Some(Expr::Id(k)) => Some(Q::Param(k.clone())),
                _ => None,
            },
            "getskilllv" => match a.first() {
                Some(Expr::Str(s)) => Some(Q::SkillLv(s.clone())),
                Some(Expr::Id(k)) => Some(Q::SkillLv(k.clone())),
                Some(Expr::Num(n)) => Some(Q::SkillLv(n.to_string())),
                _ => None,
            },
            "getenchantgrade" => Some(Q::Grade(match a.first() {
                Some(Expr::Id(k)) => Some(k.clone()),
                _ => None,
            })),
            _ => None,
        },
        Expr::Id(k) => match k.as_str() {
            "BaseLevel" => Some(Q::BaseLevel),
            "JobLevel" => Some(Q::JobLevel),
            "bStr" | "bAgi" | "bVit" | "bInt" | "bDex" | "bLuk" => Some(Q::Param(k.clone())),
            _ => None,
        },
        Expr::Bin("+", l, r) => {
            let (l, r) = (quantity(l)?, quantity(r)?);
            let mut v = Vec::new();
            for q in [l, r] {
                match q {
                    Q::Sum(s) => v.extend(s),
                    q => v.push(q),
                }
            }
            Some(Q::Sum(v))
        }
        _ => None,
    }
}

fn piece(eqi: &str) -> String {
    match eqi {
        "EQI_HAND_R" => "weapon",
        "EQI_HAND_L" => "shield",
        "EQI_ARMOR" => "armor",
        "EQI_GARMENT" => "garment",
        "EQI_SHOES" => "shoes",
        "EQI_HEAD_TOP" => "upper headgear",
        "EQI_HEAD_MID" => "middle headgear",
        "EQI_HEAD_LOW" => "lower headgear",
        "EQI_ACC_L" => "left accessory",
        "EQI_ACC_R" => "right accessory",
        "EQI_SHADOW_WEAPON" => "shadow weapon",
        "EQI_SHADOW_SHIELD" => "shadow shield",
        "EQI_SHADOW_ARMOR" => "shadow armor",
        "EQI_SHADOW_SHOES" => "shadow shoes",
        "EQI_SHADOW_ACC_R" => "shadow right accessory",
        "EQI_SHADOW_ACC_L" => "shadow left accessory",
        "EQI_COSTUME_GARMENT" => "costume garment",
        "EQI_AMMO" => "ammunition",
        "EQI_COMPOUND_ON" => "item this card is in",
        other => return words(other.strip_prefix("EQI_").unwrap_or(other)).to_lowercase(),
    }
    .to_string()
}

fn and_list(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

fn param_name(k: &str) -> String {
    match k {
        "bStr" => "STR",
        "bAgi" => "AGI",
        "bVit" => "VIT",
        "bInt" => "INT",
        "bDex" => "DEX",
        "bLuk" => "LUK",
        "bPow" => "POW",
        "bSta" => "STA",
        "bWis" => "WIS",
        "bSpl" => "SPL",
        "bCon" => "CON",
        "bCrt" => "CRT",
        "bBaseLevel" => "base level",
        "bJobLevel" => "job level",
        other => return words(other.trim_start_matches('b')),
    }
    .to_string()
}

impl Q {
    /// (one, many): "refine" / "refines", "base level" / "base levels"
    fn unit(&self, n: &dyn Names) -> (String, String) {
        match self {
            Q::Refine => ("refine".into(), "refines".into()),
            Q::PieceRefine(p) => (format!("refine of the {}", piece(p)), format!("refines of the {}", piece(p))),
            Q::BaseLevel => ("base level".into(), "base levels".into()),
            Q::JobLevel => ("job level".into(), "job levels".into()),
            Q::Param(p) => (format!("base {}", param_name(p)), format!("base {}", param_name(p))),
            Q::SkillLv(s) => (format!("level of {}", skill_name(s, n)), format!("levels of {}", skill_name(s, n))),
            Q::Grade(None) => ("enchant grade".into(), "enchant grades".into()),
            Q::Grade(Some(p)) => (format!("enchant grade of the {}", piece(p)), format!("enchant grades of the {}", piece(p))),
            Q::Sum(v) => {
                if v.iter().all(|q| matches!(q, Q::PieceRefine(_) | Q::Refine)) {
                    let p: Vec<String> = v
                        .iter()
                        .map(|q| match q {
                            Q::PieceRefine(p) => piece(p),
                            _ => "this item".into(),
                        })
                        .collect();
                    let p = and_list(&p);
                    (format!("refine of the {p} combined"), format!("refines of the {p} combined"))
                } else if v.iter().all(|q| matches!(q, Q::Param(_))) {
                    let p: Vec<String> = v.iter().map(|q| if let Q::Param(p) = q { param_name(p) } else { String::new() }).collect();
                    let p = format!("base {} combined", and_list(&p));
                    (p.clone(), p)
                } else {
                    let p: Vec<String> = v.iter().map(|q| q.unit(n).0).collect();
                    let p = format!("{} combined", and_list(&p));
                    (p.clone(), p)
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Values: n, k per X, c + k per d X, capped

/// k × floor((X - off) / d), the floor's count at most `cap` (a `min()`)
#[derive(Debug, Clone, PartialEq)]
struct Term {
    k: i64,
    q: Q,
    d: i64,
    off: i64,
    cap: Option<i64>,
}

fn term(q: Q) -> Term {
    Term { k: 1, q, d: 1, off: 0, cap: None }
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Lin {
    c: i64,
    terms: Vec<Term>,
}

fn linear(e: &Expr) -> Option<Lin> {
    if let Some(q) = quantity(e) {
        // a sum of quantities stays separate terms (each scaled alike later)
        if let Q::Sum(v) = q {
            return Some(Lin { c: 0, terms: v.into_iter().map(term).collect() });
        }
        return Some(Lin { c: 0, terms: vec![term(q)] });
    }
    match e {
        Expr::Num(n) => Some(Lin { c: *n, terms: Vec::new() }),
        Expr::Un("-", x) => Some(scale(linear(x)?, -1)),
        Expr::Bin("+", l, r) => {
            let (mut a, b) = (linear(l)?, linear(r)?);
            a.c += b.c;
            a.terms.extend(b.terms);
            Some(a)
        }
        Expr::Bin("-", l, r) => {
            let (mut a, b) = (linear(l)?, scale(linear(r)?, -1));
            a.c += b.c;
            a.terms.extend(b.terms);
            Some(a)
        }
        Expr::Bin("*", l, r) => match (linear(l)?, linear(r)?) {
            (a, b) if b.terms.is_empty() => Some(scale(a, b.c)),
            (a, b) if a.terms.is_empty() => Some(scale(b, a.c)),
            _ => None,
        },
        Expr::Bin("/", l, r) => {
            let (a, b) = (linear(l)?, linear(r)?);
            if !b.terms.is_empty() || b.c <= 0 {
                return None;
            }
            let d = b.c;
            if a.terms.is_empty() {
                return Some(Lin { c: a.c / d, terms: Vec::new() });
            }
            // -X / d: the sign out
            if a.terms.iter().all(|t| t.k < 0) && a.c <= 0 {
                return Some(scale(linear(&Expr::Bin("/", Box::new(Expr::Un("-", l.clone())), r.clone()))?, -1));
            }
            // (X - off) / d: every term a plain quantity (k 1, d 1): one term of their sum
            if a.terms.iter().all(|t| t.k == 1 && t.d == 1 && t.off == 0) {
                let q = if a.terms.len() == 1 { a.terms[0].q.clone() } else { Q::Sum(a.terms.iter().map(|t| t.q.clone()).collect()) };
                let cap = a.terms[0].cap.filter(|_| a.terms.len() == 1).map(|c| (c + a.c) / d);
                return Some(Lin { c: 0, terms: vec![Term { k: 1, q, d, off: -a.c, cap }] });
            }
            // (X / d1) / d2
            if a.c == 0 && a.terms.len() == 1 && a.terms[0].k == 1 {
                let t = &a.terms[0];
                return Some(Lin { c: 0, terms: vec![Term { k: 1, q: t.q.clone(), d: t.d * d, off: t.off, cap: t.cap.map(|c| c / d) }] });
            }
            // (k X) / d ≈ k per d X
            if a.c == 0 && a.terms.len() == 1 && a.terms[0].d == 1 && a.terms[0].k > 0 {
                let t = &a.terms[0];
                let g = gcd(t.k, d);
                return Some(Lin { c: 0, terms: vec![Term { k: t.k / g, q: t.q.clone(), d: d / g, off: t.off, cap: t.cap.map(|c| c / (d / g)) }] });
            }
            None
        }
        // min(x, C): the count capped
        Expr::Call(f, args) if f == "min" && args.len() == 2 => {
            let (x, c) = match (&args[0], &args[1]) {
                (Expr::Num(c), x) | (x, Expr::Num(c)) => (x, *c),
                _ => return None,
            };
            let mut l = linear(x)?;
            if l.terms.len() != 1 || l.terms[0].k <= 0 {
                return None;
            }
            let t = &mut l.terms[0];
            let n = (c - l.c).div_euclid(t.k);
            t.cap = Some(t.cap.map_or(n, |m| m.min(n)));
            Some(l)
        }
        _ => None,
    }
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs().max(1) } else { gcd(b, a % b) }
}

fn scale(mut l: Lin, k: i64) -> Lin {
    l.c *= k;
    for t in &mut l.terms {
        t.k *= k;
    }
    l
}

/// A number /`div` in words: 5, 2.5, 0.25
fn num(n: i64, div: i64) -> String {
    if div <= 1 || n % div == 0 {
        return (n / div.max(1)).to_string();
    }
    let v = n as f64 / div as f64;
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Several terms of one step on one kind of quantity (k per refine of A, k per refine of B): one term of their sum
fn merge_terms(l: &Lin) -> Lin {
    let mut out = Lin { c: l.c, terms: Vec::new() };
    if l.terms.len() > 1 && l.terms.iter().all(|t| t.k == l.terms[0].k && t.d == 1 && t.off == 0 && t.cap.is_none()) {
        let mut v = Vec::new();
        for t in &l.terms {
            match &t.q {
                Q::Sum(s) => v.extend(s.clone()),
                q => v.push(q.clone()),
            }
        }
        out.terms.push(Term { k: l.terms[0].k, q: Q::Sum(v), d: 1, off: 0, cap: None });
        return out;
    }
    out.terms = l.terms.clone();
    out
}

/// "per refine", "per 2 refines", "per refine above +4"
fn per(t: &Term, n: &dyn Names) -> String {
    let (one, many) = t.q.unit(n);
    let above = if t.off > 0 {
        match t.q {
            Q::Refine | Q::PieceRefine(_) => format!(" above +{}", t.off),
            _ => format!(" above {}", t.off),
        }
    } else {
        String::new()
    };
    if t.d == 1 { format!("per {one}{above}") } else { format!("per {} {many}{above}", t.d) }
}

/// A value with its sign, for a stat line: "+5", "-3%", "+2 per refine", "+3, +1 per refine", "+1 per 10 base STR"
fn signed(e: &Expr, unit: &str, div: i64, n: &dyn Names) -> String {
    let e = fold(e);
    let sgn = |v: i64| if v < 0 { format!("-{}{unit}", num(-v, div)) } else { format!("+{}{unit}", num(v, div)) };
    if let Expr::Num(v) = e {
        return sgn(v);
    }
    if let Some(l) = linear(&e) {
        let l = merge_terms(&l);
        let mut parts = Vec::new();
        if l.c != 0 {
            parts.push(sgn(l.c));
        }
        for t in &l.terms {
            let cap = t.cap.map(|c| format!(" (at most {})", sgn(t.k * c))).unwrap_or_default();
            parts.push(format!("{} {}{cap}", sgn(t.k), per(t, n)));
        }
        if !parts.is_empty() {
            return parts.join(", ");
        }
    }
    match &e {
        Expr::Tern(c, a, b) => format!("{} ({}: {})", signed(b, unit, div, n), cond_words(c, n).to_lowercase(), signed(a, unit, div, n)),
        Expr::Call(f, a) if (f == "min" || f == "max") && a.len() == 2 => {
            let (x, cap) = match (&a[0], &a[1]) {
                (Expr::Num(c), x) | (x, Expr::Num(c)) => (x, *c),
                _ => return format!("+({})", expr_words(&e, n)),
            };
            let word = if f == "min" { "at most" } else { "at least" };
            format!("{} ({word} {})", signed(x, unit, div, n), sgn(cap).trim_start_matches('+'))
        }
        _ => format!("+({}){unit}", expr_words(&e, n)),
    }
}

/// A value without its sign, and whether it is negative: (false, "10%"), (false, "2% per refine"), (true, "5%")
fn amount(e: &Expr, unit: &str, div: i64, n: &dyn Names) -> (bool, String) {
    let e = fold(e);
    if let Expr::Num(v) = e {
        return (v < 0, format!("{}{unit}", num(v.abs(), div)));
    }
    if let Some(l) = linear(&e) {
        let l = merge_terms(&l);
        let neg = if l.c != 0 { l.c < 0 } else { l.terms.first().is_some_and(|t| t.k < 0) };
        let f = if neg { -1 } else { 1 };
        let mut parts = Vec::new();
        if l.c != 0 {
            parts.push(format!("{}{unit}", num(l.c * f, div)));
        }
        for (i, t) in l.terms.iter().enumerate() {
            let k = t.k * f;
            let joiner = if i == 0 && l.c == 0 { "" } else if k < 0 { "minus " } else { "plus " };
            let cap = t.cap.map(|c| format!(" (at most {}{unit})", num((k * c).abs(), div))).unwrap_or_default();
            parts.push(format!("{joiner}{}{unit} {}{cap}", num(k.abs(), div), per(t, n)));
        }
        if !parts.is_empty() {
            return (neg, parts.join(", "));
        }
    }
    (false, signed(&e, unit, div, n).trim_start_matches('+').to_string())
}

// ---------------------------------------------------------------------------------------------------------------
// Conditions

fn cond_words(c: &Expr, n: &dyn Names) -> String {
    capital(&cond_inner(c, n))
}

fn capital(w: &str) -> String {
    let w = w.to_string();
    let mut ch = w.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
        None => String::new(),
    }
}

fn grade_name(e: &Expr) -> Option<String> {
    Some(match e {
        Expr::Id(k) => k.strip_prefix("ENCHANTGRADE_")?.to_string(),
        Expr::Num(1) => "D".into(),
        Expr::Num(2) => "C".into(),
        Expr::Num(3) => "B".into(),
        Expr::Num(4) => "A".into(),
        _ => return None,
    })
}

fn article(w: &str) -> &'static str {
    if w.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c)) { "an" } else { "a" }
}

fn cond_inner(c: &Expr, n: &dyn Names) -> String {
    // `if (.@r)`, `if (getskilllv("X"))`: more than nothing
    if quantity(c).is_some() {
        return cond_inner(&Expr::Bin(">", Box::new(c.clone()), Box::new(Expr::Num(0))), n);
    }
    match c {
        Expr::Bin("&&", l, r) => format!("{}, {}", cond_inner(l, n), cond_inner(r, n)),
        Expr::Bin("||", l, r) => format!("{} or {}", cond_inner(l, n), cond_inner(r, n)),
        Expr::Un("!", x) => match &**x {
            Expr::Bin("&", _, _) | Expr::Call(..) | Expr::Id(_) => {
                let w = cond_inner(x, n);
                if let Some(rest) = w.strip_prefix("as ") {
                    format!("not as {rest}")
                } else if let Some(rest) = w.strip_prefix("with ") {
                    format!("without {rest}")
                } else {
                    format!("unless {w}")
                }
            }
            x => format!("unless {}", cond_inner(x, n)),
        },
        Expr::Bin(op @ ("==" | "!=" | "<" | "<=" | ">" | ">="), l, r) => {
            // the quantity on the left
            let (l, r, op) = match (&**l, &**r) {
                (Expr::Num(_), x) if !matches!(x, Expr::Num(_)) => (&**r, &**l, flip(op)),
                _ => (&**l, &**r, *op),
            };
            compare_words(l, op, r, n).unwrap_or_else(|| format!("if {}", expr_words(c, n)))
        }
        Expr::Bin("&", l, r) => {
            if let (Expr::Call(f, _), Expr::Id(k)) = (&**l, &**r)
                && f == "eaclass"
            {
                return eaj_words(k);
            }
            if let (Expr::Id(b), Expr::Id(k)) = (&**l, &**r)
                && matches!(b.as_str(), "Class" | "BaseJob" | "BaseClass")
            {
                return eaj_words(k);
            }
            format!("if {}", expr_words(c, n))
        }
        Expr::Call(f, a) => match f.as_str() {
            "__thirdjob" => {
                let j = match a.first() {
                    Some(Expr::Id(j)) => job_name(j),
                    _ => String::new(),
                };
                format!("as {} {j} (third job)", article(&j))
            }
            "__between" => match (a.first(), a.get(1), a.get(2)) {
                (Some(q), Some(Expr::Num(lo)), Some(Expr::Num(hi))) => match quantity(q) {
                    Some(Q::Refine) => format!("refine +{lo} to +{hi}"),
                    Some(Q::PieceRefine(p)) => format!("{} refine +{lo} to +{hi}", piece(&p)),
                    Some(Q::Grade(p)) => {
                        let g = |v: i64| grade_name(&Expr::Num(v)).unwrap_or_else(|| v.to_string());
                        let what = p.map(|p| format!("{} enchant grade", piece(&p))).unwrap_or_else(|| "enchant grade".into());
                        format!("{what} {} to {}", g(*lo), g(*hi))
                    }
                    Some(q) => format!("{} {lo} to {hi}", q.unit(n).0),
                    None => format!("{} {lo} to {hi}", expr_words(q, n)),
                },
                _ => "under a condition".into(),
            },
            "isequipped" | "isequippedcnt" => {
                let items: Vec<String> = a.iter().map(|x| item_name(x, n)).collect();
                format!("with {} worn", and_list(&items))
            }
            "vip_status" => "with VIP status".into(),
            "getskilllv" => format!("with {} learned", a.first().map(|x| skill_of(x, n)).unwrap_or_default()),
            "checkmount" | "ismounting" => "while riding".into(),
            "checkfalcon" => "with a falcon".into(),
            "checkcart" => "with a cart".into(),
            "checkmadogear" => "on a Magic Gear".into(),
            "checkriding" => "while riding".into(),
            "getmapflag" => "on some maps".into(),
            "rand" => "sometimes".into(),
            _ => format!("if {}", expr_words(c, n)),
        },
        Expr::Id(k) if k == "Upper" => "as a transcendent or baby class".into(),
        Expr::Tern(..) | Expr::Num(_) | Expr::Id(_) | Expr::Str(_) | Expr::Index(..) | Expr::Un(..) | Expr::Bin(..) => {
            format!("if {}", expr_words(c, n))
        }
    }
}

fn flip(op: &str) -> &'static str {
    match op {
        "<" => ">",
        ">" => "<",
        "<=" => ">=",
        ">=" => "<=",
        "==" => "==",
        _ => "!=",
    }
}

fn eaj_words(k: &str) -> String {
    match k {
        "EAJL_THIRD" => "as a third job".into(),
        "EAJL_UPPER" => "as a transcendent class".into(),
        "EAJL_BABY" => "as a baby class".into(),
        "EAJL_2" => "as a second job".into(),
        "EAJL_2_1" => "as a first branch second job".into(),
        "EAJL_2_2" => "as a second branch second job".into(),
        "EAJL_FOURTH" => "as a fourth job".into(),
        other => match other.strip_prefix("EAJ_") {
            Some(job) => {
                let j = job_name(job);
                format!("as {} {j}", article(&j))
            }
            None => format!("as {}", words(other.strip_prefix("EAJL_").unwrap_or(other)).to_lowercase()),
        },
    }
}

/// "Refine +7 or higher", "Base Level below 100", "With Two-Hand Quicken Lv 10", "As a Knight"
fn compare_words(l: &Expr, op: &str, r: &Expr, n: &dyn Names) -> Option<String> {
    // a job: BaseJob == Job_Knight
    if let Expr::Id(k) = l
        && matches!(k.as_str(), "BaseJob" | "Class" | "BaseClass" | "Job")
    {
        let job = match r {
            Expr::Id(j) => job_name(j),
            Expr::Num(v) => format!("job {v}"),
            _ => return None,
        };
        let job = if k == "BaseClass" { format!("{job} class") } else { job };
        let a = article(&job);
        return Some(match op {
            "==" => format!("as {a} {job}"),
            "!=" => format!("not as {a} {job}"),
            _ => return None,
        });
    }
    // (eaclass()&EAJ_BASEMASK) == EAJ_KNIGHT
    if let (Expr::Bin("&", x, _), Expr::Id(j)) = (l, r)
        && matches!(&**x, Expr::Call(f, _) if f == "eaclass")
    {
        let w = eaj_words(j);
        return Some(if op == "==" { w } else { w.replacen("as ", "not as ", 1) });
    }
    if let Expr::Call(f, _) = l
        && f == "getitempos"
        && let Expr::Id(p) = r
    {
        let slot = piece(&p.replace("EQP_", "EQI_"));
        return Some(if op == "==" { format!("worn as the {slot}") } else { format!("not worn as the {slot}") });
    }
    if let Expr::Call(f, a) = l
        && f == "strcharinfo"
        && matches!(a.first(), Some(Expr::Num(3)))
        && let Expr::Str(m) = r
    {
        return Some(if op == "==" { format!("on the map {m}") } else { format!("off the map {m}") });
    }
    if let Expr::Id(k) = l
        && k == "Upper"
    {
        let v = if let Expr::Num(v) = r { *v } else { return None };
        let what = match v {
            0 => "a normal class",
            1 => "a transcendent class",
            2 => "a baby class",
            _ => return None,
        };
        return Some(if op == "==" { format!("as {what}") } else { format!("not as {what}") });
    }
    if let Expr::Call(f, a) = l
        && f == "getequipid"
        && let Expr::Num(id) = r
    {
        let slot = match a.first() {
            Some(Expr::Id(e)) => piece(e),
            _ => "piece".into(),
        };
        let name = n.item(&id.to_string()).unwrap_or_else(|| format!("item {id}"));
        return Some(if op == "==" { format!("with {name} as the {slot}") } else { format!("without {name} as the {slot}") });
    }
    if let Expr::Call(f, a) = l
        && f == "getiteminfo"
        && let Some(Expr::Id(field)) = a.get(1)
        && matches!(field.as_str(), "ITEMINFO_SUBTYPE" | "ITEMINFO_VIEW" | "11")
        && let Expr::Id(w) = r
    {
        let wt = weapon_type(w);
        return Some(if op == "==" { format!("with {} {wt}", article(&wt)) } else { format!("without {} {wt}", article(&wt)) });
    }
    if let Expr::Call(f, _) = l
        && f == "getequipweaponlv"
        && let Expr::Num(v) = r
    {
        return Some(format!("with a weapon of level {}", range_words(op, *v)?));
    }
    // getenchantgrade() >= ENCHANTGRADE_C
    if let Some(Q::Grade(p)) = quantity(l)
        && let Some(g) = grade_name(r)
    {
        let what = match p {
            Some(p) => format!("{} enchant grade", piece(&p)),
            None => "enchant grade".into(),
        };
        let w = match op {
            ">=" => format!("{what} {g} or higher"),
            ">" => format!("{what} above {g}"),
            "==" => format!("{what} {g}"),
            "<" => format!("{what} below {g}"),
            "<=" => format!("{what} {g} or lower"),
            _ => format!("{what} not {g}"),
        };
        return Some(w);
    }
    let Expr::Num(v) = r else {
        return None;
    };
    let v = *v;
    let mut v = v;
    let q = match quantity(l) {
        Some(q) => q,
        None => {
            // c + X >= v: X >= v - c
            let lin = linear(l)?;
            if !(lin.terms.len() == 1 && lin.terms[0].k == 1 && lin.terms[0].d == 1 && lin.terms[0].cap.is_none()) {
                return None;
            }
            v -= lin.c;
            lin.terms[0].q.clone()
        }
    };
    {
        let q = &q;
        return Some(match q {
            Q::Refine => format!("refine {}", refine_range(op, v)?),
            Q::PieceRefine(p) => format!("{} refine {}", piece(p), refine_range(op, v)?),
            Q::BaseLevel => format!("base level {}", range_words(op, v)?),
            Q::JobLevel => format!("job level {}", range_words(op, v)?),
            Q::Param(p) => format!("base {} {}", param_name(p), range_words(op, v)?),
            Q::SkillLv(s) => {
                let s = skill_name(s, n);
                match (op, v) {
                    (">=", 1) | (">", 0) | ("!=", 0) => format!("with {s} learned"),
                    ("==", 0) | ("<", 1) | ("<=", 0) => format!("without {s}"),
                    ("==", v) => format!("with {s} Lv {v}"),
                    (">=", v) => format!("with {s} Lv {v} or higher"),
                    (">", v) => format!("with {s} Lv {} or higher", v + 1),
                    _ => format!("with {s} level {}", range_words(op, v)?),
                }
            }
            Q::Grade(_) => return None,
            Q::Sum(v2) if v2.iter().all(|q| matches!(q, Q::PieceRefine(_) | Q::Refine)) => {
                let p: Vec<String> = v2.iter().map(|q| if let Q::PieceRefine(p) = q { piece(p) } else { "this item".into() }).collect();
                format!("{} refined {} in total", and_list(&p), refine_range(op, v)?)
            }
            Q::Sum(_) => format!("{} {}", q.unit(n).0, range_words(op, v)?),
        });
    }
}

fn refine_range(op: &str, v: i64) -> Option<String> {
    Some(match op {
        ">=" => format!("+{v} or higher"),
        ">" => format!("+{} or higher", v + 1),
        "<" => format!("below +{v}"),
        "<=" => format!("+{v} or lower"),
        "==" => format!("exactly +{v}"),
        "!=" => format!("not +{v}"),
        _ => return None,
    })
}

fn range_words(op: &str, v: i64) -> Option<String> {
    Some(match op {
        ">=" => format!("{v} or higher"),
        ">" => format!("{} or higher", v + 1),
        "<" => format!("below {v}"),
        "<=" => format!("{v} or lower"),
        "==" => format!("exactly {v}"),
        "!=" => format!("other than {v}"),
        _ => return None,
    })
}

/// An expression in words, for what has no better phrasing: "base STR + base LUK", "refine × 2"
fn expr_words(e: &Expr, n: &dyn Names) -> String {
    if let Some(q) = quantity(e) {
        return q.unit(n).0;
    }
    match e {
        Expr::Num(v) => v.to_string(),
        Expr::Str(s) => s.clone(),
        Expr::Id(k) => constant_words(k),
        Expr::Call(f, a) => match f.as_str() {
            "rand" if a.len() == 2 => format!("{}-{}", expr_words(&a[0], n), expr_words(&a[1], n)),
            "rand" => "a random number".into(),
            "pow" if a.len() == 2 && a[1] == Expr::Num(2) => format!("{} squared", expr_words(&a[0], n)),
            "pow" if a.len() == 2 => format!("{} to the power {}", expr_words(&a[0], n), expr_words(&a[1], n)),
            "min" if a.len() == 2 && matches!((&a[0], &a[1]), (Expr::Num(_), _) | (_, Expr::Num(_))) => {
                let (x, c) = match (&a[0], &a[1]) {
                    (Expr::Num(c), x) | (x, Expr::Num(c)) => (x, *c),
                    _ => unreachable!(),
                };
                format!("{} (up to {c})", expr_words(x, n))
            }
            "min" => format!("the least of {}", and_list(&a.iter().map(|x| expr_words(x, n)).collect::<Vec<_>>())),
            "max" => format!("the most of {}", and_list(&a.iter().map(|x| expr_words(x, n)).collect::<Vec<_>>())),
            "getskilllv" => format!("level of {}", a.first().map(|x| skill_of(x, n)).unwrap_or_default()),
            "getiteminfo" => "the item's kind".into(),
            "getequipid" => format!("the item worn as {}", a.first().map(|x| expr_words(x, n)).unwrap_or_default()),
            "countitem" => format!("how many {} you carry", a.first().map(|x| item_name(x, n)).unwrap_or_default()),
            "eaclass" => "your class".into(),
            "getmapxy" | "strcharinfo" => "where you are".into(),
            "gettime" => "the time".into(),
            other => {
                let a: Vec<String> = a.iter().map(|x| expr_words(x, n)).collect();
                if a.is_empty() { spaced(other) } else { format!("{} ({})", spaced(other), a.join(", ")) }
            }
        },
        Expr::Index(a, i) => format!("{}[{}]", constant_words(a), expr_words(i, n)),
        Expr::Un("-", x) => format!("-{}", expr_words(x, n)),
        Expr::Un("!", x) => format!("not {}", expr_words(x, n)),
        Expr::Un(_, x) => expr_words(x, n),
        Expr::Bin(op, l, r) => {
            let o = match *op {
                "*" => "×",
                "/" => "÷",
                "==" => "is",
                "!=" => "is not",
                ">=" => "at least",
                "<=" => "at most",
                ">" => "over",
                "<" => "under",
                "&&" => "and",
                "||" => "or",
                "&" => "has",
                o => o,
            };
            format!("{} {o} {}", expr_words(l, n), expr_words(r, n))
        }
        Expr::Tern(c, a, b) => format!("{} if {}, else {}", expr_words(a, n), cond_inner(c, n), expr_words(b, n)),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Names of constants

/// "Demi_Human" → "Demi Human"; "MO_EXTREMITYFIST" → "Mo Extremityfist"
pub fn words(s: &str) -> String {
    let s = s.trim().trim_matches('"');
    let all_caps = !s.chars().any(|c| c.is_ascii_lowercase());
    s.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            if all_caps {
                let mut c = w.chars();
                c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "bAddMonsterDropItem" → "add monster drop item"; "setmadogear" → "setmadogear"
fn spaced(s: &str) -> String {
    let s = s.trim_matches('"');
    let mut out = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if c.is_ascii_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        out.push(c.to_ascii_lowercase());
    }
    out.trim().to_string()
}

fn constant_words(k: &str) -> String {
    for (p, f) in [
        ("RC2_", race2 as fn(&str) -> String),
        ("RC_", race),
        ("Ele_", element),
        ("Size_", size),
        ("Class_", class),
        ("Eff_", status),
        ("SC_", status),
        ("Job_", job_name),
        ("W_", weapon_type),
    ] {
        if k.starts_with(p) {
            return f(k);
        }
    }
    if is_var(k) {
        return words(k.trim_start_matches(['.', '@', '$', '#']));
    }
    words(k.split_once('_').filter(|(p, _)| p.len() <= 4 && p.chars().all(|c| c.is_ascii_uppercase())).map_or(k, |(_, r)| r))
}

fn race(s: &str) -> String {
    match s.trim() {
        "RC_All" => "all races".into(),
        "RC_DemiHuman" | "RC_DemiPlayer" => "Demi-Human".into(),
        "RC_Player_Human" | "RC_Player" => "human players".into(),
        "RC_Player_Doram" => "Doram".into(),
        "RC_NonBoss" => "normal monsters".into(),
        "RC_Boss" => "boss monsters".into(),
        "RC_NonDemiHuman" => "non-Demi-Human".into(),
        "RC_NonPlayer" => "non-players".into(),
        "RC_DemiPlayer_Human" => "Demi-Human and human players".into(),
        r => r.strip_prefix("RC_").map(words).unwrap_or_else(|| words(r)),
    }
}

/// "Demi-Human race monsters", "all monsters"
fn race_target(s: &str) -> String {
    match s.trim() {
        "RC_All" => "all monsters".into(),
        "RC_Player_Human" | "RC_Player" => "human players".into(),
        "RC_Player_Doram" => "Doram players".into(),
        "RC_NonBoss" => "normal monsters".into(),
        "RC_Boss" => "boss monsters".into(),
        r => format!("{} race monsters", race(r)),
    }
}

fn race2(s: &str) -> String {
    let r = s.trim().strip_prefix("RC2_").unwrap_or(s);
    match r {
        "GVG" => "War of Emperium".into(),
        "Battlefield" => "Battleground".into(),
        "OGH_ATK_DEF" | "OGH_Hidden" => "Old Glast Heim".into(),
        "BioLab" => "Bio Laboratory".into(),
        "Bio5_Swordman_Thief" => "Bio Lab 5 swordman and thief".into(),
        "Bio5_Acolyte_Merchant" => "Bio Lab 5 acolyte and merchant".into(),
        "Bio5_Mage_Archer" => "Bio Lab 5 mage and archer".into(),
        "Bio5_MVP" => "Bio Lab 5 MVP".into(),
        "Ep16_def" => "Episode 16".into(),
        "EP172ALPHA" | "EP172BETA" | "EP172BATH" => "Episode 17.2".into(),
        other => words(other),
    }
}

fn race2_target(s: &str) -> String {
    format!("{} monsters", race2(s))
}

fn element(s: &str) -> String {
    match s.trim() {
        "Ele_All" => "every".into(),
        e => words(e.strip_prefix("Ele_").unwrap_or(e)),
    }
}

/// "Fire property monsters", "monsters of every property"
fn element_mon(s: &str) -> String {
    match s.trim() {
        "Ele_All" => "monsters of every property".into(),
        e => format!("{} property monsters", element(e)),
    }
}

/// "Fire property attacks", "attacks of every property"
fn element_atk(s: &str) -> String {
    match s.trim() {
        "Ele_All" => "attacks of every property".into(),
        e => format!("{} property attacks", element(e)),
    }
}

fn size(s: &str) -> String {
    match s.trim() {
        "Size_All" => "every size".into(),
        z => format!("{} size", words(z.strip_prefix("Size_").unwrap_or(z)).to_lowercase()),
    }
}

fn size_target(s: &str) -> String {
    match s.trim() {
        "Size_All" => "monsters of every size".into(),
        z => format!("{} monsters", size(z)),
    }
}

fn class(s: &str) -> String {
    match s.trim() {
        "Class_Boss" => "boss monsters".into(),
        "Class_Normal" => "normal monsters".into(),
        "Class_Guardian" => "guardians".into(),
        "Class_Battlefield" => "battleground monsters".into(),
        "Class_All" => "all monsters".into(),
        c => words(c.strip_prefix("Class_").unwrap_or(c)),
    }
}

/// A status change's name (`SC_*`, `Eff_*`)
pub fn status(s: &str) -> String {
    let s = s.trim();
    let known = match s {
        "SC_INCREASEAGI" => Some("Increase AGI"),
        "SC_BLESSING" => Some("Blessing"),
        "SC_ASPDPOTION0" | "SC_ATTHASTE_POTION1" => Some("Attack speed up (Concentration)"),
        "SC_ASPDPOTION1" | "SC_ATTHASTE_POTION2" => Some("Attack speed up (Awakening)"),
        "SC_ASPDPOTION2" | "SC_ATTHASTE_POTION3" => Some("Attack speed up (Berserk)"),
        "SC_ASPDPOTION3" | "SC_ATTHASTE_INFINITY" => Some("Attack speed up"),
        "SC_MOVHASTE_POTION" | "SC_MOVHASTE_HORSE" | "SC_SPEEDUP0" | "SC_SPEEDUP1" => Some("Movement speed up"),
        "SC_FOOD_STR" | "SC_STRFOOD" => Some("STR food"),
        "SC_FOOD_AGI" | "SC_AGIFOOD" => Some("AGI food"),
        "SC_FOOD_VIT" | "SC_VITFOOD" => Some("VIT food"),
        "SC_FOOD_INT" | "SC_INTFOOD" => Some("INT food"),
        "SC_FOOD_DEX" | "SC_DEXFOOD" => Some("DEX food"),
        "SC_FOOD_LUK" | "SC_LUKFOOD" => Some("LUK food"),
        "SC_ARMOR_ELEMENT_FIRE" | "SC_RESIST_PROPERTY_FIRE" => Some("Fire resistance"),
        "SC_ARMOR_ELEMENT_WATER" | "SC_RESIST_PROPERTY_WATER" => Some("Water resistance"),
        "SC_ARMOR_ELEMENT_EARTH" | "SC_RESIST_PROPERTY_GROUND" => Some("Earth resistance"),
        "SC_ARMOR_ELEMENT_WIND" | "SC_RESIST_PROPERTY_WIND" => Some("Wind resistance"),
        "SC_EXPBOOST" => Some("EXP boost"),
        "SC_JEXPBOOST" => Some("Job EXP boost"),
        "SC_ITEMBOOST" => Some("Drop rate boost"),
        _ => None,
    };
    if let Some(k) = known {
        return k.to_string();
    }
    let k = s.strip_prefix("Eff_").or_else(|| s.strip_prefix("SC_")).unwrap_or(s);
    match k.to_ascii_lowercase().as_str() {
        "stone" => "Stone Curse".into(),
        "freeze" => "Frozen".into(),
        "stun" => "Stun".into(),
        "sleep" => "Sleep".into(),
        "poison" => "Poison".into(),
        "curse" => "Curse".into(),
        "silence" => "Silence".into(),
        "confusion" => "Confusion".into(),
        "blind" => "Blind".into(),
        "bleeding" => "Bleeding".into(),
        "dpoison" => "Deadly Poison".into(),
        "fear" => "Fear".into(),
        "burning" => "Burning".into(),
        "crystalize" => "Crystallization".into(),
        "freezing" => "Freezing".into(),
        "heat" => "Heat".into(),
        "deepsleep" => "Deep Sleep".into(),
        "whiteimprison" => "White Imprison".into(),
        "hallucination" => "Hallucination".into(),
        "stop" => "Hold".into(),
        "coma" => "Coma".into(),
        _ => words(k),
    }
}

fn job_name(j: &str) -> String {
    let k = j.trim().strip_prefix("Job_").unwrap_or(j);
    match k {
        "Swordman" | "Swordsman" => "Swordman".into(),
        "Star_Gladiator" | "Taekwon_Master" => "Star Gladiator".into(),
        "Taekwon" => "Taekwon".into(),
        "Soul_Linker" | "Soul_Reaper" => words(k),
        "Super_Novice" => "Super Novice".into(),
        "Baby" => "baby class".into(),
        _ => words(k),
    }
}

fn weapon_type(w: &str) -> String {
    let k = w.trim().strip_prefix("W_").unwrap_or(w);
    match k.to_ascii_uppercase().as_str() {
        "FIST" => "bare hand".into(),
        "DAGGER" => "Dagger".into(),
        "1HSWORD" => "One-Handed Sword".into(),
        "2HSWORD" => "Two-Handed Sword".into(),
        "1HSPEAR" => "One-Handed Spear".into(),
        "2HSPEAR" => "Two-Handed Spear".into(),
        "1HAXE" => "One-Handed Axe".into(),
        "2HAXE" => "Two-Handed Axe".into(),
        "MACE" => "Mace".into(),
        "2HMACE" => "Two-Handed Mace".into(),
        "STAFF" => "Staff".into(),
        "2HSTAFF" => "Two-Handed Staff".into(),
        "BOW" => "Bow".into(),
        "KNUCKLE" => "Knuckle".into(),
        "MUSICAL" => "Musical Instrument".into(),
        "WHIP" => "Whip".into(),
        "BOOK" => "Book".into(),
        "KATAR" => "Katar".into(),
        "REVOLVER" => "Revolver".into(),
        "RIFLE" => "Rifle".into(),
        "GATLING" => "Gatling Gun".into(),
        "SHOTGUN" => "Shotgun".into(),
        "GRENADE" => "Grenade Launcher".into(),
        "HUUMA" => "Huuma Shuriken".into(),
        _ => words(k),
    }
}

/// A skill's constant ("MO_EXTREMITYFIST") or id in the game's words; the constant in words without the job prefix
fn skill_name(s: &str, n: &dyn Names) -> String {
    let s = s.trim().trim_matches('"');
    if let Some(name) = n.skill(s) {
        return name;
    }
    if s.parse::<u32>().is_ok() {
        return format!("skill {s}");
    }
    let rest = s.split_once('_').map_or(s, |(p, r)| if p.len() <= 4 && p.chars().all(|c| c.is_ascii_uppercase()) { r } else { s });
    words(rest)
}

fn skill_of(e: &Expr, n: &dyn Names) -> String {
    match e {
        Expr::Str(s) | Expr::Id(s) => skill_name(s, n),
        Expr::Num(v) => skill_name(&v.to_string(), n),
        other => expr_words(other, n),
    }
}

fn item_name(e: &Expr, n: &dyn Names) -> String {
    let key = match e {
        Expr::Num(v) => v.to_string(),
        Expr::Str(s) | Expr::Id(s) => s.clone(),
        other => return expr_words(other, n),
    };
    n.item(&key).unwrap_or_else(|| if key.parse::<u32>().is_ok() { format!("item {key}") } else { words(&key) })
}

fn monster_name(e: &Expr, n: &dyn Names) -> String {
    let key = match e {
        Expr::Num(v) => v.to_string(),
        Expr::Str(s) | Expr::Id(s) => s.clone(),
        other => return expr_words(other, n),
    };
    n.monster(&key).unwrap_or_else(|| if key.parse::<u32>().is_ok() { format!("monster {key}") } else { words(&key) })
}

fn group_name(e: &Expr) -> String {
    match e {
        Expr::Id(k) | Expr::Str(k) => words(k.strip_prefix("IG_").unwrap_or(k)),
        Expr::Num(v) => format!("item group {v}"),
        _ => "a group of items".into(),
    }
}

/// bf (BF_*) trigger flags in words: "melee physical attacks", "magic attacks", "physical skills"
fn bf_words(e: Option<&Expr>, default: &str) -> String {
    let mut flags: Vec<String> = Vec::new();
    fn collect(e: &Expr, out: &mut Vec<String>) {
        match e {
            Expr::Bin("|" | "+", l, r) => {
                collect(l, out);
                collect(r, out);
            }
            Expr::Id(k) => out.push(k.clone()),
            _ => {}
        }
    }
    match e {
        Some(e) => collect(e, &mut flags),
        None => return default.into(),
    }
    if flags.is_empty() {
        return default.into();
    }
    let has = |f: &str| flags.iter().any(|x| x == f);
    let range = match (has("BF_SHORT"), has("BF_LONG")) {
        (true, false) => "melee ",
        (false, true) => "ranged ",
        _ => "",
    };
    let kind: Vec<&str> =
        [("BF_WEAPON", "physical"), ("BF_MAGIC", "magic"), ("BF_MISC", "misc")].iter().filter(|(f, _)| has(f)).map(|(_, w)| *w).collect();
    let kind = if kind.is_empty() { "physical".to_string() } else { kind.join(" or ") };
    let what = match (has("BF_NORMAL"), has("BF_SKILL")) {
        (true, false) => "attacks",
        (false, true) => "skills",
        (true, true) => "attacks and skills",
        _ => {
            if kind == "physical" {
                "attacks"
            } else {
                "attacks"
            }
        }
    };
    format!("{range}{kind} {what}")
}

/// atf (ATF_*) flags: (on whom, which attacks): ("the target", "melee physical attacks")
fn atf_words(e: Option<&Expr>) -> (String, String) {
    let mut flags: Vec<String> = Vec::new();
    fn collect(e: &Expr, out: &mut Vec<String>) {
        match e {
            Expr::Bin("|" | "+", l, r) => {
                collect(l, out);
                collect(r, out);
            }
            Expr::Id(k) => out.push(k.clone()),
            _ => {}
        }
    }
    if let Some(e) = e {
        collect(e, &mut flags);
    }
    let has = |f: &str| flags.iter().any(|x| x == f);
    let who = if has("ATF_SELF") && !has("ATF_TARGET") { "yourself" } else { "the target" };
    let range = match (has("ATF_SHORT"), has("ATF_LONG")) {
        (true, false) => "melee ",
        (false, true) => "ranged ",
        _ => "",
    };
    let kinds: Vec<&str> = [("ATF_WEAPON", "physical attacks"), ("ATF_MAGIC", "magic attacks"), ("ATF_MISC", "misc attacks"), ("ATF_SKILL", "skills")]
        .iter()
        .filter(|(f, _)| has(f))
        .map(|(_, w)| *w)
        .collect();
    let kind = if kinds.is_empty() { "physical attacks".to_string() } else { kinds.join(" or ") };
    (who.into(), format!("{range}{kind}"))
}

fn ms_words(e: &Expr, n: &dyn Names) -> String {
    match fold(e) {
        Expr::Num(ms) => secs(ms),
        other => format!("{} ms", expr_words(&other, n)),
    }
}

fn secs(ms: i64) -> String {
    if ms % 1000 == 0 {
        let s = ms / 1000;
        if s >= 3600 && s % 3600 == 0 {
            return format!("{} h", s / 3600);
        }
        if s >= 60 && s % 60 == 0 {
            return format!("{} min", s / 60);
        }
        return format!("{s} s");
    }
    format!("{} s", num(ms, 1000))
}

// ---------------------------------------------------------------------------------------------------------------
// The bonuses

/// The simple one-value bonuses: (label, a percentage, divisor)
fn simple(key: &str) -> Option<(&'static str, bool, i64)> {
    Some(match key {
        "bPow" => ("POW", false, 1),
        "bSta" => ("STA", false, 1),
        "bWis" => ("WIS", false, 1),
        "bSpl" => ("SPL", false, 1),
        "bCon" => ("CON", false, 1),
        "bCrt" => ("CRT", false, 1),
        "bAllTraitStats" => ("All trait stats", false, 1),
        "bMaxAP" => ("Max AP", false, 1),
        "bMaxAPrate" => ("Max AP", true, 1),
        "bAtk2" => ("ATK", false, 1),
        "bWeaponAtkRate" => ("Weapon ATK", true, 1),
        "bMatk2" => ("MATK", false, 1),
        "bWeaponMatkRate" => ("Weapon MATK", true, 1),
        "bDefRate" => ("DEF", true, 1),
        "bDef2" => ("Soft DEF", false, 1),
        "bDef2Rate" => ("Soft DEF", true, 1),
        "bMdefRate" => ("MDEF", true, 1),
        "bMdef2" => ("Soft MDEF", false, 1),
        "bMdef2Rate" => ("Soft MDEF", true, 1),
        "bHitRate" => ("HIT", true, 1),
        "bCriticalRate" => ("CRIT", true, 1),
        "bCriticalLong" => ("CRIT on ranged attacks", false, 1),
        "bFleeRate" => ("FLEE", true, 1),
        "bFlee2Rate" => ("Perfect dodge", true, 1),
        "bAtkRange" => ("Attack range", false, 1),
        "bPAtk" => ("P.ATK", false, 1),
        "bPAtkRate" => ("P.ATK", true, 1),
        "bSMatk" => ("S.MATK", false, 1),
        "bSMatkRate" => ("S.MATK", true, 1),
        "bRes" => ("RES", false, 1),
        "bResRate" => ("RES", true, 1),
        "bMRes" => ("MRES", false, 1),
        "bMResRate" => ("MRES", true, 1),
        "bHPlus" => ("H.PLUS", false, 1),
        "bHPlusRate" => ("H.PLUS", true, 1),
        "bCRate" => ("C.RATE", false, 1),
        "bCRateRate" => ("C.RATE", true, 1),
        "bFixedCastrate" => ("Fixed cast time", true, 1),
        "bSkillRatio" => ("Skill damage ratio", true, 1),
        _ => return None,
    })
}

/// "Increases X by n%" / "Decreases X by n%" for a value that can be either
fn by(verb_up: &str, verb_down: &str, what: &str, v: &Expr, unit: &str, div: i64, n: &dyn Names) -> String {
    let (neg, a) = amount(v, unit, div, n);
    format!("{} {what} by {a}", if neg { verb_down } else { verb_up })
}

fn command_words(cmd: &str, a: &[Expr], r: &Reader) -> Words {
    let n = r.names;
    let arg = |i: usize| a.get(i);
    let key = match arg(0) {
        Some(Expr::Id(k)) => k.as_str(),
        _ => "",
    };
    let s = |i: usize| a.get(i).map(|x| r.arg_words(x)).unwrap_or_default();
    let id = |i: usize| match a.get(i) {
        Some(Expr::Id(k)) | Some(Expr::Str(k)) => k.clone(),
        Some(Expr::Num(v)) => v.to_string(),
        _ => String::new(),
    };
    let v = |i: usize| a.get(i).cloned().unwrap_or(Expr::Num(0));
    let pct100 = |i: usize| amount(&v(i), "%", 100, n).1;
    let pct10 = |i: usize| amount(&v(i), "%", 10, n).1;
    let one = |l: String| Words::Lines(vec![l]);
    match cmd {
        "bonus" => {
            if let Some(stats) = stats_of(key) {
                let (label, pct) = stat_label(stats[0], key);
                return one(format!("{label} {}", signed(&v(1), if pct { "%" } else { "" }, 1, n)));
            }
            if let Some((label, pct, div)) = simple(key) {
                return one(format!("{label} {}", signed(&v(1), if pct { "%" } else { "" }, div, n)));
            }
            let x = v(1);
            let l = match key {
                "bAtkEle" => format!("Weapon property: {}", element(&id(1))),
                "bDefEle" => format!("Armor property: {}", element(&id(1))),
                "bAddMaxWeight" => format!("Weight limit {}", signed(&x, "", 10, n)),
                "bSpeedRate" | "bSpeedAddRate" => format!("Movement speed {}", signed(&x, "%", 1, n)),
                "bPerfectHitRate" | "bPerfectHitAddRate" => format!("{} of attacks ignore FLEE and always hit", amount(&x, "%", 1, n).1),
                "bFixedCast" => format!("Fixed cast time {}", signed(&x, " s", 1000, n)),
                "bVariableCast" => format!("Variable cast time {}", signed(&x, " s", 1000, n)),
                "bNoCastCancel" | "bNoCastCancel2" => "Casting cannot be interrupted".into(),
                "bNoGemStone" => "Skills need no gemstones".into(),
                "bNoKnockback" => "Cannot be knocked back".into(),
                "bIntravision" => "Sees hidden and cloaked enemies".into(),
                "bPerfectHide" => "Hiding cannot be detected by monsters".into(),
                "bRestartFullRecover" => "Revive with full HP and SP".into(),
                "bNoSizeFix" => "No size penalty on damage".into(),
                "bNoWalkDelay" => "No flinch when hit (endure)".into(),
                "bNoMadoFuel" => "Magic Gear skills need no fuel".into(),
                "bUnbreakableWeapon" => "The weapon never breaks".into(),
                "bUnbreakableArmor" => "The armor never breaks".into(),
                "bUnbreakableHelm" => "The headgear never breaks".into(),
                "bUnbreakableShield" => "The shield never breaks".into(),
                "bUnbreakableGarment" => "The garment never breaks".into(),
                "bUnbreakableShoes" => "The shoes never break".into(),
                "bUnbreakable" => format!("Equipment break chance -{}", amount(&x, "%", 1, n).1),
                "bUnstripableWeapon" => "The weapon cannot be stripped".into(),
                "bUnstripableArmor" => "The armor cannot be stripped".into(),
                "bUnstripableHelm" => "The headgear cannot be stripped".into(),
                "bUnstripableShield" => "The shield cannot be stripped".into(),
                "bUnstripable" => "Equipment cannot be stripped".into(),
                "bNoRegen" => match fold(&x) {
                    Expr::Num(1) => "No natural HP recovery".into(),
                    Expr::Num(2) => "No natural SP recovery".into(),
                    _ => "No natural HP or SP recovery".into(),
                },
                "bCritDefRate" => by("Reduces", "Increases", "critical damage taken", &x, "%", 1, n),
                "bCriticalDef" => by("Reduces", "Increases", "the chance of being hit critically", &x, "%", 1, n),
                "bNonCritAtkRate" => by("Increases", "Decreases", "non-critical damage", &x, "%", 1, n),
                "bNearAtkDef" => by("Reduces", "Increases", "damage taken from melee physical attacks", &x, "%", 1, n),
                "bLongAtkDef" => by("Reduces", "Increases", "damage taken from ranged physical attacks", &x, "%", 1, n),
                "bMagicAtkDef" => by("Reduces", "Increases", "damage taken from magic attacks", &x, "%", 1, n),
                "bMiscAtkDef" => by("Reduces", "Increases", "damage taken from misc attacks (traps, falcons)", &x, "%", 1, n),
                "bNoWeaponDamage" => by("Reduces", "Increases", "physical damage taken", &x, "%", 1, n),
                "bNoMagicDamage" => by("Reduces", "Increases", "magic taken (attacks, heals and buffs alike)", &x, "%", 1, n),
                "bNoMiscDamage" => by("Reduces", "Increases", "misc damage taken", &x, "%", 1, n),
                "bHealPower2" | "bHealpower2" => by("Increases", "Decreases", "healing received from skills", &x, "%", 1, n),
                "bAddItemHealRate" => by("Increases", "Decreases", "HP recovered by healing items", &x, "%", 1, n),
                "bAddItemSPHealRate" => by("Increases", "Decreases", "SP recovered by healing items", &x, "%", 1, n),
                "bMagicDamageReturn" => format!("{} chance to reflect targeted magic", amount(&x, "%", 1, n).1),
                "bShortWeaponDamageReturn" => format!("Reflects {} of melee damage taken", amount(&x, "%", 1, n).1),
                "bLongWeaponDamageReturn" => format!("Reflects {} of ranged damage taken", amount(&x, "%", 1, n).1),
                "bReduceDamageReturn" => by("Reduces", "Increases", "reflected damage taken", &x, "%", 1, n),
                "bHPDrainValue" => format!("Restores {} HP with each normal attack", amount(&x, "", 1, n).1),
                "bSPDrainValue" => {
                    let (neg, a) = amount(&x, "", 1, n);
                    if neg { format!("Loses {a} SP with each normal attack") } else { format!("Restores {a} SP with each normal attack") }
                }
                "bHPGainValue" => format!("Restores {} HP when killing with a melee physical attack", amount(&x, "", 1, n).1),
                "bSPGainValue" => format!("Restores {} SP when killing with a melee physical attack", amount(&x, "", 1, n).1),
                "bLongHPGainValue" => format!("Restores {} HP when killing with a ranged physical attack", amount(&x, "", 1, n).1),
                "bLongSPGainValue" => format!("Restores {} SP when killing with a ranged physical attack", amount(&x, "", 1, n).1),
                "bMagicHPGainValue" => format!("Restores {} HP when killing with magic", amount(&x, "", 1, n).1),
                "bMagicSPGainValue" => format!("Restores {} SP when killing with magic", amount(&x, "", 1, n).1),
                "bBreakWeaponRate" => format!("{} chance to break the target's weapon when attacking", pct100(1)),
                "bBreakArmorRate" => format!("{} chance to break the target's armor when attacking", pct100(1)),
                "bDoubleRate" | "bDoubleAddRate" => format!("{} chance of a double attack", amount(&x, "%", 1, n).1),
                "bSplashRange" | "bSplashAddRange" => match fold(&x) {
                    Expr::Num(c) => format!("Normal attacks splash over {0}x{0} cells", 2 * c + 1),
                    _ => format!("Normal attack splash range {}", signed(&x, "", 1, n)),
                },
                "bClassChange" => format!("{} chance to change a monster into another with normal attacks", pct100(1)),
                "bAddStealRate" => by("Increases", "Decreases", "the Steal success rate", &x, "%", 100, n),
                "bAbsorbDmgMaxHP" | "bAbsorbDmgMaxHP2" => {
                    format!("A single hit takes at most {} of Max HP", amount(&x, "%", 1, n).1)
                }
                "bDefRatioAtkRace" => format!("Damage against {} grows with their DEF", race_target(&id(1))),
                "bDefRatioAtkEle" => format!("Damage against {} grows with their DEF", element_mon(&id(1))),
                "bDefRatioAtkClass" => format!("Damage against {} grows with their DEF", class(&id(1))),
                "bIgnoreDefEle" => format!("Ignores the DEF of {}", element_mon(&id(1))),
                "bIgnoreDefRace" => format!("Ignores the DEF of {}", race_target(&id(1))),
                "bIgnoreDefClass" => format!("Ignores the DEF of {}", class(&id(1))),
                "bIgnoreMDefRace" => format!("Ignores the MDEF of {}", race_target(&id(1))),
                "bIgnoreMDefEle" => format!("Ignores the MDEF of {}", element_mon(&id(1))),
                "bMagicAtkEle" => format!("Magic property: {}", element(&id(1))),
                "bHPDrainRate" => format!("Drains HP: {}", amount(&x, "%", 1, n).1),
                _ => return Words::Unknown,
            };
            one(l)
        }
        "bonus2" => {
            let x = v(2);
            let l = match key {
                "bAddRace" => by("Increases", "Decreases", &format!("physical damage against {}", race_target(&id(1))), &x, "%", 1, n),
                "bMagicAddRace" => by("Increases", "Decreases", &format!("magic damage against {}", race_target(&id(1))), &x, "%", 1, n),
                "bSubRace" => by("Reduces", "Increases", &format!("damage taken from {}", race_target(&id(1))), &x, "%", 1, n),
                "bAddRace2" => by("Increases", "Decreases", &format!("damage against {}", race2_target(&id(1))), &x, "%", 1, n),
                "bMagicAddRace2" => by("Increases", "Decreases", &format!("magic damage against {}", race2_target(&id(1))), &x, "%", 1, n),
                "bSubRace2" => by("Reduces", "Increases", &format!("damage taken from {}", race2_target(&id(1))), &x, "%", 1, n),
                "bAddEle" => by("Increases", "Decreases", &format!("physical damage against {}", element_mon(&id(1))), &x, "%", 1, n),
                "bMagicAddEle" => by("Increases", "Decreases", &format!("magic damage against {}", element_mon(&id(1))), &x, "%", 1, n),
                "bSubEle" => by("Reduces", "Increases", &format!("damage taken from {}", element_atk(&id(1))), &x, "%", 1, n),
                "bSubDefEle" => by("Reduces", "Increases", &format!("physical damage taken from {}", element_mon(&id(1))), &x, "%", 1, n),
                "bMagicSubDefEle" => by("Reduces", "Increases", &format!("magic damage taken from {}", element_mon(&id(1))), &x, "%", 1, n),
                "bMagicAtkEle" => by("Increases", "Decreases", &format!("{} property magic damage", element(&id(1))), &x, "%", 1, n),
                "bAddSize" => by("Increases", "Decreases", &format!("physical damage against {}", size_target(&id(1))), &x, "%", 1, n),
                "bMagicAddSize" => by("Increases", "Decreases", &format!("magic damage against {}", size_target(&id(1))), &x, "%", 1, n),
                "bSubSize" => by("Reduces", "Increases", &format!("damage taken from {}", size_target(&id(1))), &x, "%", 1, n),
                "bWeaponSubSize" => by("Reduces", "Increases", &format!("physical damage taken from {}", size_target(&id(1))), &x, "%", 1, n),
                "bMagicSubSize" => by("Reduces", "Increases", &format!("magic damage taken from {}", size_target(&id(1))), &x, "%", 1, n),
                "bAddClass" => by("Increases", "Decreases", &format!("physical damage against {}", class(&id(1))), &x, "%", 1, n),
                "bMagicAddClass" => by("Increases", "Decreases", &format!("magic damage against {}", class(&id(1))), &x, "%", 1, n),
                "bSubClass" => by("Reduces", "Increases", &format!("damage taken from {}", class(&id(1))), &x, "%", 1, n),
                "bAddDamageClass" => by("Increases", "Decreases", &format!("physical damage against {}", monster_name(&v(1), n)), &x, "%", 1, n),
                "bAddMagicDamageClass" => by("Increases", "Decreases", &format!("magic damage against {}", monster_name(&v(1), n)), &x, "%", 1, n),
                "bAddDefMonster" => by("Reduces", "Increases", &format!("physical damage taken from {}", monster_name(&v(1), n)), &x, "%", 1, n),
                "bAddMDefMonster" => by("Reduces", "Increases", &format!("magic damage taken from {}", monster_name(&v(1), n)), &x, "%", 1, n),
                "bSubSkill" => by("Reduces", "Increases", &format!("damage taken from {}", skill_of(&v(1), n)), &x, "%", 1, n),
                "bCriticalAddRace" => format!("CRIT {} against {}", signed(&x, "", 1, n), race_target(&id(1))),
                "bIgnoreDefRaceRate" => format!("Ignores {} of the DEF of {}", amount(&x, "%", 1, n).1, race_target(&id(1))),
                "bIgnoreMdefRaceRate" => format!("Ignores {} of the MDEF of {}", amount(&x, "%", 1, n).1, race_target(&id(1))),
                "bIgnoreMdefRace2Rate" => format!("Ignores {} of the MDEF of {}", amount(&x, "%", 1, n).1, race2_target(&id(1))),
                "bIgnoreDefClassRate" => format!("Ignores {} of the DEF of {}", amount(&x, "%", 1, n).1, class(&id(1))),
                "bIgnoreMdefClassRate" | "bIgnoreMDefClassRate" => format!("Ignores {} of the MDEF of {}", amount(&x, "%", 1, n).1, class(&id(1))),
                "bIgnoreResRaceRate" => format!("Ignores {} of the RES of {}", amount(&x, "%", 1, n).1, race_target(&id(1))),
                "bIgnoreMResRaceRate" => format!("Ignores {} of the MRES of {}", amount(&x, "%", 1, n).1, race_target(&id(1))),
                "bExpAddRace" => by("Increases", "Decreases", &format!("EXP from {}", race_target(&id(1))), &x, "%", 1, n),
                "bExpAddClass" => by("Increases", "Decreases", &format!("EXP from {}", class(&id(1))), &x, "%", 1, n),
                "bDropAddRace" => by("Increases", "Decreases", &format!("the drop rate of {}", race_target(&id(1))), &x, "%", 1, n),
                "bDropAddClass" => by("Increases", "Decreases", &format!("the drop rate of {}", class(&id(1))), &x, "%", 1, n),
                "bSkillAtk" => by("Increases", "Decreases", &format!("{} damage", skill_of(&v(1), n)), &x, "%", 1, n),
                "bSkillHeal" => by("Increases", "Decreases", &format!("healing of {}", skill_of(&v(1), n)), &x, "%", 1, n),
                "bSkillHeal2" => by("Increases", "Decreases", &format!("healing received from {}", skill_of(&v(1), n)), &x, "%", 1, n),
                "bSkillUseSP" => by("Reduces", "Increases", &format!("the SP cost of {}", skill_of(&v(1), n)), &x, "", 1, n),
                "bSkillUseSPrate" => by("Reduces", "Increases", &format!("the SP cost of {}", skill_of(&v(1), n)), &x, "%", 1, n),
                "bSkillCooldown" => format!("{} cooldown {}", skill_of(&v(1), n), signed(&x, " s", 1000, n)),
                "bSkillDelay" => format!("{} after-cast delay {}", skill_of(&v(1), n), signed(&x, " s", 1000, n)),
                "bSkillFixedCast" => format!("{} fixed cast time {}", skill_of(&v(1), n), signed(&x, " s", 1000, n)),
                "bSkillVariableCast" => format!("{} variable cast time {}", skill_of(&v(1), n), signed(&x, " s", 1000, n)),
                "bCastrate" | "bVariableCastrate" => format!("{} cast time {}", skill_of(&v(1), n), signed(&x, "%", 1, n)),
                "bFixedCastrate" => format!("{} fixed cast time {}", skill_of(&v(1), n), signed(&x, "%", 1, n)),
                "bAddSkillBlow" => format!("{} knocks the target back {} cells", skill_of(&v(1), n), amount(&x, "", 1, n).1),
                "bWeaponAtk" => format!("ATK {} with {} {}", signed(&x, "", 1, n), article(&weapon_type(&id(1))), weapon_type(&id(1))),
                "bWeaponDamageRate" => format!("Normal attack damage {} with {} {}", signed(&x, "%", 1, n), article(&weapon_type(&id(1))), weapon_type(&id(1))),
                "bResEff" => format!("Resistance to {} {}", status(&id(1)), signed(&x, "%", 100, n)),
                "bAddEff" => format!("{} chance to inflict {} on the target when attacking", pct100(2), status(&id(1))),
                "bAddEff2" => format!("{} chance to inflict {} on yourself when attacking", pct100(2), status(&id(1))),
                "bAddEffWhenHit" => format!("{} chance to inflict {} on the attacker when hit", pct100(2), status(&id(1))),
                "bComaClass" => format!("{} chance to inflict Coma on {}", pct100(2), class(&id(1))),
                "bComaRace" => format!("{} chance to inflict Coma on {}", pct100(2), race_target(&id(1))),
                "bWeaponComaEle" => format!("{} chance to inflict Coma on {} with normal attacks", pct100(2), element_mon(&id(1))),
                "bWeaponComaClass" => format!("{} chance to inflict Coma on {} with normal attacks", pct100(2), class(&id(1))),
                "bWeaponComaRace" => format!("{} chance to inflict Coma on {} with normal attacks", pct100(2), race_target(&id(1))),
                "bHPDrainRate" => format!("{} chance to gain {} of the damage dealt as HP", pct10(1), amount(&x, "%", 1, n).1),
                "bSPDrainRate" => format!("{} chance to gain {} of the damage dealt as SP", pct10(1), amount(&x, "%", 1, n).1),
                "bHPDrainValueRace" => format!("Restores {} HP with each normal attack on {}", amount(&x, "", 1, n).1, race_target(&id(1))),
                "bSPDrainValueRace" => format!("Restores {} SP with each normal attack on {}", amount(&x, "", 1, n).1, race_target(&id(1))),
                "bHpDrainValueClass" => format!("Restores {} HP with each normal attack on {}", amount(&x, "", 1, n).1, class(&id(1))),
                "bSpDrainValueClass" => format!("Restores {} SP with each normal attack on {}", amount(&x, "", 1, n).1, class(&id(1))),
                "bSPGainRace" => format!("Restores {} SP when killing {} with a melee physical attack", amount(&x, "", 1, n).1, race_target(&id(1))),
                "bHPVanishRate" => format!("{} chance to destroy {} of the target's HP with normal attacks", pct10(1), amount(&x, "%", 1, n).1),
                "bSPVanishRate" => format!("{} chance to destroy {} of the target's SP with normal attacks", pct10(1), amount(&x, "%", 1, n).1),
                "bHPRegenRate" => format!("Restores {} HP every {}", amount(&v(1), "", 1, n).1, ms_words(&x, n)),
                "bSPRegenRate" => format!("Restores {} SP every {}", amount(&v(1), "", 1, n).1, ms_words(&x, n)),
                "bHPLossRate" => format!("Loses {} HP every {}", amount(&v(1), "", 1, n).1, ms_words(&x, n)),
                "bSPLossRate" => format!("Loses {} SP every {}", amount(&v(1), "", 1, n).1, ms_words(&x, n)),
                "bRegenPercentHP" => {
                    let (neg, a) = amount(&v(1), "%", 1, n);
                    format!("{} {a} of Max HP every {}", if neg { "Loses" } else { "Restores" }, ms_words(&x, n))
                }
                "bRegenPercentSP" => {
                    let (neg, a) = amount(&v(1), "%", 1, n);
                    format!("{} {a} of Max SP every {}", if neg { "Loses" } else { "Restores" }, ms_words(&x, n))
                }
                "bAddItemHealRate" => by("Increases", "Decreases", &format!("HP recovered by {}", item_name(&v(1), n)), &x, "%", 1, n),
                "bAddItemSPHealRate" => by("Increases", "Decreases", &format!("SP recovered by {}", item_name(&v(1), n)), &x, "%", 1, n),
                "bAddItemGroupHealRate" => by("Increases", "Decreases", &format!("HP recovered by {} items", group_name(&v(1))), &x, "%", 1, n),
                "bAddItemGroupSPHealRate" => by("Increases", "Decreases", &format!("SP recovered by {} items", group_name(&v(1))), &x, "%", 1, n),
                "bAddMonsterDropItem" => format!("{} chance for monsters to drop {}", pct100(2), item_name(&v(1), n)),
                "bAddMonsterDropItemGroup" => format!("{} chance for monsters to drop an item of {}", pct100(2), group_name(&v(1))),
                "bGetZenyNum" | "bAddGetZenyNum" => match fold(&v(1)) {
                    Expr::Num(z) if z < 0 => format!("{} chance to gain 1 to {}× the monster's level in zeny per kill", amount(&x, "%", 1, n).1, -z),
                    _ => format!("{} chance to gain 1 to {} zeny per kill", amount(&x, "%", 1, n).1, s(1)),
                },
                _ => return Words::Unknown,
            };
            one(l)
        }
        "bonus3" => {
            let l = match key {
                "bAutoSpell" | "bAutoSpellWhenHit" => {
                    let when = if key == "bAutoSpell" { "when attacking" } else { "when hit" };
                    format!("{} chance to cast {} {when}", pct10(3), lv_skill(&v(2), &skill_of(&v(1), n), n))
                }
                "bAddEff" => {
                    let (who, what) = atf_words(arg(3));
                    format!("{} chance to inflict {} on {who} with {what}", pct100(2), status(&id(1)))
                }
                "bAddEffWhenHit" => {
                    let (who, what) = atf_words(arg(3));
                    let who = if who == "the target" { "the attacker".to_string() } else { who };
                    format!("{} chance to inflict {} on {who} when hit by {what}", pct100(2), status(&id(1)))
                }
                "bAddEffOnSkill" => format!("{} chance to inflict {} with {}", pct100(3), status(&id(2)), skill_of(&v(1), n)),
                "bAddEle" => by("Increases", "Decreases", &format!("damage of {} against {}", bf_words(arg(3), "attacks"), element_mon(&id(1))), &v(2), "%", 1, n),
                "bSubEle" => by("Reduces", "Increases", &format!("damage taken from {} ({})", element_atk(&id(1)), bf_words(arg(3), "attacks")), &v(2), "%", 1, n),
                "bSubRace" => by("Reduces", "Increases", &format!("{} damage taken from {}", bf_words(arg(3), "attacks"), race_target(&id(1))), &v(2), "%", 1, n),
                "bHPVanishRaceRate" => format!("{} chance to destroy {} of the HP of {} when attacking", pct10(2), amount(&v(3), "%", 1, n).1, race_target(&id(1))),
                "bSPVanishRaceRate" => format!("{} chance to destroy {} of the SP of {} when attacking", pct10(2), amount(&v(3), "%", 1, n).1, race_target(&id(1))),
                "bHPVanishRate" => format!("{} chance to destroy {} of the target's HP with {}", pct10(1), amount(&v(2), "%", 1, n).1, bf_words(arg(3), "attacks")),
                "bSPVanishRate" => format!("{} chance to destroy {} of the target's SP with {}", pct10(1), amount(&v(2), "%", 1, n).1, bf_words(arg(3), "attacks")),
                "bStateNoRecoverRace" => format!("{} chance to stop {} from recovering for {} with normal attacks", pct100(2), race_target(&id(1)), ms_words(&v(3), n)),
                "bAddMonsterDropItem" => format!("{} chance for {} to drop {}", pct100(3), race_target(&id(2)), item_name(&v(1), n)),
                "bAddClassDropItem" => format!("{} chance for {} to drop {}", pct100(3), class(&id(2)), item_name(&v(1), n)),
                "bAddMonsterIdDropItem" => format!("{} chance for {} to drop {}", pct100(3), monster_name(&v(2), n), item_name(&v(1), n)),
                "bAddMonsterDropItemGroup" => format!("{} chance for {} to drop an item of {}", pct100(3), race_target(&id(2)), group_name(&v(1))),
                "bAddClassDropItemGroup" => format!("{} chance for {} to drop an item of {}", pct100(3), class(&id(2)), group_name(&v(1))),
                "bAddRaceTolerance" => by("Reduces", "Increases", &format!("damage taken from {}", race_target(&id(1))), &v(2), "%", 1, n),
                _ => return Words::Unknown,
            };
            one(l)
        }
        "bonus4" | "bonus5" => {
            let l = match key {
                "bAutoSpell" | "bAutoSpellWhenHit" => {
                    let base = if key == "bAutoSpell" { "when attacking" } else { "when hit" };
                    let when = if cmd == "bonus5" {
                        let w = bf_words(arg(4), "attacks");
                        if key == "bAutoSpell" { format!("on {w}") } else { format!("when hit by {w}") }
                    } else {
                        base.to_string()
                    };
                    let flags = fold(&v(if cmd == "bonus5" { 5 } else { 4 }));
                    let sk = skill_of(&v(1), n);
                    let lv = match flags {
                        Expr::Num(f) if f & 2 != 0 => format!("Lv 1-{} {sk}", s(2)),
                        _ => lv_skill(&v(2), &sk, n),
                    };
                    let on = match flags {
                        Expr::Num(f) if f & 1 == 0 && key == "bAutoSpell" => " on yourself",
                        _ => "",
                    };
                    format!("{} chance to cast {lv}{on} {when}", pct10(3))
                }
                "bAutoSpellOnSkill" => {
                    let flags = fold(&v(5));
                    let sk = skill_of(&v(2), n);
                    let lv = match flags {
                        Expr::Num(f) if f & 2 != 0 => format!("Lv 1-{} {sk}", s(3)),
                        _ => lv_skill(&v(3), &sk, n),
                    };
                    let on = match flags {
                        Expr::Num(f) if f & 1 != 0 => " on yourself",
                        _ => "",
                    };
                    format!("{} chance to cast {lv}{on} when using {}", pct10(4), skill_of(&v(1), n))
                }
                "bAddEff" | "bAddEffWhenHit" => {
                    let (who, what) = atf_words(arg(3));
                    let when = if key == "bAddEff" { format!("with {what}") } else { format!("when hit by {what}") };
                    let who = if key == "bAddEffWhenHit" && who == "the target" { "the attacker".to_string() } else { who };
                    format!("{} chance to inflict {} on {who} for {} {when}", pct100(2), status(&id(1)), ms_words(&v(4), n))
                }
                "bAddEffOnSkill" => {
                    let (who, _) = atf_words(arg(4));
                    let dur = if cmd == "bonus5" { format!(" for {}", ms_words(&v(5), n)) } else { String::new() };
                    format!("{} chance to inflict {} on {who}{dur} with {}", pct100(3), status(&id(2)), skill_of(&v(1), n))
                }
                "bSetDefRace" | "bSetMDefRace" => {
                    let what = if key == "bSetDefRace" { "DEF" } else { "MDEF" };
                    format!(
                        "{} chance to set the {what} of {} to {} for {} with normal attacks",
                        amount(&v(2), "%", 1, n).1,
                        race_target(&id(1)),
                        s(4),
                        ms_words(&v(3), n)
                    )
                }
                _ => return Words::Unknown,
            };
            one(l)
        }
        "skill" => {
            let lv = a.get(1).cloned().unwrap_or(Expr::Num(1));
            one(format!("Enables {}", lv_skill(&lv, &skill_of(&v(0), n), n)))
        }
        "autobonus" | "autobonus2" | "autobonus3" => {
            let inner = match arg(0) {
                Some(Expr::Str(s)) => r.nested(s),
                _ => String::new(),
            };
            let inner = if inner.is_empty() { "a bonus".to_string() } else { inner };
            let dur = ms_words(&v(2), n);
            let l = if cmd == "autobonus3" {
                format!("{} chance when using {}: {inner} for {dur}", pct10(1), skill_of(&v(3), n))
            } else {
                let w = bf_words(arg(3), "physical attacks");
                let when = if cmd == "autobonus" { format!("on {w}") } else { format!("when hit by {w}") };
                format!("{} chance {when}: {inner} for {dur}", pct10(1))
            };
            one(l)
        }
        "bonus_script" => {
            let inner = match arg(0) {
                Some(Expr::Str(s)) => r.nested(s),
                _ => String::new(),
            };
            let inner = if inner.is_empty() { "a bonus".to_string() } else { inner };
            one(format!("For {}: {inner}", ms_words(&v(1), n)))
        }
        // what a usable item does
        "itemheal" | "heal" | "healap" => {
            let hp = amount_range(arg(0));
            let sp = amount_range(arg(1));
            match (hp, sp) {
                (Some(h), Some(s)) => one(format!("Restores {h} HP and {s} SP")),
                (Some(h), None) => one(format!("Restores {h} HP")),
                (None, Some(s)) => one(format!("Restores {s} SP")),
                _ => Words::Silent,
            }
        }
        "percentheal" => {
            let hp = match fold(&v(0)) {
                Expr::Num(x) => x,
                _ => 0,
            };
            let sp = match fold(&v(1)) {
                Expr::Num(x) => x,
                _ => 0,
            };
            let part = |x: i64, what: &str| if x < 0 { format!("Loses {}% of {what}", -x) } else { format!("Restores {x}% of {what}") };
            match (hp != 0, sp != 0) {
                (true, true) if hp > 0 && sp > 0 => one(format!("Restores {hp}% of HP and {sp}% of SP")),
                (true, true) => Words::Lines(vec![part(hp, "HP"), part(sp, "SP")]),
                (true, false) => one(part(hp, "HP")),
                (false, true) => one(part(sp, "SP")),
                _ => Words::Silent,
            }
        }
        "getgroupitem" | "getrandgroupitem" => one(format!("Contains a random item ({})", group_name(&v(0)))),
        "getitem" | "getitembound" | "rentitem" | "getitem2" => {
            let name = item_name(&v(0), n);
            let count = match fold(&v(1)) {
                Expr::Num(c) => c,
                _ => 1,
            };
            one(if cmd == "rentitem" {
                format!("Lends you {name} for {}", ms_words(&Expr::Num(count * 1000), n))
            } else if count > 1 {
                format!("Contains {name} × {count}")
            } else {
                format!("Contains {name}")
            })
        }
        "delitem" => one(format!("Uses up {}", item_name(&v(0), n))),
        "sc_start" | "sc_start2" | "sc_start4" => {
            let what = status(&id(0));
            match fold(&v(1)) {
                Expr::Num(ms) if ms > 0 => one(format!("Grants {what} for {}", secs(ms))),
                _ => one(format!("Grants {what}")),
            }
        }
        "sc_end" | "sc_end_class" => one(format!("Cures {}", status(&id(0)))),
        "itemskill" => {
            let lv = s(1);
            one(if lv.is_empty() { format!("Casts {}", skill_of(&v(0), n)) } else { format!("Casts Lv {lv} {}", skill_of(&v(0), n)) })
        }
        "unitskilluseid" => one(format!("Casts {}", lv_skill(&v(2), &skill_of(&v(1), n), n))),
        "warp" => {
            if s(0).contains("SavePoint") || id(0) == "SavePoint" {
                one("Returns you to your save point".into())
            } else if id(0) == "Random" {
                one("Teleports you to a random spot on the map".into())
            } else {
                one(format!("Warps you to {}", s(0)))
            }
        }
        "pet" | "catchpet" => one("Used to tame a monster as a pet".into()),
        "makepet" => one("Hatches a pet".into()),
        "mercenary_create" => one("Summons a mercenary".into()),
        "monster" | "areamonster" => one("Summons a monster".into()),
        "getexp" | "getexp2" => one("Grants experience".into()),
        "transform" | "active_transform" => {
            let who = monster_name(&v(0), n);
            match fold(&v(1)) {
                Expr::Num(ms) if ms > 0 => one(format!("Transforms you into {who} for {}", secs(ms))),
                _ => one(format!("Transforms you into {who}")),
            }
        }
        "laphine_synthesis" | "laphine_upgrade" | "item_reform" | "item_enchant" | "openstorage2" => one("Opens a crafting window".into()),
        "openstorage" => one("Opens your Kafra storage".into()),
        "openbank" => one("Opens the bank".into()),
        "setmounting" => one("Mounts or dismounts your riding creature".into()),
        "setfalcon" => one("Calls or dismisses your falcon".into()),
        "setcart" => one("Rents or removes a cart".into()),
        "setmadogear" => one("Boards or leaves a Magic Gear".into()),
        "cooking" | "produce" | "makerune" => one("Opens a crafting window".into()),
        "guildgetexp" => one("Grants guild experience".into()),
        "pushpc" => one("Pushes you back".into()),
        "mercenary_heal" => one("Heals your mercenary".into()),
        "mercenary_sc_start" => one(format!("Grants your mercenary {}", status(&id(0)))),
        "homevolution" => one("Evolves your homunculus".into()),
        "addhomintimacy" => one(format!("Raises your homunculus' intimacy by {}", s(0))),
        "searchstores" => one("Searches the vending shops nearby".into()),
        "buyingstore" => one("Opens a buying store".into()),
        "duplicate_dynamic" => one("Calls an NPC to you".into()),
        "announce" | "mes" | "dispbottom" | "message" | "input" | "select" | "playbgm" | "playBGM" => Words::Silent,
        "callfunc" | "callsub" | "doevent" | "donpcevent" => one(format!("Effect: {}", spaced(&s(0)).trim_start_matches("f ").to_string())),
        "specialeffect" | "specialeffect2" | "showscript" | "setfont" | "skilleffect" | "hateffect" | "emotion" | "soundeffect"
        | "soundeffectall" | "misceffect" | "end" | "return" | "close" | "next" | "debugmes" | "classchange" | "changebase"
        | "changelook" | "setlook" => Words::Silent,
        _ => Words::Unknown,
    }
}

/// A skill at a level: "Lv 3 Fire Bolt", "Meteor (level: the refine, up to 10)", "Dancing Lesson (at your level of
/// Music Lesson)"
fn lv_skill(lv: &Expr, sk: &str, n: &dyn Names) -> String {
    match fold(lv) {
        Expr::Num(v) => format!("Lv {v} {sk}"),
        e => {
            if let Some(Q::SkillLv(other)) = quantity(&e) {
                return format!("{sk} (at your level of {})", skill_name(&other, n));
            }
            if let Some(l) = linear(&e)
                && l.c == 0
                && l.terms.len() == 1
                && l.terms[0].k == 1
                && l.terms[0].d == 1
            {
                let t = &l.terms[0];
                let cap = t.cap.map(|c| format!(", up to {c}")).unwrap_or_default();
                return format!("{sk} (level: the {}{cap})", t.q.unit(n).0);
            }
            format!("{sk} (level: {})", expr_words(&e, n))
        }
    }
}

/// `rand(27,37)` → "27-37"; `400` → "400"; 0 → None
fn amount_range(e: Option<&Expr>) -> Option<String> {
    match fold(e?) {
        Expr::Num(0) => None,
        Expr::Num(v) => Some(v.to_string()),
        Expr::Call(f, a) if f == "rand" && a.len() == 2 => match (fold(&a[0]), fold(&a[1])) {
            (Expr::Num(x), Expr::Num(y)) if x == y => Some(x.to_string()),
            (Expr::Num(x), Expr::Num(y)) => Some(format!("{x}-{y}")),
            _ => Some("some".into()),
        },
        Expr::Call(f, a) if f == "rand" && a.len() == 1 => match fold(&a[0]) {
            Expr::Num(y) => Some(format!("0-{}", y - 1)),
            _ => Some("some".into()),
        },
        other => Some(format!("({})", expr_words(&other, &NoNames))),
    }
}

/// "Max HP" and whether it is a percentage
fn stat_label(stat: Stat, key: &str) -> (String, bool) {
    match key {
        "bAllStats" => return ("All stats".into(), false),
        "bAgiVit" => return ("AGI and VIT".into(), false),
        "bAgiDexStr" => return ("STR, AGI and DEX".into(), false),
        "bAtk" | "bBaseAtk" => return ("ATK".into(), false),
        "bCastrate" | "bVariableCastrate" => return ("Variable cast time".into(), true),
        "bDelayrate" => return ("After-cast delay".into(), true),
        "bHPrecovRate" => return ("Natural HP recovery".into(), true),
        "bSPrecovRate" => return ("Natural SP recovery".into(), true),
        "bSpeedRate" | "bSpeedAddRate" => return ("Movement speed".into(), true),
        _ => {}
    }
    let l = stat.label();
    match l.strip_suffix(" %") {
        Some(t) => (t.to_string(), true),
        None => (l.to_string(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(s: &str) -> Vec<String> {
        lines(s, &NoNames)
    }

    #[test]
    fn plain_bonuses() {
        assert_eq!(l("bonus bStr,2; bonus bMaxHPrate,10; bonus bUseSPrate,-5;"), vec!["STR +2", "Max HP +10%", "SP cost -5%"]);
        assert_eq!(l("bonus bDefEle,Ele_Ghost;"), vec!["Armor property: Ghost"]);
        assert_eq!(l("bonus bAtkRange,1; bonus bMaxAP,5;"), vec!["Attack range +1", "Max AP +5"]);
        assert!(l("").is_empty());
    }

    #[test]
    fn two_part_bonuses_read_as_kro_says_them() {
        assert_eq!(l("bonus2 bAddRace,RC_Demon,10;"), vec!["Increases physical damage against Demon race monsters by 10%"]);
        assert_eq!(l("bonus2 bSubEle,Ele_Fire,-20;"), vec!["Increases damage taken from Fire property attacks by 20%"]);
        assert_eq!(l("bonus2 bSubEle,Ele_Fire,20;"), vec!["Reduces damage taken from Fire property attacks by 20%"]);
        assert_eq!(l("bonus2 bAddSize,Size_Large,15;"), vec!["Increases physical damage against large size monsters by 15%"]);
        assert_eq!(l("bonus2 bResEff,Eff_Stun,5000;"), vec!["Resistance to Stun +50%"]);
        assert_eq!(l("bonus2 bAddEff,Eff_Stone,500;"), vec!["5% chance to inflict Stone Curse on the target when attacking"]);
        assert_eq!(l("bonus2 bHPDrainRate,50,5;"), vec!["5% chance to gain 5% of the damage dealt as HP"]);
        assert_eq!(l("bonus2 bSkillAtk,\"MG_FIREBOLT\",20;"), vec!["Increases Firebolt damage by 20%"]);
        assert_eq!(l("bonus2 bAddRace2,RC2_Goblin,50;"), vec!["Increases damage against Goblin monsters by 50%"]);
    }

    #[test]
    fn autospells_say_their_chance_level_and_trigger() {
        assert_eq!(l("bonus3 bAutoSpell,\"MG_FIREBOLT\",3,100;"), vec!["10% chance to cast Lv 3 Firebolt when attacking"]);
        assert_eq!(l("bonus3 bAutoSpellWhenHit,\"AL_HEAL\",1,50;"), vec!["5% chance to cast Lv 1 Heal when hit"]);
        assert_eq!(
            l("bonus5 bAutoSpell,\"MG_COLDBOLT\",5,50,BF_MAGIC,1;"),
            vec!["5% chance to cast Lv 5 Coldbolt on magic attacks"]
        );
        assert_eq!(
            l("bonus4 bAutoSpellOnSkill,\"SM_BASH\",\"SM_PROVOKE\",3,200;"),
            vec!["20% chance to cast Lv 3 Provoke when using Bash"]
        );
        assert_eq!(
            l("autobonus \"{ bonus bAtkRate,10; bonus bCritical,5; }\",10,5000,BF_WEAPON,\"{ specialeffect2 EF_POTION_BERSERK; }\";"),
            vec!["1% chance on physical attacks: ATK +10%; CRIT +5 for 5 s"]
        );
        assert_eq!(l("autobonus3 \"{ bonus bAspdRate,10; }\",1000,10000,\"SM_BASH\";"), vec!["100% chance when using Bash: ASPD +10% for 10 s"]);
        assert_eq!(l("bonus_script \"{ bonus bStr,5; }\",60000;"), vec!["For 1 min: STR +5"]);
    }

    #[test]
    fn values_that_scale() {
        assert_eq!(l("bonus bAtk,getrefine()*2;"), vec!["ATK +2 per refine"]);
        assert_eq!(l("bonus bMatk,(getrefine()/2)*5;"), vec!["MATK +5 per 2 refines"]);
        assert_eq!(l(".@r = getrefine(); bonus bLuk,3+.@r;"), vec!["LUK +3, +1 per refine"]);
        assert_eq!(l("bonus bStr,readparam(bStr)/10;"), vec!["STR +1 per 10 base STR"]);
        assert_eq!(l("bonus bAtk,10*(BaseLevel/10);"), vec!["ATK +10 per 10 base levels"]);
        assert_eq!(
            l(".@r = getequiprefinerycnt(EQI_HAND_R); bonus2 bAddRace,RC_All,2*(.@r/3);"),
            vec!["Increases physical damage against all monsters by 2% per 3 refines of the weapon"]
        );
        assert_eq!(
            l("bonus bAspdRate,(readparam(bAgi)+readparam(bVit))/18;"),
            vec!["ASPD +1% per 18 base AGI and VIT combined"]
        );
    }

    #[test]
    fn conditions_read() {
        assert_eq!(
            l("bonus bAtkRate,5;\nif (getrefine() >= 7) {\n  bonus bAtkRate,5;\n  bonus bCritical,3;\n}"),
            vec!["ATK +5%", "Refine +7 or higher: ATK +5%", "Refine +7 or higher: CRIT +3"]
        );
        assert_eq!(l("if (getrefine()>8) bonus bDex,2;"), vec!["Refine +9 or higher: DEX +2"]);
        assert_eq!(
            l("if (BaseLevel >= 90) { bonus bVit,1; } else { bonus bVit,2; }"),
            vec!["Base level 90 or higher: VIT +1", "Base level below 90: VIT +2"]
        );
        assert_eq!(
            l("if (eaclass()&EAJL_THIRD && BaseJob == Job_Wizard) bonus bMatkRate,5;"),
            vec!["As a Wizard (third job): MATK +5%"]
        );
        assert_eq!(l("if (BaseJob == Job_Assassin) bonus bCritical,5; else if (BaseJob == Job_Knight) bonus bHit,5;"), vec![
            "As an Assassin: CRIT +5",
            "Not as an Assassin, as a Knight: HIT +5"
        ]);
        assert_eq!(l("if (getskilllv(\"AL_HEAL\") == 10) bonus bHealPower,10;"), vec!["With Heal Lv 10: Heal power +10%"]);
        assert_eq!(l("if (readparam(bStr)>=90) bonus bBaseAtk,20;"), vec!["Base STR 90 or higher: ATK +20"]);
        assert_eq!(
            l(".@g = getenchantgrade(); if (.@g >= ENCHANTGRADE_C) bonus bAtkRate,3;"),
            vec!["Enchant grade C or higher: ATK +3%"]
        );
        assert_eq!(
            l(".@r = getequiprefinerycnt(EQI_HEAD_TOP)+getequiprefinerycnt(EQI_GARMENT);\nif (.@r >= 18) {\n bonus bFlee2,10;\n}"),
            vec!["Upper headgear and garment refined +18 or higher in total: Perfect dodge +10"]
        );
    }

    #[test]
    fn nested_bounds_on_one_quantity_merge() {
        assert_eq!(
            l("if (getrefine() >= 7) { if (getrefine() >= 9) bonus bAtk,10; else bonus bAtk,5; }"),
            vec!["Refine +9 or higher: ATK +10", "Refine +7 to +8: ATK +5"]
        );
        // rAthena reads `4 + (x >= 9) ? 2 : 0` as `(4 + (x >= 9)) ? 2 : 0`: always 2, as the server gives it
        assert_eq!(l(".@r = getrefine(); bonus bBaseAtk,4 + ( .@r >= 9 ) ? 2 : 0;"), vec!["ATK +2"]);
        // a sum with a conditional part: the base, and the part under its condition
        assert_eq!(l("bonus bLongAtkRate,3 + ((getrefine()>=7)?3:0);"), vec!["Ranged damage +3%", "Refine +7 or higher: Ranged damage +3%"]);
        assert_eq!(l("bonus bAtk,3*min(BaseLevel,195)/15;"), vec!["ATK +1 per 5 base levels (at most +39)"]);
    }

    #[test]
    fn switch_and_loops_over_arrays() {
        assert_eq!(
            l("switch (BaseJob) { case Job_Knight: bonus bStr,1; break; case Job_Priest: case Job_Monk: bonus bInt,1; break; default: bonus bLuk,1; }"),
            vec!["As a Knight: STR +1", "As a Priest or as a Monk: INT +1", "Not as a Knight, not as a Priest, not as a Monk: LUK +1"]
        );
        assert_eq!(
            l("setarray .@s$,\"AL_HEAL\",\"PR_SANCTUARY\"; for (.@i = 0; .@i < getarraysize(.@s$); .@i++) bonus2 bSkillHeal,.@s$[.@i],5;"),
            vec!["Increases healing of Heal by 5%", "Increases healing of Sanctuary by 5%"]
        );
    }

    #[test]
    fn usable_items_say_what_they_do() {
        assert_eq!(l("itemheal rand(45,65),0;"), vec!["Restores 45-65 HP"]);
        assert_eq!(l("percentheal 25,25;"), vec!["Restores 25% of HP and 25% of SP"]);
        assert_eq!(l("sc_start SC_ASPDPOTION0,1800000,0;"), vec!["Grants Attack speed up (Concentration) for 30 min"]);
        assert_eq!(l("sc_end SC_POISON; sc_end SC_SILENCE;"), vec!["Cures Poison", "Cures Silence"]);
        assert_eq!(l("getgroupitem(IG_GIFT_BOX);"), vec!["Contains a random item (Gift Box)"]);
        assert_eq!(l("itemskill \"AL_TELEPORT\",1;"), vec!["Casts Lv 1 Teleport"]);
    }

    #[test]
    fn what_is_not_read_shows_itself_in_words() {
        let (out, unread) = lines_counted("bonus bLuk,1; setfoo 1,2; bonus4 bWeird,1,2,3,4;", &NoNames);
        assert_eq!(out, vec!["LUK +1", "Effect: setfoo (1, 2)", "Weird: 1, 2, 3, 4"]);
        assert_eq!(unread, 2);
        assert!(!out.iter().any(|l| l.contains("Special effect")));
    }

    #[test]
    fn names_come_from_the_names() {
        struct N;
        impl Names for N {
            fn skill(&self, k: &str) -> Option<String> {
                (k == "MG_FIREBOLT").then(|| "Fire Bolt".into())
            }
            fn item(&self, k: &str) -> Option<String> {
                (k == "501").then(|| "Red Potion".into())
            }
            fn monster(&self, k: &str) -> Option<String> {
                (k == "1002").then(|| "Poring".into())
            }
        }
        assert_eq!(lines("bonus3 bAutoSpell,\"MG_FIREBOLT\",3,100;", &N), vec!["10% chance to cast Lv 3 Fire Bolt when attacking"]);
        assert_eq!(lines("bonus2 bAddItemHealRate,501,50;", &N), vec!["Increases HP recovered by Red Potion by 50%"]);
        assert_eq!(lines("bonus2 bAddDamageClass,1002,10;", &N), vec!["Increases physical damage against Poring by 10%"]);
    }

    #[test]
    fn special_lines_leave_out_the_plain_stats() {
        assert_eq!(special_lines("bonus bStr,2; bonus2 bAddRace,RC_Demon,10;", &NoNames), vec!["Increases physical damage against Demon race monsters by 10%"]);
        assert!(special_lines("bonus bStr,2; bonus bMaxHP,100;", &NoNames).is_empty());
    }

    /// dx: every script of the server's item database and combos read; what is left unread is counted (printed with
    /// `--nocapture`) and must stay rare. Skipped when the server's db is not beside the client (CI without it)
    #[test]
    fn the_whole_item_db_reads_with_few_leftovers() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(dir) = here.ancestors().map(|p| p.join("upstream/server/db")).find(|p| p.join("re/item_db_equip.yml").exists()) else {
            return;
        };
        let mut scripts: Vec<(String, String)> = Vec::new();
        for f in ["re/item_db_equip.yml", "re/item_db_usable.yml", "re/item_db_etc.yml"] {
            for e in crate::item_db::parse_items(&std::fs::read_to_string(dir.join(f)).unwrap()) {
                if !e.script.trim().is_empty() {
                    scripts.push((format!("{} {}", e.id, e.name), e.script));
                }
            }
        }
        let items = scripts.len();
        for c in crate::journal::cards::parse_combos(&std::fs::read_to_string(dir.join("re/item_combos.yml")).unwrap()) {
            scripts.push((c.pieces.join("+"), c.script));
        }
        let (mut statements, mut left, mut scripts_left, mut special, mut vague) = (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut kinds: HashMap<String, usize> = HashMap::new();
        for (i, (what, s)) in scripts.iter().enumerate() {
            let (out, unread) = lines_counted(s, &NoNames);
            if std::env::var("DX_SAMPLE").is_ok() && i % 300 == 0 {
                println!("SAMPLE {what}: {out:?}");
            }
            statements += out.len();
            left += unread;
            if unread > 0 {
                scripts_left += 1;
                for l in leftovers(s) {
                    let k: String = l.split([' ', '(', ',']).take(2).collect::<Vec<_>>().join(" ");
                    *kinds.entry(k).or_default() += 1;
                }
                if std::env::var("DX_SHOW").is_ok() {
                    println!("{what}: {:?}", leftovers(s));
                }
            }
            special += out.iter().filter(|l| l.contains("Special effect")).count();
            for l in &out {
                if l.starts_with("If ") || l.contains(", if ") || l.contains("+(") || l.contains(" if ") {
                    vague += 1;
                    if std::env::var("DX_VAGUE").is_ok() {
                        println!("VAGUE {what}: {l}");
                    }
                }
            }
        }
        let mut k: Vec<_> = kinds.into_iter().collect();
        k.sort_by(|a, b| b.1.cmp(&a.1));
        println!(
            "dx leftovers: {} scripts ({items} items, {} combos), {statements} lines, {left} statements not read in {scripts_left} scripts; 'Special effect' {special}, vague {vague}",
            scripts.len(),
            scripts.len() - items
        );
        println!("top: {:?}", &k[..k.len().min(40)]);
        assert_eq!(special, 0);
        assert!(left * 200 < statements, "{left} of {statements} statements not read");
    }
}
