//! Expression language: parsing and evaluation.
use std::fmt;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Val { I(i32), F(f64), S(String) }
impl Default for Val { fn default() -> Self { Val::I(0) } }
impl Val {
    pub fn f(&self) -> f64 { match self { Val::I(i) => *i as f64, Val::F(f) => *f, Val::S(_) => 0.0 } }
    pub fn i(&self) -> i32 { match self { Val::I(i) => *i, Val::F(f) => *f as i32, Val::S(_) => 0 } }
    pub fn s(&self) -> String { match self { Val::S(s) => s.clone(), o => o.to_string() } }
    pub fn num(v: f64) -> Val { if v.fract() == 0.0 && v.abs() <= i32::MAX as f64 { Val::I(v as i32) } else { Val::F(v) } }
    pub fn parse(s: &str) -> Val {
        let s = s.trim();
        if let Some(h) = s.strip_prefix("0x").or(s.strip_prefix("0X")) { return Val::I(i64::from_str_radix(h, 16).unwrap_or(0) as i32); }
        if let Some(h) = s.strip_prefix("0b").or(s.strip_prefix("0B")) { return Val::I(i64::from_str_radix(h, 2).unwrap_or(0) as i32); }
        // The longest numeric prefix is accepted ("12abc" is 12).
        let mut end = 0; let (mut dot, mut exp) = (false, false); let b = s.as_bytes();
        while end < b.len() { let c = b[end]; match c {
            b'0'..=b'9' => {} b'+' | b'-' if end == 0 || matches!(b[end - 1], b'e' | b'E') => {}
            b'.' if !dot && !exp => dot = true, b'e' | b'E' if !exp && end > 0 && b.get(end + 1).is_some_and(|n| n.is_ascii_digit() || *n == b'-' || *n == b'+') => exp = true, _ => break } end += 1; }
        if !dot && !exp { if let Ok(i) = s[..end].parse::<i32>() { return Val::I(i); } }
        let mut e = end; while e > 0 { if let Ok(f) = s[..e].parse::<f64>() { return Val::F(f); } e -= 1; }
        Val::I(0)
    }
    pub fn cmp(&self, c: crate::model::Cmp, o: &Val) -> bool {
        use crate::model::Cmp::*; use std::cmp::Ordering as O;
        let r = match (self, o) { (Val::S(a), Val::S(b)) => a.cmp(b), (Val::S(_), _) | (_, Val::S(_)) => return c == Ne, _ => match self.f().partial_cmp(&o.f()) { Some(r) => r, None => return c == Ne } };
        match c { Eq => r == O::Equal, Ne => r != O::Equal, Le => r != O::Greater, Lt => r == O::Less, Ge => r != O::Less, Gt => r == O::Greater }
    }
}
impl fmt::Display for Val { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { match self { Val::I(i) => write!(f, "{i}"), Val::F(v) => write!(f, "{v}"), Val::S(s) => write!(f, "{s}") } } }
impl From<&str> for Val { fn from(s: &str) -> Self { Val::S(s.into()) } }
impl From<String> for Val { fn from(s: String) -> Self { Val::S(s) } }
impl From<f64> for Val { fn from(v: f64) -> Self { Val::num(v) } }
impl From<i32> for Val { fn from(v: i32) -> Self { Val::I(v) } }
impl From<bool> for Val { fn from(v: bool) -> Self { Val::I(v as i32) } }

#[derive(Clone, Debug, PartialEq)]
pub enum Ast { Lit(Val), Bin(Op, Box<Ast>, Box<Ast>), Neg(Box<Ast>), Not(Box<Ast>), Call(String, Vec<Ast>) }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op { Add, Sub, Mul, Div, Mod, Pow, And, Or, Xor }

#[derive(Clone, Debug, PartialEq)]
enum Tok { Num(Val), Str(String), Id(String), Sym(char) }

