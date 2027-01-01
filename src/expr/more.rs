//! Second batch of built-in functions: numbers, text, colors, dates and noise.
use super::{from_rgb, rgb, Val};
use base64::Engine;
use chrono::{Datelike, NaiveDate};

fn gcd(a: i64, b: i64) -> i64 { if b == 0 { a.abs() } else { gcd(b, a % b) } }
fn roman(mut n: i64) -> String { if !(1..=3999).contains(&n) { return n.to_string(); } let mut o = String::new(); for (v, s) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] { while n >= v { o += s; n -= v; } } o }
fn distance(a: &str, b: &str) -> usize { let (a, b): (Vec<char>, Vec<char>) = (a.chars().take(2000).collect(), b.chars().take(2000).collect()); let mut row: Vec<usize> = (0..=b.len()).collect(); for (i, x) in a.iter().enumerate() { let mut prev = row[0]; row[0] = i + 1; for (j, y) in b.iter().enumerate() { let cur = row[j + 1]; row[j + 1] = (prev + (x != y) as usize).min(cur + 1).min(row[j] + 1); prev = cur; } } row[b.len()] }
fn hsv(h: f64, s: f64, v: f64) -> [u8; 3] { let (h, s, v) = (h.rem_euclid(360.0) / 60.0, s.clamp(0.0, 100.0) / 100.0, v.clamp(0.0, 100.0) / 100.0); let c = v * s; let x = c * (1.0 - (h % 2.0 - 1.0).abs()); let (r, g, b) = match h as i32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) }; [r, g, b].map(|k| ((k + v - c) * 255.0).round() as u8) }
fn hue(c: [u8; 3]) -> f64 { let [r, g, b] = c.map(|k| k as f64); let (hi, lo) = (r.max(g).max(b), r.min(g).min(b)); if hi == lo { return 0.0; } let d = hi - lo; (60.0 * if hi == r { (g - b) / d } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 }).rem_euclid(360.0) }
fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] { let t = t.clamp(0.0, 1.0); [0, 1, 2].map(|k| (a[k] as f64 + (b[k] as f64 - a[k] as f64) * t).round() as u8) }
fn lattice(x: i64, y: i64) -> f64 { let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F); h ^= h >> 29; h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9); h ^= h >> 32; (h & 0xFF_FFFF) as f64 / 0xFF_FFFF as f64 }
/// Smooth value noise between 0 and 1.
pub(crate) fn noise(x: f64, y: f64) -> f64 { let (ix, iy) = (x.floor(), y.floor()); let (fx, fy) = (x - ix, y - iy); let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy)); let (ix, iy) = (ix as i64, iy as i64); let l = |a: f64, b: f64, t: f64| a + (b - a) * t; l(l(lattice(ix, iy), lattice(ix.wrapping_add(1), iy), sx), l(lattice(ix, iy.wrapping_add(1)), lattice(ix.wrapping_add(1), iy.wrapping_add(1)), sx), sy) }
fn date(y: i32, m: i32, d: i32) -> Option<NaiveDate> { NaiveDate::from_ymd_opt(y, m as u32, d as u32) }

