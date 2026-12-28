use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

const TAILS: [&str; 45] = ["", "a", "ach", "ami", "e", "ego", "ej", "em", "ed", "er", "ers", "es", "i", "ie", "iem", "ing", "ow", "om", "ow", "owa", "owe", "owego", "owej", "owi", "owy", "owych", "owym", "s", "u", "y", "ych", "ym", "ymi", "iach", "iami", "ia", "iu", "ii", "ka", "ki", "ek", "ke", "n", "na", "ne"];

pub fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'ą' | 'ä' | 'à' | 'â' => 'a', 'ć' | 'ç' => 'c', 'ę' | 'é' | 'è' | 'ê' => 'e', 'ł' => 'l', 'ń' | 'ñ' => 'n', 'ó' | 'ö' | 'ô' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', 'ü' | 'û' => 'u', '’' => '\'', c => c }).collect()
}
pub fn words(s: &str) -> Vec<String> { s.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(String::from).collect() }
pub fn stem(w: &str) -> String { let n = w.chars().count(); let keep = match n { 0..=4 => n, 5..=6 => n - 1, _ => (n - 2).min(7) }; w.chars().take(keep).collect() }
pub fn fits(w: &str, st: &str) -> bool {
    if let Some(x) = st.strip_suffix('$') { return w == x; }
    let Some(tail) = w.strip_prefix(st) else { return false };
    match st.len() { 0..=3 => TAILS.contains(&tail), 4 => tail.len() <= 6, _ => true }
}
fn has(ws: &[String], st: &str) -> bool { ws.iter().any(|w| fits(w, st)) }
fn stems(say: &str) -> impl Iterator<Item = &str> { say.split([' ', '-']).filter(|x| !x.is_empty()) }
pub fn grade(ws: &[String], say: &str) -> usize {
    say.split('|').filter(|x| !x.is_empty()).map(|a| {
        let t: Vec<&str> = stems(a).collect();
        if t.iter().all(|s| has(ws, s)) { t.iter().map(|s| s.trim_end_matches('$').len()).sum::<usize>() + 2 * (t.len() - 1) } else { 0 }
    }).max().unwrap_or(0)
}
pub fn any(ws: &[String], say: &str) -> bool { grade(ws, say) > 0 }
pub fn touched(w: &str, say: &str) -> bool { say.split(['|', ' ', '-']).any(|s| !s.is_empty() && fits(w, s)) }