fn lex(s: &str) -> Result<Vec<(Tok, usize, usize)>, String> {
    let c: Vec<(usize, char)> = s.char_indices().collect(); let mut i = 0; let mut out = vec![];
    let end = |i: usize| c.get(i).map_or(s.len(), |x| x.0);
    while i < c.len() {
        let (st, ch) = c[i];
        if ch.is_whitespace() { i += 1; continue; }
        if ch == '"' {
            i += 1; let mut t = String::new();
            loop { match c.get(i) {
                None => return Err("Missing closing quote".into()),
                Some((_, '"')) => if c.get(i + 1).is_some_and(|x| x.1 == '"') { t.push('"'); i += 2 } else { i += 1; break },
                Some((_, x)) => { t.push(*x); i += 1 }
            } }
            out.push((Tok::Str(t), st, end(i)));
        } else if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|x| x.1.is_ascii_digit())) {
            let radix = ch == '0' && c.get(i + 1).is_some_and(|x| "xXbB".contains(x.1)); let j = i; i += 1;
            while let Some((_, x)) = c.get(i) {
                if x.is_ascii_alphanumeric() && (radix || x.is_ascii_digit() || *x == 'e' || *x == 'E') || (*x == '.' && !radix) || (!radix && (*x == '-' || *x == '+') && matches!(c[i - 1].1, 'e' | 'E')) { i += 1 } else { break }
            }
            let t = &s[c[j].0..end(i)];
            let v = if radix { Val::parse(t) } else if let Ok(v) = t.parse::<i32>() { Val::I(v) } else { Val::F(t.parse().map_err(|_| format!("Invalid number: {t}"))?) };
            out.push((Tok::Num(v), st, end(i)));
        } else if ch.is_alphabetic() || ch == '_' {
            while c.get(i).is_some_and(|x| x.1.is_alphanumeric() || x.1 == '_' || x.1 == '$') { i += 1 }
            out.push((Tok::Id(s[st..end(i)].into()), st, end(i)));
        } else if "+-*/(),^".contains(ch) { i += 1; out.push((Tok::Sym(ch), st, end(i))); }
        else { return Err(format!("Unexpected symbol '{ch}'")); }
    }
    Ok(out)
}
struct P { t: Vec<Tok>, i: usize, depth: usize }
impl P {
    fn sym(&mut self, c: char) -> bool { if self.t.get(self.i) == Some(&Tok::Sym(c)) { self.i += 1; true } else { false } }
    fn op(&self) -> Option<(Op, u8)> {
        Some(match self.t.get(self.i)? {
            Tok::Sym('+') => (Op::Add, 4), Tok::Sym('-') => (Op::Sub, 4), Tok::Sym('*') => (Op::Mul, 5), Tok::Sym('/') => (Op::Div, 5), Tok::Sym('^') => (Op::Pow, 6),
            Tok::Id(s) => match s.to_ascii_lowercase().as_str() { "mod" => (Op::Mod, 5), "pow" => (Op::Pow, 6), "and" => (Op::And, 3), "or" => (Op::Or, 1), "xor" => (Op::Xor, 2), _ => return None },
            _ => return None,
        })
    }
    fn expr(&mut self, min: u8) -> Result<Ast, String> {
        self.depth += 1; if self.depth > 200 { return Err("Expression is nested too deeply".into()); }
        let mut l = self.unary()?;
        while let Some((o, p)) = self.op() { if p < min { break; } self.i += 1; let r = self.expr(p + 1)?; l = Ast::Bin(o, Box::new(l), Box::new(r)); }
        self.depth -= 1; Ok(l)
    }
    fn unary(&mut self) -> Result<Ast, String> {
        if self.sym('-') { let e = self.expr(6)?; return Ok(match e { Ast::Lit(Val::I(i)) => Ast::Lit(Val::I(i.wrapping_neg())), Ast::Lit(Val::F(f)) => Ast::Lit(Val::F(-f)), e => Ast::Neg(Box::new(e)) }); }
        if self.sym('+') { return self.unary(); }
        if matches!(self.t.get(self.i), Some(Tok::Id(s)) if s.eq_ignore_ascii_case("not")) { self.i += 1; return Ok(Ast::Not(Box::new(self.expr(6)?))); }
        if self.sym('(') { let e = self.expr(0)?; return if self.sym(')') { Ok(e) } else { Err("Missing ')'".into()) }; }
        let t = self.t.get(self.i).cloned().ok_or("Incomplete expression")?; self.i += 1;
        match t {
            Tok::Num(v) => Ok(Ast::Lit(v)), Tok::Str(s) => Ok(Ast::Lit(Val::S(s))),
            Tok::Id(n) => { let mut a = vec![]; if self.sym('(') && !self.sym(')') { loop { a.push(self.expr(0)?); if self.sym(')') { break } if !self.sym(',') { return Err("Missing ',' or ')'".into()) } } } Ok(Ast::Call(n, a)) }
            Tok::Sym(c) => Err(format!("Unexpected '{c}'")),
        }
    }
}
pub fn parse(s: &str) -> Result<Ast, String> {
    let mut p = P { t: lex(s)?.into_iter().map(|t| t.0).collect(), i: 0, depth: 0 };
    let e = p.expr(0)?; if p.i < p.t.len() { return Err("Unexpected text at the end".into()); } Ok(e)
}
/// Renames an object where it appears as the first argument of a call.
pub fn rename_object(s: &str, old: &str, new: &str) -> String { map_object_names(s, &|n| (n == old).then(|| new.into())) }
/// Like `rename_object`, with a function that returns the new name of each object to rename.
pub fn map_object_names(s: &str, map: &dyn Fn(&str) -> Option<String>) -> String {
    let Ok(t) = lex(s) else { return s.into() }; let mut out = String::new(); let mut last = 0;
    for i in 2..t.len() { if let (Tok::Id(f), Tok::Sym('('), Tok::Str(o)) = (&t[i - 2].0, &t[i - 1].0, &t[i].0) {
        if crate::catalog::is_object_expr(f) { if let Some(new) = map(o) { out += &s[last..t[i].1]; out += &format!("\"{}\"", new.replace('"', "\"\"")); last = t[i].2; } }
    } }
    out + &s[last..]
}