pub(super) fn more(name: &str, a: &[Val]) -> Option<Val> {
    let z = Val::I(0); let g = |i: usize| a.get(i).unwrap_or(&z); let f = |i| g(i).f(); let n = |i: usize| g(i).i(); let s = |i: usize| if i < a.len() { g(i).s() } else { String::new() };
    let num = |v: f64| Val::num(if v.is_finite() { v } else { 0.0 }); let color = |c: [u8; 3]| Val::I(from_rgb(c)); let t = |x: String| Val::S(x); let flag = |b: bool| Val::I(b as i32);
    Some(match name {
        "Gcd" => num(gcd(n(0) as i64, n(1) as i64) as f64), "Lcm" => { let (x, y) = (n(0) as i64, n(1) as i64); num(if x == 0 || y == 0 { 0.0 } else { (x / gcd(x, y) * y).abs() as f64 }) }
        "IsPrime" => { let v = n(0) as i64; flag(v > 1 && (2..).take_while(|k| k * k <= v).all(|k| v % k != 0)) } "IsEven" => flag(n(0) % 2 == 0),
        "Factorial" => num((1..=n(0).clamp(0, 170)).map(|k| k as f64).product()), "Fibonacci" => { let mut p = (0.0f64, 1.0f64); for _ in 0..n(0).clamp(0, 1400) { p = (p.1, p.0 + p.1); } num(p.0) }
        "MapRange" => num(if f(2) == f(1) { f(3) } else { f(3) + (f(0) - f(1)) / (f(2) - f(1)) * (f(4) - f(3)) }),
        "SmoothStep" => { let k = if f(1) == f(0) { 0.0 } else { ((f(2) - f(0)) / (f(1) - f(0))).clamp(0.0, 1.0) }; num(k * k * (3.0 - 2.0 * k)) } "Lerp2" => num(f(0) + (f(1) - f(0)) * f(2)),
        "AngleDiff" => num((f(1) - f(0) + 180.0).rem_euclid(360.0) - 180.0), "Distance3" => num(((f(3) - f(0)).powi(2) + (f(4) - f(1)).powi(2) + (f(5) - f(2)).powi(2)).sqrt()), "Manhattan" => num((f(2) - f(0)).abs() + (f(3) - f(1)).abs()),
        "Average" => num(a.iter().map(Val::f).sum::<f64>() / a.len().max(1) as f64), "Median3" => num(f(0).max(f(1)).min(f(0).min(f(1)).max(f(2)))), "Hypot" => num(f(0).hypot(f(1))), "Frac" => num(f(0).fract()), "Cbrt" => num(f(0).cbrt()), "PowerOf" => num(f(0).powf(f(1))), "LogBase" => num(f(0).log(f(1))),
        "Ordinal$" => { let v = n(0); let e = match (v.unsigned_abs() % 100, v.unsigned_abs() % 10) { (11..=13, _) => "th", (_, 1) => "st", (_, 2) => "nd", (_, 3) => "rd", _ => "th" }; t(format!("{v}{e}")) }
        "Roman$" => t(roman(n(0) as i64)), "Plural$" => { let w = s(1); let many = if n(0) == 1 { "" } else if w.ends_with('s') || w.ends_with('x') { "es" } else { "s" }; t(format!("{} {w}{many}", s(0))) }
        "Reverse$" => t(s(0).chars().rev().collect()), "Repeat$" => { let v = s(0); t(v.repeat((n(1).max(0) as usize).min(100_000 / v.len().max(1)))) } "Count" => Val::I(if s(1).is_empty() { 0 } else { s(0).matches(&s(1)).count() as i32 }),
        "Initials$" => t(s(0).split_whitespace().filter_map(|w| w.chars().next()).collect::<String>().to_uppercase()),
        "Slug$" => t(s(0).to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")),
        "Caesar$" => { let k = n(1).rem_euclid(26) as u8; t(s(0).chars().map(|c| if c.is_ascii_alphabetic() { let b = if c.is_ascii_uppercase() { b'A' } else { b'a' }; ((c as u8 - b + k) % 26 + b) as char } else { c }).collect()) }
        "Base64$" => t(base64::engine::general_purpose::STANDARD.encode(s(0))), "UnBase64$" => t(base64::engine::general_purpose::STANDARD.decode(s(0).trim()).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default()),
        "UrlEncode$" => t(s(0).bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()),
        "Levenshtein" => Val::I(distance(&s(0), &s(1)) as i32), "Similarity" => { let l = s(0).chars().count().max(s(1).chars().count()); Val::I(if l == 0 { 100 } else { (100 - distance(&s(0), &s(1)) * 100 / l) as i32 }) }
        "Vowels" => Val::I(s(0).to_lowercase().chars().filter(|c| "aeiouáéíóúü".contains(*c)).count() as i32),
        "IsPalindrome" => { let v: Vec<char> = s(0).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect(); flag(!v.is_empty() && v.iter().eq(v.iter().rev())) }
        "Center$" => { let v = s(0); let fill = s(2).chars().next().unwrap_or(' '); let add = (n(1).clamp(0, 4096) as usize).saturating_sub(v.chars().count()); let pad = |k: usize| std::iter::repeat(fill).take(k).collect::<String>(); t(pad(add / 2) + &v + &pad(add - add / 2)) }
        "Truncate$" => { let v = s(0); let k = n(1).max(0) as usize; t(if v.chars().count() > k { v.chars().take(k).collect::<String>() + "..." } else { v }) }
        "Line$" => t(s(0).lines().nth((n(1).max(1) - 1) as usize).unwrap_or("").into()), "LineCount" => Val::I(s(0).lines().count() as i32),
        "HSV" => color(hsv(f(0), f(1), f(2))), "GetHue" => num(hue(rgb(n(0))).round()), "BlendColor" => color(mix(rgb(n(0)), rgb(n(1)), f(2) / 100.0)), "Lighten" => color(mix(rgb(n(0)), [255; 3], f(1) / 100.0)), "Darken" => color(mix(rgb(n(0)), [0; 3], f(1) / 100.0)),
        "Invert" => color(rgb(n(0)).map(|k| 255 - k)), "Gray" => { let c = rgb(n(0)); let v = (c[0] as f64 * 0.299 + c[1] as f64 * 0.587 + c[2] as f64 * 0.114).round() as u8; color([v; 3]) }
        "HexColor$" => { let c = rgb(n(0)); t(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])) } "FromHex" => { let v = u32::from_str_radix(s(0).trim().trim_start_matches('#'), 16).unwrap_or(0); color([(v >> 16) as u8, (v >> 8) as u8, v as u8]) }
        "IsLeapYear" => flag(date(n(0), 2, 29).is_some()), "DaysInMonth" => Val::I(date(n(0), n(1), 1).and_then(|d| Some((if n(1) == 12 { date(n(0).checked_add(1)?, 1, 1)? } else { date(n(0), n(1) + 1, 1)? } - d).num_days() as i32)).unwrap_or(0)),
        "Weekday$" => t(date(n(0), n(1), n(2)).map_or_else(String::new, |d| ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][d.weekday().num_days_from_monday() as usize].into())),
        "DaysBetween" => Val::I(date(n(0), n(1), n(2)).zip(date(n(3), n(4), n(5))).map_or(0, |(x, y)| (y - x).num_days() as i32)),
        "ToFahrenheit" => num(f(0) * 9.0 / 5.0 + 32.0), "ToCelsius" => num((f(0) - 32.0) * 5.0 / 9.0), "ToMiles" => num(f(0) / 1.609344), "ToKm" => num(f(0) * 1.609344),
        "FileSize$" => { let mut v = f(0).max(0.0); let mut u = 0; while v >= 1024.0 && u < 4 { v /= 1024.0; u += 1; } t(if u == 0 { format!("{v:.0} B") } else { format!("{v:.1} {}", ["B", "KB", "MB", "GB", "TB"][u]) }) }
        "Compact$" => { let v = f(0); let (d, u) = if v.abs() >= 1e9 { (1e9, "B") } else if v.abs() >= 1e6 { (1e6, "M") } else if v.abs() >= 1e3 { (1e3, "K") } else { (1.0, "") }; let x = format!("{:.1}", v / d); t(format!("{}{u}", x.trim_end_matches(".0"))) }
        "Triangle" => { let p = f(0).rem_euclid(360.0) / 90.0; num(if p < 1.0 { p } else if p < 3.0 { 2.0 - p } else { p - 4.0 }) } "Square" => Val::I(if f(0).rem_euclid(360.0) < 180.0 { 1 } else { -1 }),
        "Noise" => Val::F(noise(f(0), 0.5)), "Noise2" => Val::F(noise(f(0), f(1))), "Hash" => Val::I((s(0).bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) >> 1) as i32),
        _ => return None,
    })
}
