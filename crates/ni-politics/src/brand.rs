use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

type Pairs = Vec<(String, String)>;
#[derive(Deserialize)]
struct Book { families: BTreeMap<String, Vec<String>>, nouns: BTreeMap<String, Pairs>, kinds: BTreeMap<String, Pairs>, issues: BTreeMap<String, Pairs>, regional: Pairs, hues: BTreeMap<String, Vec<f64>>, simple: [[(String, String, String, String); 4]; 3], denied: Vec<String> }
#[derive(Deserialize)]
struct Cultures { countries: BTreeMap<String, BTreeMap<String, f64>>, nations: BTreeMap<String, BTreeMap<String, f64>>, continents: BTreeMap<String, BTreeMap<String, f64>>, #[serde(default)] denied: Vec<String> }
#[derive(Deserialize)]
struct Given { male: Vec<String>, last: Vec<String>, #[serde(default)] denied: Vec<String> }
struct Shelf { book: Book, cultures: Cultures }

fn shelf(d: &GameData) -> &'static Shelf {
    d.table(|d| {
        fn get<T: serde::de::DeserializeOwned>(d: &GameData, p: &str) -> T { serde_json::from_value(d.extra(p).unwrap_or_else(|| panic!("missing or broken file data/{p}"))).unwrap_or_else(|e| panic!("data/{p}: {e}")) }
        Shelf { book: get(d, "politics/names.json"), cultures: get(d, "people/cultures.json") }
    })
}
pub fn simple(d: &GameData) -> &'static [[(String, String, String, String); 4]; 3] { &shelf(d).book.simple }
pub fn family(d: &GameData, c: CountryId) -> &'static str {
    let s = shelf(d);
    let def = &d.countries[c.i()];
    let main = s.cultures.countries.get(&def.iso3).or_else(|| s.cultures.continents.get(&def.continent)).and_then(|m| m.iter().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0)))).map_or("english", |x| x.0.as_str());
    s.book.families.iter().find(|(_, v)| v.iter().any(|x| x == main)).map_or("english", |x| x.0.as_str())
}

pub fn stranger(d: &GameData, c: CountryId, rng: &mut Rng) -> String {
    let all = &shelf(d).cultures;
    let def = &d.countries[c.i()];
    let own = all.nations.get(&def.iso3);
    let mix = own.or_else(|| all.countries.get(&def.iso3)).or_else(|| all.continents.get(&def.continent));
    let culture = mix.and_then(|m| { let v: Vec<f64> = m.values().copied().collect(); m.keys().nth(rng.weighted(&v).unwrap_or(0)) }).map_or("english", String::as_str);
    let file = if own.is_some() { format!("people/names/nations/{culture}.json") } else { format!("people/names/{culture}.json") };
    let given: Given = serde_json::from_value(d.extra(&file).unwrap_or_else(|| panic!("missing data/{file}"))).unwrap_or_else(|e| panic!("data/{file}: {e}"));
    let form = |s: &str, l: &str| { let s = spelled(s, l); s.split_once('/').map_or(s, |x| x.0).to_string() };
    let mut name = String::new();
    for _ in 0..8 {
        let (a, b) = (&given.male[rng.below(given.male.len())], &given.last[rng.below(given.last.len())]);
        name = both(|l| format!("{} {}", form(a, l), form(b, l)));
        if !name.split('|').any(|x| all.denied.iter().chain(&given.denied).any(|d| d == x)) { break; }
    }
    name
}

pub struct Brand { pub pl: String, pub en: String, pub short: String, pub color: String }

pub fn wing(v: &Views, center: &Views) -> &'static str {
    if v[0] - center[0] < -0.2 { "left" } else if v[1] + v[2] - center[1] - center[2] > 0.25 { "right" } else { "centre" }
}
pub fn allowed(d: &GameData, name: &str) -> bool { !shelf(d).book.denied.iter().any(|x| x.eq_ignore_ascii_case(name.trim())) }