pub trait Env { fn call(&mut self, name: &str, args: &[Ast]) -> Val; }
pub fn eval(a: &Ast, e: &mut dyn Env) -> Val {
    match a {
        Ast::Lit(v) => v.clone(),
        Ast::Neg(x) => match eval(x, e) { Val::I(i) => Val::I(i.wrapping_neg()), v => Val::F(-v.f()) },
        Ast::Not(x) => Val::I(!eval(x, e).i()),
        Ast::Call(n, args) => e.call(n, args),
        Ast::Bin(o, l, r) => { let (l, r) = (eval(l, e), eval(r, e)); bin(*o, l, r) }
    }
}
pub fn bin(o: Op, l: Val, r: Val) -> Val {
    if let (Op::Add, true) = (o, matches!(l, Val::S(_)) || matches!(r, Val::S(_))) { return Val::S(l.s() + &r.s()); }
    let ints = if let (Val::I(a), Val::I(b)) = (&l, &r) { Some((*a, *b)) } else { None };
    match (o, ints) {
        (Op::And, _) => Val::I(l.i() & r.i()), (Op::Or, _) => Val::I(l.i() | r.i()), (Op::Xor, _) => Val::I(l.i() ^ r.i()),
        (Op::Add, Some((a, b))) => Val::I(a.wrapping_add(b)), (Op::Sub, Some((a, b))) => Val::I(a.wrapping_sub(b)), (Op::Mul, Some((a, b))) => Val::I(a.wrapping_mul(b)),
        (Op::Div, Some((a, b))) => Val::I(if b == 0 { 0 } else { a.wrapping_div(b) }), (Op::Mod, Some((a, b))) => Val::I(if b == 0 { 0 } else { a.wrapping_rem(b) }),
        (Op::Pow, Some((a, b))) if b >= 0 => { let v = (a as f64).powi(b); if v.abs() <= i32::MAX as f64 { Val::I(v as i32) } else { Val::F(v) } }
        (Op::Add, _) => Val::F(l.f() + r.f()), (Op::Sub, _) => Val::F(l.f() - r.f()), (Op::Mul, _) => Val::F(l.f() * r.f()),
        (Op::Div, _) => Val::F(if r.f() == 0.0 { 0.0 } else { l.f() / r.f() }), (Op::Mod, _) => Val::F(if r.f() == 0.0 { 0.0 } else { l.f() % r.f() }), (Op::Pow, _) => Val::F(l.f().powf(r.f())),
    }
}