#[derive(Deserialize)]
pub struct Signs {
    pub pardon: String, pub letout: String, pub inmate: String, pub ban: String, pub hardban: String, pub allow: String, pub remove: String, pub sell: String, pub take: String, pub local: String, pub charity: String,
    pub free: String, pub pocket: String, pub insurance: String, pub taxes: String, pub allwho: String, pub poorwho: String, pub insured: String, pub levy: String, pub benefit: String, pub limit: String, pub lift: String,
    pub duty: String, pub up: String, pub down: String, pub pit: String, pub ordinal: String, pub full: String, pub own_use: String, pub possess: String, pub unpunished: String, pub drugs: String, pub voluntary: String,
    pub wage: String, pub output: String, pub points: String, pub yearly: String, pub monthly: String, pub program: String, pub incomes: String, pub holds: String, pub term: String, pub steer: String, pub exempt: String, pub make: String, pub only: String, pub vague: String, pub trades: String, pub highest: String, pub grant: String, pub body: String, pub burden: String, pub hourly: String, pub daily: String, pub weekly: String, pub acts: String, pub emphasis: String, pub rich: String, pub poor: String, pub paying: String, pub rifles: String, pub checks: String, pub others: String, pub party: String, pub excused: String, pub medical: String, pub mend: String, pub fresh: String, pub works: String, pub rather: String, pub until: String, pub first: String, pub paid_by: String, pub stays: String, pub except: String, pub lowest: String,
}
#[derive(Deserialize)]
pub struct Orders { pub dismiss: String, pub appoint: String, pub chief: String, pub snap: String, pub crisis: String, pub trust: String, pub crowned: String, pub alone: String, pub dissolve: String, pub houses: String, pub posts: Vec<(String, String)> }
#[derive(Deserialize)]
pub struct Numbers { pub words: BTreeMap<String, f64>, pub stems: BTreeMap<String, f64>, pub scales: BTreeMap<String, f64>, pub fractions: BTreeMap<String, f64> }
#[derive(Deserialize)]
pub struct Course { pub budget: f64, pub months: i32 }
#[derive(Deserialize)]
pub struct Doses { pub step: f64, pub introduce: f64, pub programme: Course, pub weak: f64, pub coal_carbon: f64, pub emergency: f64 }
#[derive(Deserialize)]
pub struct Lexicon {
    pub doses: Doses, pub signs: Signs, pub orders: Orders, pub turns: Vec<[String; 2]>, pub asks: String, pub keeps: String, pub fight: String, pub fill: String, pub narrow: String, pub above: String, pub below: String, pub numbers: Numbers, pub coins: BTreeMap<String, String>, pub skip: Vec<String>,
    pub policies: BTreeMap<String, String>, pub against: BTreeMap<String, String>, pub toward: BTreeMap<String, String>, pub bare: Vec<String>, pub curbs: Vec<String>, pub programmes: Vec<(String, String)>,
    pub goods: Vec<(String, String)>, pub industries: Vec<(Vec<String>, String)>, pub places: Vec<(String, String)>,
}
impl Lexicon {
    pub fn of(data: &GameData) -> &'static Lexicon { data.table(|d| serde_json::from_value(d.extra("politics/words.json").expect("data/politics/words.json")).expect("data/politics/words.json")) }
    pub fn turned(&self, p: &str) -> String {
        let mut s = format!(" {p} ");
        for [from, to] in &self.turns { s = s.replace(&format!(" {from} "), &format!(" {to} ")); }
        s.trim().to_string()
    }
    fn spoken(&self, w: &str) -> Option<f64> { self.numbers.words.get(w).copied().or_else(|| self.numbers.stems.iter().find(|x| w.starts_with(x.0.as_str())).map(|x| *x.1)) }
    fn scale(&self, w: &str) -> Option<f64> { self.numbers.scales.iter().filter(|x| w.strip_prefix(x.0.as_str()).is_some_and(|t| t.len() <= 2 && t != "er")).max_by_key(|x| x.0.len()).map(|x| *x.1) }
    pub fn numbers(&self, p: &str) -> Vec<Num> {
        let loose: Vec<char> = p.chars().collect();
        let p: String = loose.iter().enumerate().map(|(i, c)| if *c == '-' && i > 0 && loose[i - 1].is_alphanumeric() && loose.get(i + 1).is_some_and(|x| x.is_alphabetic()) { ' ' } else { *c }).collect();
        let toks: Vec<String> = p.replace('$', " $ ").replace('€', " € ").replace('£', " £ ").split_whitespace().map(|t| t.trim_matches(|c: char| !c.is_alphanumeric() && !"%‰$€£".contains(c)).to_string()).filter(|t| !t.is_empty()).collect();
        let grouped = |t: &str| t.contains(',') && t.split(',').enumerate().all(|(i, x)| x.chars().all(|c| c.is_ascii_digit()) && if i == 0 { (1..=3).contains(&x.len()) } else { x.len() == 3 });
        let mut out: Vec<Num> = vec![];
        let (mut i, mut last) = (0, 0);
        while i < toks.len() {
            let t = toks[i].as_str();
            let raw = if grouped(t) { t.replace(',', "") } else { t.trim_end_matches(['%', '‰']).replace(',', ".") };
            let digits = raw.trim_end_matches(|c: char| c.is_alphabetic());
            let tail = &raw[digits.len()..];
            let figure = digits.parse::<f64>().ok();
            let (from, mut j) = (i, i + 1);
            let before = from.checked_sub(1).map_or("", |k| toks[k].as_str());
            let share = figure.is_none().then(|| self.numbers.fractions.iter().find(|x| fits(t, x.0)).map(|x| *x.1)).flatten().filter(|_| ["a", "one", "jedna", "jednej", "o", "by"].contains(&before));
            let Some(mut value) = figure.or(share.map(|x| 100.0 / x)).or_else(|| self.spoken(t)).or_else(|| self.scale(t)) else { i += 1; continue };
            if value == 1.0 && figure.is_none() && toks.get(j).is_some_and(|x| self.numbers.fractions.keys().any(|k| fits(x, k))) { i += 1; continue; }
            if figure.is_some() { while value >= 1.0 && value.fract() == 0.0 && toks.get(j).is_some_and(|x| x.len() == 3 && x.chars().all(|c| c.is_ascii_digit())) { value = value * 1000.0 + toks[j].parse::<f64>().unwrap_or(0.0); j += 1; } }
            if share.is_none() {
                if let Some(k) = figure.and((tail == "k").then_some(1e3).or_else(|| if tail.is_empty() { None } else { self.scale(tail) })) { value *= k; }
                if figure.is_none() && value < 10.0 && toks.get(j).is_some_and(|x| x == "hundred") { value *= 100.0; j += 1; }
                if figure.is_some() || self.scale(t).is_none() { if let Some(k) = toks.get(j).and_then(|x| self.scale(x)) { value *= k; j += 1; } }
            }
            let next = toks.get(j).map_or("", String::as_str);
            if next.starts_with("plus") { i = j + 1; continue; }
            let coin = [next, tail, before].into_iter().find_map(|x| self.coins.get(x)).cloned();
            let kind = if share.is_some() || t.ends_with('%') || next == "%" || next.starts_with("proc") || next.starts_with("perc") || next.starts_with("point") || next.starts_with("punkt") { Kind::Percent } else if t.ends_with('‰') { value /= 10.0; Kind::Percent } else if coin.is_some() { Kind::Money } else { Kind::Plain };
            let lead = &toks[from.saturating_sub(3).max(last)..from];
            let step = ["a", "one", "jedna", "jednej"].contains(&before);
            let nudge = if step { from.checked_sub(2).map_or("", |k| toks[k].as_str()) } else { before };
            let ahead = &toks[j..(j + 3).min(toks.len())];
            out.push(Num { value, kind, relative: ["o", "by"].contains(&nudge) || (t.ends_with('%') || next == "%" || next.starts_with("per")) && toks[j..(j + 2).min(toks.len())].iter().any(|x| any(std::slice::from_ref(x), "below$|lower$|less$|ponizej$|nizsz")), unit: next.to_string(), over: any(lead, &self.above) && !(lead.iter().any(|x| x == "over") && ["lat", "year", "month", "mies"].iter().any(|x| next.starts_with(x)) && !lead.iter().any(|x| x == "people" || x == "person")), under: any(lead, &self.below), coin, part: share.is_some(), points: any(ahead, &self.signs.points) || any(ahead, &self.signs.output), output: any(ahead, &self.signs.output) });
            last = j;
            i = j.max(i + 1);
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Percent, Money, Plain }
#[derive(Clone, Debug)]
pub struct Num { pub value: f64, pub kind: Kind, pub relative: bool, pub unit: String, pub over: bool, pub under: bool, pub coin: Option<String>, pub part: bool, pub points: bool, pub output: bool }
impl Num {
    pub fn years(&self) -> bool { ["lat", "rok", "year"].iter().any(|x| self.unit.starts_with(x)) }
    pub fn weeks(&self) -> bool { ["tyg", "week"].iter().any(|x| self.unit.starts_with(x)) }
    pub fn months(&self) -> bool { ["mies", "month"].iter().any(|x| self.unit.starts_with(x)) }
}