pub fn create(d: &GameData, co: &Country, kind: &str, issue: Option<&str>, region: Option<RegionId>, wing: &str, rng: &mut Rng) -> Brand {
    let book = &shelf(d).book;
    let p = &co.politics;
    let taken = |pl: &str| p.parties.iter().any(|q| q.name_pl == pl || q.former.iter().any(|f| f.1 == pl));
    let echo = |tail: &str| p.parties.iter().any(|q| q.name_pl.ends_with(tail));
    let topic = issue.and_then(|k| book.issues.get(k.trim_start_matches("issue.")));
    let nouns = &book.nouns[family(d, co.id)];
    let mut names: Pairs = vec![];
    if let Some(r) = region.filter(|_| kind == "regional") {
        let def = &d.regions[r.i()];
        let at = rng.below(book.regional.len());
        for i in 0..book.regional.len() { let (a, b) = &book.regional[(at + i) % book.regional.len()]; names.push((a.replace("{region}", &def.name_pl), b.replace("{region}", &def.name_en))); }
    }
    let tails = match kind { "issue" | "protest" | "spoiler" if topic.is_some() => topic, _ => None }.or_else(|| book.kinds.get(kind)).or_else(|| book.kinds.get(wing)).unwrap_or(&book.kinds["civic"]);
    for strict in [true, false] {
        if !strict && !names.is_empty() { break; }
        for pool in [tails, &book.kinds[wing], &book.kinds["civic"]] {
            let (a, b) = (rng.below(nouns.len()), rng.below(pool.len()));
            for j in 0..pool.len() { for i in 0..nouns.len() {
                let (n, t) = (&nouns[(a + i) % nouns.len()], &pool[(b + j) % pool.len()]);
                if strict && echo(&t.0) { continue; }
                names.push((format!("{} {}", n.0, t.0), format!("{} {}", n.1, t.1)));
            } }
        }
    }
    let (pl, en) = names.iter().find(|x| !taken(&x.0) && allowed(d, &x.0) && allowed(d, &x.1)).cloned().unwrap_or_else(|| { let (a, b) = &names[names.len() - 1]; let n = p.parties.len() + 1; (format!("{a} {n}"), format!("{b} {n}")) });
    Brand { short: short(p, &pl), color: color(p, book.hues.get(kind).or_else(|| book.hues.get(wing))), pl, en }
}
pub fn short(p: &Politics, name: &str) -> String {
    let plain = |c: char| match c.to_uppercase().next().unwrap_or(c) { 'Ą' => 'A', 'Ć' => 'C', 'Ę' => 'E', 'Ł' => 'L', 'Ń' => 'N', 'Ó' => 'O', 'Ś' => 'S', 'Ź' | 'Ż' => 'Z', x => x };
    let words: Vec<Vec<char>> = name.split(|c: char| !c.is_alphanumeric()).filter(|x| x.chars().count() > 1).map(|x| x.chars().map(plain).filter(char::is_ascii_alphanumeric).collect::<Vec<_>>()).filter(|x| !x.is_empty()).collect();
    let free = |s: &str| s.len() >= 2 && !p.parties.iter().any(|q| q.short == s);
    let first: String = words.iter().take(4).map(|x| x[0]).collect();
    if free(&first) { return first; }
    for w in words.iter().rev() { for ch in w.iter().skip(1) { let s = format!("{first}{ch}"); if free(&s) { return s; } } }
    (2..).map(|n| format!("{first}{n}")).find(|s| free(s)).unwrap_or(first)
}

fn hue(color: &str) -> Option<f64> {
    let v = u32::from_str_radix(color.trim_start_matches('#').get(..6)?, 16).ok()?;
    let (r, g, b) = ((v >> 16 & 255) as f64, (v >> 8 & 255) as f64, (v & 255) as f64);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    if hi - lo < 12.0 { return None; }
    let h = if hi == r { (g - b) / (hi - lo) } else if hi == g { 2.0 + (b - r) / (hi - lo) } else { 4.0 + (r - g) / (hi - lo) };
    Some((h * 60.0).rem_euclid(360.0))
}
fn gap(a: f64, b: f64) -> f64 { let d = (a - b).rem_euclid(360.0); d.min(360.0 - d) }
fn color(p: &Politics, base: Option<&Vec<f64>>) -> String {
    let used: Vec<f64> = p.parties.iter().filter(|q| q.dissolved.is_none()).filter_map(|q| hue(&q.color)).collect();
    let base = base.cloned().unwrap_or_else(|| vec![200.0]);
    let score = |h: f64| used.iter().map(|u| gap(h, *u)).fold(60.0, f64::min) - 0.22 * base.iter().map(|b| gap(h, *b)).fold(360.0, f64::min);
    let h = base.iter().copied().chain((0..30).map(|i| i as f64 * 12.0)).max_by(|a, b| score(*a).total_cmp(&score(*b)).then(b.total_cmp(a))).unwrap_or(200.0);
    let (s, v) = (0.58, 0.7);
    let f = |n: f64| { let k = (n + h / 60.0).rem_euclid(6.0); ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32 };
    format!("#{:02x}{:02x}{:02x}", f(5.0), f(3.0), f(1.0))
}