/// General stateless functions. Name, arguments, description.
pub const FUNCS: &[(&str, &str, &str)] = &[
    ("Abs", "n", "Absolute value"), ("Int", "n", "Integer part"), ("Round", "n", "Round to nearest"), ("Floor", "n", "Round down"), ("Ceil", "n", "Round up"), ("Sign", "n", "Sign (-1, 0, 1)"),
    ("Min", "a,b", "Smaller of two values"), ("Max", "a,b", "Larger of two values"), ("Range", "v,min,max", "Clamps a value to a range"), ("Sqr", "n", "Square root"), ("Exp", "n", "Exponential"), ("Ln", "n", "Natural logarithm"), ("Log", "n", "Base-10 logarithm"),
    ("Sin", "degrees", "Sine"), ("Cos", "degrees", "Cosine"), ("Tan", "degrees", "Tangent"), ("ASin", "n", "Arcsine in degrees"), ("ACos", "n", "Arccosine in degrees"), ("ATan", "n", "Arctangent in degrees"), ("ATan2", "y,x", "Two-argument arctangent"), ("Pi", "", "The number pi"),
    ("VAngle", "dx,dy", "Angle of an on-screen vector"), ("Angle", "x1,y1,x2,y2", "Angle between two points"), ("Distance", "x1,y1,x2,y2", "Distance between two points"),
    ("RGB", "r,g,b", "Color from its components"), ("GetRed", "color", "Red component of a color"), ("GetGreen", "color", "Green component of a color"), ("GetBlue", "color", "Blue component of a color"),
    ("Val", "text$", "Converts text to a number"), ("Str$", "n", "Converts a number to text"), ("FloatToString$", "n,digits,decimals", "Number in a fixed format"), ("Hex$", "n", "Hexadecimal text"), ("Bin$", "n", "Binary text"), ("Chr$", "code", "Character from its code"), ("Asc", "text$", "Code of the first character"),
    ("Len", "text$", "Length"), ("Left$", "text$,n", "First characters"), ("Right$", "text$,n", "Last characters"), ("Mid$", "text$,start,n", "Part of a text (start at 0)"), ("Upper$", "text$", "Uppercase"), ("Lower$", "text$", "Lowercase"), ("Trim$", "text$", "Trims surrounding spaces"),
    ("Find", "text$,search$,from", "Position or -1"), ("ReverseFind", "text$,search$,from", "Last position or -1"), ("Replace$", "text$,search$,replacement$", "Replaces text"), ("NewLine$", "", "Line break"), ("StringToken$", "text$,separators$,n", "Element n of a delimited text"), ("TokenCount", "text$,separators$", "Number of elements"),
    ("PadLeft$", "text$,length,fill$", "Pads on the left up to the length"), ("PadRight$", "text$,length,fill$", "Pads on the right up to the length"), ("Capitalize$", "text$", "Capitalizes the first letter of each word"), ("WordCount", "text$", "Number of words"),
    ("Contains", "text$,search$", "1 if it contains it"), ("StartsWith", "text$,prefix$", "1 if it starts with it"), ("EndsWith", "text$,suffix$", "1 if it ends with it"), ("IsNumber", "text$", "1 if it is a number"),
    ("FormatTime$", "ms", "Time as mm:ss or h:mm:ss"), ("Thousands$", "n", "Integer with thousands separator"), ("Wrap", "v,min,max", "Wraps around within the range"), ("Snap", "v,step", "Snaps to the nearest multiple"), ("Approach", "v,target,step", "Moves a value toward the target without overshooting"), ("Percent", "part,total", "Percentage from 0 to 100"),
    ("Gcd", "a,b", "Greatest common divisor"),
    ("Lcm", "a,b", "Least common multiple"),
    ("IsPrime", "n", "1 if it is a prime number"),
    ("IsEven", "n", "1 if it is even"),
    ("Factorial", "n", "Factorial"),
    ("Fibonacci", "n", "Fibonacci number n"),
    ("MapRange", "v,a,b,c,d", "Moves a value from range a..b to range c..d"),
    ("SmoothStep", "a,b,v", "Smooth 0..1 transition between a and b"),
    ("Lerp2", "a,b,t", "Blend of two values (t from 0 to 1)"),
    ("AngleDiff", "a,b", "Shortest turn from angle a to angle b"),
    ("Distance3", "x1,y1,z1,x2,y2,z2", "Distance between two 3D points"),
    ("Manhattan", "x1,y1,x2,y2", "Grid distance between two points"),
    ("Average", "a,b,c", "Average of the values"),
    ("Median3", "a,b,c", "Middle of three values"),
    ("Hypot", "a,b", "Length of a diagonal"),
    ("Frac", "n", "Decimal part"),
    ("Cbrt", "n", "Cube root"),
    ("PowerOf", "base,exp", "Base raised to a power"),
    ("LogBase", "n,base", "Logarithm in any base"),
    ("Ordinal$", "n", "1st, 2nd, 3rd..."),
    ("Roman$", "n", "Roman numeral"),
    ("Plural$", "n,word$", "Number followed by the word, plural if needed"),
    ("Reverse$", "text$", "Text backwards"),
    ("Repeat$", "text$,n", "Text repeated n times"),
    ("Count", "text$,search$", "Times a text appears"),
    ("Initials$", "text$", "First letter of each word"),
    ("Slug$", "text$", "Text safe for file names and links"),
    ("Caesar$", "text$,shift", "Shifts the letters (simple cipher)"),
    ("Base64$", "text$", "Encode as Base64"),
    ("UnBase64$", "text$", "Decode Base64"),
    ("UrlEncode$", "text$", "Text for a web address"),
    ("Levenshtein", "a$,b$", "Number of edits between two texts"),
    ("Similarity", "a$,b$", "Similarity from 0 to 100"),
    ("Vowels", "text$", "Number of vowels"),
    ("IsPalindrome", "text$", "1 if it reads the same backwards"),
    ("Center$", "text$,length,fill$", "Centers a text up to the length"),
    ("Truncate$", "text$,n", "Cuts long text and adds ..."),
    ("Line$", "text$,n", "Line n of a text (from 1)"),
    ("LineCount", "text$", "Number of lines"),
    ("HSV", "h,s,v", "Color from hue (0-360), saturation and value (0-100)"),
    ("GetHue", "color", "Hue of a color"),
    ("BlendColor", "a,b,t", "Mix of two colors (t from 0 to 100)"),
    ("Lighten", "color,percent", "Lighter color"),
    ("Darken", "color,percent", "Darker color"),
    ("Invert", "color", "Opposite color"),
    ("Gray", "color", "Grayscale version"),
    ("HexColor$", "color", "Color as #RRGGBB"),
    ("FromHex", "text$", "Color from #RRGGBB"),
    ("IsLeapYear", "year", "1 if the year is a leap year"),
    ("DaysInMonth", "year,month", "Days of a month"),
    ("Weekday$", "year,month,day", "Name of the day of the week"),
    ("DaysBetween", "y1,m1,d1,y2,m2,d2", "Days between two dates"),
    ("ToFahrenheit", "c", "Celsius to Fahrenheit"),
    ("ToCelsius", "f", "Fahrenheit to Celsius"),
    ("ToMiles", "km", "Kilometers to miles"),
    ("ToKm", "miles", "Miles to kilometers"),
    ("FileSize$", "bytes", "Readable size (KB, MB...)"),
    ("Compact$", "n", "Short number (1.5K, 2M)"),
    ("Triangle", "t", "Triangle wave -1..1, period 360"),
    ("Square", "t", "Square wave -1..1, period 360"),
    ("Noise", "x", "Smooth random value 0..1"),
    ("Noise2", "x,y", "Smooth 2D random value 0..1"),
    ("Hash", "text$", "Stable number from a text"),
];
pub fn rgb(c: i32) -> [u8; 3] { [c as u8, (c >> 8) as u8, (c >> 16) as u8] }
pub fn from_rgb(c: [u8; 3]) -> i32 { c[0] as i32 | (c[1] as i32) << 8 | (c[2] as i32) << 16 }
pub fn vangle(dx: f64, dy: f64) -> f64 { if dx == 0.0 && dy == 0.0 { 0.0 } else { (-dy).atan2(dx).to_degrees().rem_euclid(360.0) } }
fn find(h: &str, n: &str, from: i32, rev: bool) -> i32 {
    let (h, n): (Vec<char>, Vec<char>) = (h.chars().collect(), n.chars().collect());
    if n.is_empty() || n.len() > h.len() { return -1; } let last = h.len() - n.len();
    let hit = |i: &usize| h[*i..*i + n.len()] == n[..]; let f = from.max(0) as usize;
    (if rev { if from < 0 { None } else { (0..=last.min(f)).rev().find(hit) } } else { (f..=last).find(hit) }).map_or(-1, |i| i as i32)
}
pub fn tokens<'a>(s: &'a str, d: &str) -> Vec<&'a str> { if d.is_empty() { vec![s] } else { s.split(|c| d.contains(c)).collect() } }

pub fn pure(name: &str, a: &[Val]) -> Option<Val> {
    let z = Val::I(0); let g = |i: usize| a.get(i).unwrap_or(&z); let f = |i| g(i).f(); let n = |i: usize| g(i).i(); let s = |i: usize| if i < a.len() { g(i).s() } else { String::new() };
    let u = |i: usize| g(i).i().max(0) as usize; let keep = |v: f64| if matches!(g(0), Val::I(_)) { Val::num(v) } else { Val::F(v) };
    Some(match name {
        "Abs" => keep(f(0).abs()), "Int" => Val::num(f(0).trunc()), "Round" => Val::num(f(0).round()), "Floor" => Val::num(f(0).floor()), "Ceil" => Val::num(f(0).ceil()), "Sign" => Val::I(if f(0) > 0.0 { 1 } else if f(0) < 0.0 { -1 } else { 0 }),
        "Min" => if f(0) <= f(1) { g(0).clone() } else { g(1).clone() }, "Max" => if f(0) >= f(1) { g(0).clone() } else { g(1).clone() },
        "Range" => if f(0) < f(1) { g(1).clone() } else if f(0) > f(2) { g(2).clone() } else { g(0).clone() },
        "Sqr" => Val::F(f(0).max(0.0).sqrt()), "Exp" => Val::F(f(0).exp()), "Ln" => Val::F(if f(0) > 0.0 { f(0).ln() } else { 0.0 }), "Log" => Val::F(if f(0) > 0.0 { f(0).log10() } else { 0.0 }),
        "Sin" => Val::F(f(0).to_radians().sin()), "Cos" => Val::F(f(0).to_radians().cos()), "Tan" => Val::F(f(0).to_radians().tan()),
        "ASin" => Val::F(f(0).clamp(-1.0, 1.0).asin().to_degrees()), "ACos" => Val::F(f(0).clamp(-1.0, 1.0).acos().to_degrees()), "ATan" => Val::F(f(0).atan().to_degrees()), "ATan2" => Val::F(f(0).atan2(f(1)).to_degrees()), "Pi" => Val::F(std::f64::consts::PI),
        "VAngle" => Val::F(vangle(f(0), f(1))), "Angle" => Val::F(vangle(f(2) - f(0), f(3) - f(1))), "Distance" => Val::F((f(2) - f(0)).hypot(f(3) - f(1))),
        "RGB" => Val::I(from_rgb([n(0) as u8, n(1) as u8, n(2) as u8])), "GetRed" => Val::I(rgb(n(0))[0] as i32), "GetGreen" => Val::I(rgb(n(0))[1] as i32), "GetBlue" => Val::I(rgb(n(0))[2] as i32),
        "Val" => Val::parse(&s(0)), "Str$" => Val::S(s(0)), "Hex$" => Val::S(format!("0x{:X}", n(0))), "Bin$" => Val::S(format!("0b{:b}", n(0))),
        "FloatToString$" => { let w = u(1).min(64); if a.len() > 2 && n(2) >= 0 { let t = format!("{:.*}", u(2).min(30), f(0)); Val::S(t) } else { let v = f(0); if v == 0.0 || w == 0 { Val::S("0".into()) } else { let d = (w as i32 - 1 - v.abs().log10().floor() as i32).clamp(0, 30) as usize; Val::S(format!("{v:.d$}")) } } }
        "Chr$" => Val::S(char::from_u32(n(0) as u32).map(String::from).unwrap_or_default()), "Asc" => Val::I(s(0).chars().next().map_or(0, |c| c as i32)), "Len" => Val::I(s(0).chars().count() as i32),
        "Left$" => Val::S(s(0).chars().take(u(1)).collect()), "Right$" => { let t = s(0); let l = t.chars().count(); Val::S(t.chars().skip(l.saturating_sub(u(1))).collect()) } "Mid$" => Val::S(s(0).chars().skip(u(1)).take(u(2)).collect()),
        "Upper$" => Val::S(s(0).to_uppercase()), "Lower$" => Val::S(s(0).to_lowercase()), "Trim$" => Val::S(s(0).trim().into()),
        "Find" => Val::I(find(&s(0), &s(1), n(2), false)), "ReverseFind" => Val::I(find(&s(0), &s(1), if a.len() > 2 { n(2) } else { i32::MAX }, true)), "Replace$" => { let b = s(1); Val::S(if b.is_empty() { s(0) } else { s(0).replace(&b, &s(2)) }) }
        "NewLine$" => Val::S("\r\n".into()), "StringToken$" => Val::S(tokens(&s(0), &s(1)).get(u(2)).unwrap_or(&"").to_string()), "TokenCount" => Val::I(tokens(&s(0), &s(1)).len() as i32),
        "PadLeft$" | "PadRight$" => { let t = s(0); let fill = s(2).chars().next().unwrap_or(' '); let add: String = std::iter::repeat(fill).take(u(1).min(4096).saturating_sub(t.chars().count())).collect(); Val::S(if name == "PadLeft$" { add + &t } else { t + &add }) }
        "Capitalize$" => { let mut start = true; Val::S(s(0).chars().map(|c| { let r: String = if start { c.to_uppercase().collect() } else { c.to_string() }; start = c.is_whitespace(); r }).collect()) }
        "WordCount" => Val::I(s(0).split_whitespace().count() as i32), "Contains" => s(0).contains(&s(1)).into(), "StartsWith" => s(0).starts_with(&s(1)).into(), "EndsWith" => s(0).ends_with(&s(1)).into(),
        "IsNumber" => s(0).trim().parse::<f64>().is_ok_and(f64::is_finite).into(),
        "FormatTime$" => { let t = (f(0).max(0.0) / 1000.0) as u64; Val::S(if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{:02}:{:02}", t / 60, t % 60) }) }
        "Thousands$" => { let v = f(0).round() as i64; let d = v.unsigned_abs().to_string(); let mut o = String::new(); for (i, c) in d.chars().enumerate() { if i > 0 && (d.len() - i) % 3 == 0 { o.push('.'); } o.push(c); } Val::S(if v < 0 { format!("-{o}") } else { o }) }
        "Wrap" => { let (v, lo, hi) = (f(0), f(1), f(2)); Val::num(if hi > lo { lo + (v - lo).rem_euclid(hi - lo) } else { lo }) }
        "Snap" => { let st = f(1).abs(); Val::num(if st > 0.0 { (f(0) / st).round() * st } else { f(0) }) }
        "Approach" => { let (v, to, st) = (f(0), f(1), f(2).abs()); Val::num(if v < to { (v + st).min(to) } else { (v - st).max(to) }) }
        "Percent" => Val::num(if f(1) != 0.0 { f(0) * 100.0 / f(1) } else { 0.0 }),
        _ => return more(name, a),
    })
}
mod more;
use more::more; pub(crate) use more::noise;

#[cfg(test)]
mod tests {
    use super::*;
    struct E; impl Env for E { fn call(&mut self, n: &str, a: &[Ast]) -> Val { let v: Vec<_> = a.iter().map(|x| eval(x, self)).collect(); pure(n, &v).unwrap_or_default() } }
    fn ev(s: &str) -> Val { eval(&parse(s).unwrap(), &mut E) }
    #[test] fn arithmetic() {
        assert_eq!(ev("1+2*3"), Val::I(7)); assert_eq!(ev("7/2"), Val::I(3)); assert_eq!(ev("7/2.0"), Val::F(3.5)); assert_eq!(ev("5/0"), Val::I(0)); assert_eq!(ev("-2 pow 2"), Val::I(-4));
        assert_eq!(ev("10 mod 4 + 1"), Val::I(3)); assert_eq!(ev("0xFF and 15"), Val::I(15)); assert_eq!(ev("10-3-2"), Val::I(5)); assert_eq!(ev("2147483647+1"), Val::I(i32::MIN));
    }
    #[test] fn strings() {
        assert_eq!(ev("Mid$(\"Multimedia\",4,4)"), Val::from("imed")); assert_eq!(ev("\"a\"\"b\"+Str$(3)"), Val::from("a\"b3")); assert_eq!(ev("Find(\"café\",\"é\",0)"), Val::I(3));
        assert_eq!(ev("ReverseFind(\"abab\",\"ab\",9)"), Val::I(2)); assert_eq!(ev("Val(\"12.5kg\")"), Val::F(12.5)); assert_eq!(ev("Right$(\"hello\",2)"), Val::from("lo")); assert_eq!(ev("FloatToString$(3.14159,3)"), Val::from("3.14"));
    }
    #[test] fn errors() { for s in ["", "1+", "(1", "\"a", "1 2", "Min(1", "#"] { assert!(parse(s).is_err(), "{s}"); } }
    #[test] fn renaming() { assert_eq!(rename_object("X(\"A\")+Len(\"A\")", "A", "Bé"), "X(\"Bé\")+Len(\"A\")"); }
}
