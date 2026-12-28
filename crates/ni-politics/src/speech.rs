use crate::{lexicon::{Kind, Lexicon, Num, stem}, reform::Crowd};
use ni_core::prelude::*;
pub use crate::lexicon::{any, grade, plain, touched, words};

const TIMES: &[(&str, f64)] = &[("dwukrot|podwoj|podwoi|dwa razy|double|twice|two times", 2.0), ("trzykrot|potroj|trzy razy|triple|three times", 3.0), ("czterokrot|cztery razy|quadrupl|four times", 4.0), ("pieciokrot|piec razy|five times", 5.0), ("dziesieciokrot|dziesiec razy|tenfold|ten times", 10.0)];
type Guess = Option<(usize, Vec<LawOp>)>;
pub struct Ear<'a> { pub w: &'a World, pub data: &'a GameData, pub c: CountryId, crowd: Crowd, pub k: &'static Lexicon, pub unread: std::cell::RefCell<Vec<String>>, vocab: std::collections::BTreeSet<String>, pub spell: std::cell::Cell<bool> }
pub struct Clause { pub raw: String, p: String, pub ws: Vec<String>, pub nums: Vec<Num> }
impl Clause {
    fn new(k: &Lexicon, s: &str) -> Self { let p = k.turned(&plain(s)); Clause { raw: s.trim().to_string(), ws: words(&p), nums: k.numbers(&p), p } }
    fn share(&self) -> Option<&Num> { self.nums.iter().find(|x| x.kind == Kind::Percent && !x.over && !x.under) }
    fn sum(&self) -> Option<&Num> { self.nums.iter().find(|x| x.kind == Kind::Money && !x.over && !x.under) }
    fn floor(&self) -> Option<&Num> { self.nums.iter().find(|x| x.over && x.kind != Kind::Percent && !x.years() && x.value >= 1000.0) }
    pub fn count(&self) -> Option<f64> { self.nums.iter().find(|x| x.kind == Kind::Plain && !x.years()).map(|x| x.value) }
    pub fn times(&self) -> Option<f64> { TIMES.iter().find(|t| self.is(t.0)).map(|t| t.1).or_else(|| self.nums.iter().find(|x| x.value > 1.0 && (x.unit.starts_with("razy") || x.unit.starts_with("krotn") || x.unit.starts_with("times"))).map(|x| x.value)) }
    fn half(&self) -> bool { self.is("o$ polow|by$ half|halv|in half|half of|cut$ half") }
    pub fn is(&self, say: &str) -> bool { any(&self.ws, say) }
}
fn top<'a, T>(it: impl Iterator<Item = (usize, &'a T)>) -> Option<(usize, &'a T)> { it.filter(|x| x.0 > 0).fold(None, |a, b| if a.is_none_or(|a: (usize, &T)| b.0 > a.0) { Some(b) } else { a }) }

fn sounds(w: &str) -> String { w.replace("rz", "z").replace("sz", "s").replace("ch", "h").chars().map(|c| match c { 'w' => 'f', 'z' => 's', 'd' => 't', 'b' => 'p', 'g' => 'k', 'u' => 'o', c => c }).collect() }
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 { return false; }
    let i = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let rest = |s: &[char], k: usize| s.get(k..).map(<[char]>::to_vec).unwrap_or_default();
    rest(&a, i + 1) == rest(&b, i + 1) || rest(&a, i + 1) == rest(&b, i) || rest(&a, i) == rest(&b, i + 1)
}
impl<'a> Ear<'a> {
    pub fn new(w: &'a World, data: &'a GameData, c: CountryId) -> Self {
        let k = Lexicon::of(data);
        let mut vocab = std::collections::BTreeSet::new();
        let mut take = |s: &str| for x in s.split(['|', ' ', '-']) { let x = x.trim_end_matches('$'); if x.len() >= 5 { vocab.insert(x.to_string()); } };
        let g = &k.signs;
        for s in [&g.ban, &g.allow, &g.remove, &g.sell, &g.take, &g.local, &g.charity, &g.levy, &g.benefit, &g.limit, &g.duty, &g.pardon, &g.letout, &g.inmate, &g.up, &g.down, &g.insurance, &g.poorwho, crate::plan::WORDS] { take(s); }
        for (_, s) in &k.goods { take(s); }
        for (_, s) in &k.industries { take(s); }
        for s in k.policies.values().chain(k.against.values()).chain(k.toward.values()) { take(s); }
        for d in &data.book.institutions { take(&d.say); }
        for d in &data.book.matters { take(&d.say); }
        for d in &data.countries { for x in words(&plain(&d.name_pl)).iter().chain(&words(&plain(&d.name_en))) { take(&stem(x)); } }
        for d in &data.goods { for x in words(&plain(&d.name_pl)).iter().chain(&words(&plain(&d.name_en))) { take(&stem(x)); } }
        for d in &data.policies { for x in words(&plain(&d.name_pl)).iter().chain(&words(&plain(&d.name_en))) { take(&stem(x)); } }
        Ear { w, data, c, crowd: Crowd::of(w.country(c)), k, unread: Default::default(), vocab, spell: std::cell::Cell::new(false) }
    }
    fn known(&self, w: &str) -> bool { touched(w, &self.k.fill) || self.vocab.iter().any(|v| w.starts_with(v.as_str()) && v.len() * 10 >= w.len() * 6) }
    fn respell(&self, w: &str) -> Option<String> {
        let n = w.chars().count();
        if n < 5 || w.chars().any(|c| c.is_ascii_digit()) || self.known(w) { return None; }
        let cut = |s: &str, k: usize| s.chars().take(k).collect::<String>();
        let first = sounds(w).chars().next();
        self.vocab.iter().filter(|v| sounds(v).chars().next() == first).filter(|v| { let k = v.chars().count(); if k >= 6 && near(w, v) { return true; } if n == 5 { return k == 5 && sounds(w) == sounds(v); } k <= n + 1 && (sounds(w).starts_with(&sounds(v)) || n >= 7 && k >= 6 && (k.saturating_sub(1)..=k + 1).any(|j| near(&cut(w, j), v))) }).max_by_key(|v| v.len()).cloned()
    }
    pub fn clause(&self, s: &str) -> Clause { let mut c = Clause::new(self.k, s); if self.spell.get() { for w in &mut c.ws { if let Some(x) = self.respell(w) { *w = x; } } } c }
}
const SETS: &[(&str, &[&str])] = &[("polityk klimat|climate polic|zielon lad|green deal", &["carbon_tax", "environment_regulation", "subsidy_renewables"]), ("wszystk zasil|wszystk swiadcz|wszelk zasil|caly socjal|all benefit|all welfare|every benefit", &["unemployment_benefit", "social_assistance", "child_benefit"])];
const SYSTEMS: &[(Regime, &str)] = &[(Regime::SemiPresidential, "polprezydenc|semi presidential"), (Regime::Presidential, "system prezydenc|ustroj prezydenc|republik prezydenc|presidential system|presidential republic"), (Regime::Parliamentary, "system parlament|ustroj parlament|republik parlament|parliamentary system|parliamentary republic"), (Regime::AbsoluteMonarchy, "monarch absol|absolut monarch|absolut king"), (Regime::ConstitutionalMonarchy, "monarch|restore king"), (Regime::Junta, "wojskow junt|rzady wojsk|military rule|military junta"), (Regime::OneParty, "jednoparty|one party state|single party state"), (Regime::Theocracy, "teokrac|panstw wyznan|theocra"), (Regime::Autocracy, "dyktatur|autokrac|wladz absolut|dictatorship|absolute power")];

impl Ear<'_> {
    fn co(&self) -> &Country { self.w.country(self.c) }
    fn local(&self, x: f64) -> f64 { x / self.co().currency.per_usd.max(1e-9) }
    fn worth(&self, x: &Num) -> f64 {
        let code = x.coin.as_deref().unwrap_or("");
        if code.is_empty() || code == self.co().currency.code { return self.local(x.value); }
        if code == "USD" { return x.value; }
        self.w.countries.iter().map(|c| &c.currency).find(|m| m.code == code).map_or_else(|| self.local(x.value), |m| x.value / m.per_usd.max(1e-9))
    }
    fn a_year(&self, cl: &Clause) -> f64 { if cl.is(&self.k.signs.monthly) { 12.0 } else if cl.is(&self.k.signs.weekly) { 52.0 } else { 1.0 } }
    fn a_month(&self, cl: &Clause, work: bool) -> f64 {
        let k = &self.k.signs;
        let days = if work { 5.0 } else { 7.0 };
        if cl.is(&k.hourly) { self.co().policy(self.data.policy("working_week")) * 52.0 / 12.0 } else if cl.is(&k.daily) { days * 52.0 / 12.0 } else if cl.is(&k.weekly) { 52.0 / 12.0 } else if cl.is(&k.yearly) { 1.0 / 12.0 } else { 1.0 }
    }
    pub fn named(&self, ws: &[String], names: [&str; 2]) -> usize { names.iter().map(|n| { let st: Vec<String> = words(&plain(n)).iter().filter(|x| x.len() > 2).map(|x| stem(x)).collect(); if !st.is_empty() && st.iter().all(|s| any(ws, s)) { st.iter().map(String::len).sum() } else { 0 } }).max().unwrap_or(0) }
    pub fn good(&self, ws: &[String]) -> Option<(usize, String)> {
        let mut best: Option<(usize, String)> = None;
        let mut offer = |n: usize, id: &str| if n > 2 && best.as_ref().is_none_or(|b| n > b.0) { best = Some((n, id.to_string())); };
        for (id, say) in &self.k.goods { offer(grade(ws, say), id); }
        for d in &self.data.goods { offer(self.named(ws, [&d.name_pl, &d.name_en]), &d.id); }
        best
    }
    fn industries(&self, ws: &[String]) -> Option<(usize, Vec<String>)> {
        let mut best: Option<(usize, Vec<String>)> = None;
        for (ids, say) in &self.k.industries { let n = grade(ws, say); if n > 0 && best.as_ref().is_none_or(|b| n > b.0) { best = Some((n, ids.iter().map(|x| x.to_string()).collect())); } }
        for d in &self.data.industries { let n = self.named(ws, [&d.name_pl, &d.name_en]); if n > 3 && best.as_ref().is_none_or(|b| n > b.0) { best = Some((n, vec![d.id.clone()])); } }
        best
    }
    fn matter(&self, ws: &[String], kind: &str) -> Option<(usize, &MatterDef)> { top(self.data.book.of(kind).map(|m| (grade(ws, &m.say), m))) }
    fn institution(&self, ws: &[String]) -> Option<(usize, &InstitutionDef)> { top(self.data.book.institutions.iter().map(|m| (grade(ws, &m.say).max(self.named(ws, [&m.name_pl, &m.name_en])), m))) }
    fn policy(&self, ws: &[String]) -> Option<(usize, PolicyId, i8)> {
        let mut found: Option<(usize, PolicyId, i8)> = None;
        let mut offer = |n: usize, id: PolicyId, turn: i8| if n > 0 && found.is_none_or(|f| n > f.0) { found = Some((n, id, turn)); };
        for (list, turn) in [(&self.k.policies, 0), (&self.k.against, -1), (&self.k.toward, 1)] { for (id, say) in list { if let Some(p) = self.data.find_policy(id) { offer(grade(ws, say), p, turn); } } }
        for (i, d) in self.data.policies.iter().enumerate() { let turn = if self.k.against.get(&d.id).is_some_and(|s| grade(ws, s) > 0) { -1 } else { 0 }; offer(self.named(ws, [&d.name_pl, &d.name_en]), PolicyId(i as u16), turn); }
        found
    }
    pub fn country(&self, ws: &[String]) -> Option<String> { let me = &self.co().iso3; top(self.data.countries.iter().map(|d| (self.named(ws, [&d.name_pl, &d.name_en]), d)).filter(|x| x.0 >= 3 && x.1.iso3 != *me)).map(|x| x.1.iso3.clone()).or_else(|| self.k.places.iter().find(|x| x.0 != *me && any(ws, &x.1)).map(|x| x.0.clone())) }
    fn label(&self, cl: &Clause) -> String {
        let clean = |t: &str| plain(t.trim_matches(|c: char| !c.is_alphanumeric()));
        let skip = |w: &str| { let ws = [w.to_string()]; self.k.skip.iter().any(|x| x == w) || [&self.k.signs.ban, &self.k.signs.allow, &self.k.signs.remove, &self.k.signs.levy, &self.k.signs.benefit, &self.k.signs.duty].iter().any(|v| any(&ws, v)) };
        let toks: Vec<&str> = cl.raw.split_whitespace().collect();
        let from = toks.iter().position(|t| !skip(&clean(t))).unwrap_or(0);
        toks[from..].iter().take(9).copied().collect::<Vec<_>>().join(" ").trim_matches(|c: char| ".,;!?".contains(c)).to_string()
    }

    fn trade(&self, cl: &Clause) -> Option<Vec<LawOp>> {
        let k = &self.k.signs;
        let off = cl.is(&k.remove) || cl.is(&k.lift);
        let good = self.good(&cl.ws).map(|g| g.1);
        let rate = cl.share().or(cl.nums.first()).map(|n| n.value / 100.0);
        if cl.is("embarg") { let country = self.country(&cl.ws)?; return Some(vec![LawOp::Embargo { country, good, on: !off }]); }
        if cl.is("clo$|cla$|cel$|clem$|clami$|tariff|customs dut") { let country = self.country(&cl.ws); if country.is_some() || good.is_some() { return Some(vec![LawOp::Tariff { country, good, rate: if off { 0.0 } else { rate.unwrap_or(0.2) } }]); } }
        if cl.is("eksport|wywoz$|wywozu$|export") {
            let free = cl.is(&k.lift) || cl.is(&k.allow) && !cl.is(&k.hardban);
            if free || cl.is(&k.ban) || off { return Some(vec![LawOp::ExportBan { good: good?, on: !free }]); }
        }
        None
    }
    fn frontier(&self, cl: &Clause) -> Option<Vec<LawOp>> {
        const SHUT: &str = "zamkn|zamyk|zablok|blokad|blokow|wstrzym|zatrzym|zakaz|odci$|odciac|odciec|zakrec|przykrec|nie wpuszcz|zero$|close|closing|closure|shut|block|ban$|bans$|banning|stop|halt|cut off|deny|no$";
        const FREED: &str = "otworz|otwier|otwar|wznow|wznaw|odblok|zniesien|znies|przywroc ruch|open|reopen|resume|lift|unblock|abolish";
        let transit = cl.is("tranzyt|transit");
        let pipes = cl.is("gazociag|ropociag|rurociag|pipeline|interkonektor|interconnector");
        let ports = cl.is("port$|porty$|portow$|portach$|ports$|harbour|harbor");
        let sky = cl.is("przestrzen powietrz|przestrzeni powietrz|airspace|air space");
        let line = cl.is("granic|przejsc|przejsci|border|crossing|frontier") && !cl.is("mur$|muru$|plot$|plotu$|zapor|wall$|fence|szczeln|uszczeln|seal|straz|guard");
        if !(transit || pipes || ports || sky || line) { return None; }
        let me = &self.co().iso3;
        let country = self.country(&cl.ws);
        let op = |matter: &str, level: &str, rate: f64, quota: f64| LawOp::Border { country: country.clone().filter(|k| k != me), matter: matter.into(), level: level.into(), rate, quota };
        let fits = |v: Vec<LawOp>| ni_core::laws::validate(self.w, self.data, self.c, &v).is_ok().then_some(v);
        if transit {
            let pct = cl.nums.iter().find(|x| x.kind == Kind::Percent).map_or(0.02, |x| x.value / 100.0);
            let fee = cl.is("oplat|myto|myta$|fee$|fees$|toll|charge");
            let level = if cl.is(FREED) || cl.is("zlikwid|skasow|scrap|repeal") { "open" } else if fee { "fee" } else if cl.is("kontyngent|limit|pozwolen|zezwolen|quota|permit|ogranicz") { "quota" } else if cl.is(SHUT) { "closed" } else { return None };
            let count = cl.nums.iter().find(|x| x.kind == Kind::Plain && !x.years() && !x.months()).map_or(0.0, |x| if x.value >= 1000.0 { x.value / 1000.0 } else { x.value });
            return fits(vec![op("transit", level, if level == "fee" { pct } else { 0.0 }, if level == "quota" { count } else { 0.0 })]);
        }
        country.as_ref()?;
        let level = if cl.is("kontrol|control|checks$|check$|wiz$|wizy$|visa") { if cl.is(FREED) || cl.is(&self.k.signs.remove) { "open" } else { "checks" } } else if cl.is(FREED) { "open" } else if cl.is(SHUT) { "closed" } else if pipes && cl.is(&self.k.signs.down) { "reduced" } else { return None };
        if pipes { return fits(vec![op("pipes", if level == "checks" { "reduced" } else { level }, 0.0, 0.0)]); }
        if ports || sky { return if level == "checks" { None } else { fits(vec![op(if ports { "ports" } else { "air" }, level, 0.0, 0.0)]) }; }
        let folk = cl.is("ludzi|osob|podroz|turyst|migrant|people|travel|tourist|visa|wiz$|wizy$");
        let goods = cl.is("towar|ciezarow|tir$|tiry$|tirow$|ladun|goods|cargo|truck|freight|lorr");
        let mut v = vec![];
        if folk || !goods { v.push(op("people", level, 0.0, 0.0)); }
        if goods || !folk && level != "checks" { v.push(op("goods", level, 0.0, 0.0)); }
        fits(v)
    }
    fn fixed(&self, id: &str, value: f64) -> LawOp { let d = &self.data.policies[self.data.policy(id).i()]; LawOp::SetPolicy { policy: id.into(), value: value.clamp(d.min, d.max) } }
    fn tops(&self, cl: &Clause) -> Option<Vec<LawOp>> {
        let k = &self.k.signs;
        let floor = cl.floor()?;
        if !cl.is(&k.steer) || !cl.is(&k.incomes) || self.matter(&cl.ws, "levy").is_some_and(|m| m.1.id != "incomes") { return None; }
        let usual = self.data.book.matter("levy", "incomes")?.rate;
        let rate = if cl.is(&k.remove) { 0.0 } else { cl.share().map_or(usual, |x| (x.value / 100.0).min(1.0)) };
        Some(vec![LawOp::Levy { base: "incomes".into(), label: String::new(), who: String::new(), rate, amount: 0.0, above: self.worth(floor) * self.a_year(cl) }])
    }
    fn pit(&self, cl: &Clause) -> Guess {
        const ALL: [&str; 3] = ["income_tax_low", "income_tax_mid", "income_tax_high"];
        if !cl.is(&self.k.signs.pit) || cl.is("firm|cit$|korpor|corporat|spolek|najbog|bogat|najbied|klas sredn|rich$|wealthy|middle") { return None; }
        let now = |id: &str| self.co().policy(self.data.policy(id));
        if let Some(v) = self.tops(cl) { return Some((40, v)); }
        let pct = cl.share();
        let to = |f: &dyn Fn(f64) -> f64| ALL.iter().map(|id| self.fixed(id, f(now(id)))).collect::<Vec<_>>();
        let ops = if cl.is(&self.k.signs.remove) || cl.is("zero$|zera$|zerow") { to(&|_| 0.0) }
            else if let Some(x) = pct { let v = x.value / 100.0; if cl.is(&self.k.above) { vec![self.fixed("income_tax_high", v)] } else if let Some(id) = [(&self.k.signs.highest, "income_tax_high"), (&self.k.signs.lowest, "income_tax_low")].into_iter().find(|x| cl.is(x.0)).map(|x| x.1) { let o = now(id); let s = if cl.is(&self.k.signs.down) { -1.0 } else { 1.0 }; vec![self.fixed(id, if x.part { o * (1.0 + s * v) } else if x.relative { o + s * v } else { v })] } else if x.part { to(&|o| o * if cl.is(&self.k.signs.down) { 1.0 - v } else { 1.0 + v }) } else if x.relative { to(&|o| if cl.is(&self.k.signs.down) { o - v } else { o + v }) } else { to(&|_| v) } }
            else if let Some(id) = [(&self.k.signs.highest, "income_tax_high"), (&self.k.signs.lowest, "income_tax_low")].into_iter().find(|x| cl.is(x.0) && (cl.half() || cl.is(&self.k.signs.down) || cl.is(&self.k.signs.up))).map(|x| x.1) { let o = now(id); let s = self.k.doses.step; vec![self.fixed(id, o * if cl.half() { 0.5 } else if cl.is(&self.k.signs.down) { 1.0 - s } else { 1.0 + s })] }
            else if cl.half() { to(&|o| o * 0.5) } else if cl.is(&self.k.signs.down) { to(&|o| o * 0.8) } else if cl.is(&self.k.signs.up) { to(&|o| o * 1.2) } else { return None };
        Some((30, ops))
    }
    fn many(&self, cl: &Clause) -> Guess {
        let k = &self.k.signs;
        if cl.is(&k.burden) && (cl.is(&k.up) != cl.is(&k.down)) && cl.ws.iter().all(|w| touched(w, &k.burden) || touched(w, &k.up) || touched(w, &k.down) || touched(w, &self.k.fill) || w.parse::<f64>().is_ok() || touched(w, "polow|half|procent|percent|dwa$|razy$|podwoi|double")) {
            let k = match (cl.share(), cl.times()) { (_, Some(x)) => if cl.is(&k.down) { 1.0 / x } else { x }, (Some(x), _) if x.relative => 1.0 + if cl.is(&k.down) { -x.value } else { x.value } / 100.0, (Some(_), _) => return None, _ if cl.half() => if cl.is(&k.down) { 0.5 } else { 1.5 }, _ => 1.0 + if cl.is(&k.down) { -self.k.doses.step } else { self.k.doses.step } };
            let mut ids = vec!["income_tax_low", "income_tax_mid", "income_tax_high"];
            if cl.is("wszystk|all$|every") { ids.extend(["social_contributions", "corporate_tax", "vat", "vat_food", "property_tax"]); }
            return Some((36, ids.into_iter().map(|id| self.fixed(id, self.co().policy(self.data.policy(id)) * k)).collect()));
        }
        if cl.is(&k.paying) && (cl.is(&k.rich) != cl.is(&k.poor)) && cl.floor().is_none() {
            let id = if cl.is(&k.rich) { "income_tax_high" } else { "income_tax_low" };
            let old = self.co().policy(self.data.policy(id));
            let none = cl.is("zero$|zera$|zadn|no$|nothing$|nic$|bez$|without") || cl.is(&k.exempt) || cl.is(&k.remove) || cl.is("nie$|not$") && !cl.is(&k.up);
            let value = if none { Some(0.0) } else if let Some(x) = cl.times() { Some(if cl.is(&k.down) { old / x } else { old * x }) } else if cl.half() { Some(old * if cl.is(&k.up) { 1.5 } else { 0.5 }) } else if !cl.is(&k.levy) && cl.nums.is_empty() && cl.is(&k.up) != cl.is(&k.down) { Some(old + self.k.doses.step * if cl.is(&k.up) { 1.0 } else { -1.0 }) } else { None };
            if let Some(v) = value {
                let mut ops = vec![self.fixed(id, v)];
                if none && cl.is(&k.rich) && self.co().policy(self.data.policy("wealth_tax")) > 0.0 { ops.push(self.fixed("wealth_tax", 0.0)); }
                return Some((38, ops));
            }
        }
        if cl.is(&k.rifles) && (cl.is(&k.ban) || cl.is(&k.remove)) && !cl.is(&k.lift) || cl.is(&k.checks) && !cl.is(&k.remove) && !cl.is(&k.ban) && !cl.is(&k.down) { return Some((36, vec![self.fixed("gun_rights", self.co().policy(self.data.policy("gun_rights")) - self.k.doses.step)])); }
        if let Some((_, ids)) = SETS.iter().find(|s| cl.is(s.0)) { if cl.is(&self.k.signs.remove) || cl.is("zrezygn|rezygnac|wypowiedz|odrzuc|give up|reject|ditch") {
            let mut ops: Vec<LawOp> = ids.iter().map(|id| self.fixed(id, if *id == "environment_regulation" { self.co().policy(self.data.policy(id)) * 0.4 } else { 0.0 })).collect();
            if ids.contains(&"social_assistance") { ops.extend(self.co().measures.iter().filter_map(|m| match &m.op { LawOp::Benefit { who, label, .. } => Some(LawOp::Benefit { who: who.clone(), label: label.clone(), amount: 0.0, condition: String::new() }), _ => None })); }
            return Some((34, ops));
        } }
        if cl.is("spolk panstw|spolek panstw|panstwow spol|panstwow firm|firm panstw|state compan|state firm|state owned compan|state owned enterpr") && cl.is(&self.k.signs.sell) {
            let keep = ["power", "arms", "advanced_arms", "gas_extraction", "oil", "water"];
            let budget = |f: &Firm| { let d = &self.data.industries[f.industry.i()]; matches!(d.sector.as_str(), "public" | "illegal") || d.id == "research_ind" };
            let spare = cl.is("zbedn|niepotrzeb|unnecessary|surplus|needless");
            let mut firms: Vec<&Firm> = self.co().firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::State && !budget(f) && !(spare && keep.iter().any(|k| self.data.industries[f.industry.i()].id.starts_with(k)))).collect();
            firms.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
            let ops: Vec<LawOp> = firms.iter().take(12).map(|f| LawOp::Privatize { firm: f.id, share: 1.0 }).collect();
            return (!ops.is_empty()).then_some((34, ops));
        }
        if cl.is("import|przywoz|przywozu") && (cl.is(&self.k.signs.ban) || cl.is(&self.k.signs.down) || cl.is(&self.k.signs.limit)) {
            let rate = cl.nums.iter().find(|x| x.kind == Kind::Percent).map_or(if cl.is(&self.k.signs.hardban) { 5.0 } else { 0.3 }, |x| x.value / 100.0);
            let goods: Vec<String> = if cl.is("zywnosc|zywnosci|jedzen|food") { ["processed_food", "meat_dairy", "cereals", "fruit_veg", "sugar_crops"].iter().filter(|g| self.data.find_good(g).is_some()).map(|g| g.to_string()).collect() } else { self.good(&cl.ws).map(|g| g.1).into_iter().collect() };
            let country = self.country(&cl.ws);
            if !goods.is_empty() { return Some((30, goods.into_iter().map(|g| LawOp::Tariff { country: country.clone(), good: Some(g), rate }).collect())); }
        }
        if cl.is("mieszkan|dom$|domow$|flats|homes|houses|apartments") && cl.is("wynajem|najem|spolecz|komunal|panstw|tani|budow|zbud|wybud|social|rent$|cheap|affordable|build") {
            if let Some(n) = cl.nums.iter().find(|x| x.kind == Kind::Plain && x.value >= 1000.0) {
                let cost = n.value * self.crowd.mean * 12.0 * 7.0 / 1e6 / 5.0;
                let now = self.co().policy(self.data.policy("spend_housing"));
                return Some((30, vec![self.fixed("spend_housing", now + cost / self.crowd.gdp)]));
            }
        }
        if cl.is("jednolit|uniform|single rate|flat$") && cl.is("vat") { if let Some(x) = cl.nums.iter().find(|x| x.kind == Kind::Percent) { return Some((34, vec![self.fixed("vat", x.value / 100.0), self.fixed("vat_food", x.value / 100.0)])); } }
        if cl.is("aborc|abort|przeryw ciaz|pregnan") && !cl.is(&self.k.signs.hardban) { if let Some(x) = cl.nums.iter().find(|x| x.weeks() || x.months()) { let weeks = if x.weeks() { x.value } else { x.value * 4.35 }; return Some((30, vec![self.fixed("abortion_access", 0.35 + 0.027 * weeks)])); } }
        if cl.is("zwiazk partner|zwiazek partner|civil partner|civil union") && !cl.is(&self.k.signs.hardban) && !cl.is(&self.k.signs.remove) { return Some((30, vec![self.fixed("same_sex_rights", self.co().policy(self.data.policy("same_sex_rights")).max(0.65))])); }
        None
    }
    fn system(&self, cl: &Clause) -> Guess {
        let k = &self.k.signs;
        if cl.is(&k.party) && cl.is(&k.others) && (cl.is(&k.ban) || cl.is(&k.remove)) && !cl.is(&k.lift) && self.co().politics.parties.iter().all(|p| self.named(&cl.ws, [&p.name_pl, &p.name_en]) == 0) { return Some((40, vec![LawOp::ChangeRegime { regime: Regime::OneParty }])); }
        if cl.is(&self.k.orders.crowned) { return Some((40, vec![LawOp::ChangeRegime { regime: Regime::AbsoluteMonarchy }])); }
        if cl.is(&self.k.orders.alone) { return Some((40, vec![LawOp::ChangeRegime { regime: Regime::Autocracy }])); }
        if cl.is(&k.hardban) || cl.is("wybor|election") { return None; }
        SYSTEMS.iter().find(|s| cl.is(s.1)).map(|s| (22, vec![LawOp::ChangeRegime { regime: s.0 }]))
    }
    fn stays(&self, s: &str) -> bool { let cl = self.clause(s); cl.nums.is_empty() && cl.ws.first().is_some_and(|w| touched(w, &self.k.signs.stays)) }
    fn aside(&self, s: &str) -> Option<(String, String)> {
        let all: Vec<&str> = s.split_whitespace().collect();
        let at = all.iter().position(|x| words(&plain(x)).iter().any(|w| touched(w, &self.k.signs.except)))?;
        let from = if at > 0 && all[at - 1].eq_ignore_ascii_case("z") { at - 1 } else { at };
        let cl = self.clause(s);
        (from > 0 && at + 1 < all.len() && !cl.is(&self.k.signs.inmate) && !cl.is(&self.k.signs.pardon)).then(|| (all[..from].join(" "), all[at + 1..].join(" ")))
    }
    fn priority(&self, s: &str) -> Option<Vec<LawOp>> {
        let (g, ws) = (&self.k.signs, words(&plain(s)));
        let at = |say: &str| ws.iter().position(|w| touched(w, say));
        let (mend, fresh) = (at(&g.mend)?, at(&g.fresh)?);
        if at(&g.works).is_none() { return None; }
        let mends = if let Some(i) = at(&g.rather) { fresh > i && (mend < i || fresh < mend) }
            else if let Some(i) = at(&g.until) { mend > i }
            else if at(&g.first).is_some() { mend < fresh } else { return None };
        let id = self.data.find_policy("upkeep_share")?;
        let d = &self.data.policies[id.i()];
        let step = self.k.doses.step * (d.max - d.min);
        Some(vec![self.fixed(&d.id, (self.co().policy(id) + if mends { step } else { -step }).clamp(d.min, d.max))])
    }
    fn swap(&self, s: &str) -> Option<Vec<LawOp>> {
        let p = plain(s);
        let marks = [("zastap", vec![" jednym ", " jedna ", " podatkiem ", " oplata ", " danina "]), ("zamiast ", vec![" podat", " danin", " oplat"]), ("replace", vec![" with ", " by "]), ("instead of ", vec![" a tax", " a levy", ", "])];
        let (start, ends) = marks.iter().find(|m| p.contains(m.0))?;
        let from = p.find(start)?;
        let at = ends.iter().filter_map(|e| p[from..].find(e).map(|i| from + i)).min()?;
        let (old, new) = (&p[from..at], &p[at..]);
        let mut ops = vec![];
        let mut sum = 0.0;
        let now = |id: &str| self.co().policy(self.data.policy(id));
        let o = self.clause(old);
        if o.is(&self.k.signs.pit) { sum += now("income_tax_mid"); for id in ["income_tax_low", "income_tax_mid", "income_tax_high"] { ops.push(self.fixed(id, 0.0)); } }
        for (say, id) in [("zus$|zusu$|skladk|contributions", "social_contributions"), ("cit$|citu$|podat firm|corporate tax", "corporate_tax"), ("vat$|vatu$", "vat")] { if o.is(say) { sum += now(id); ops.push(self.fixed(id, 0.0)); if id == "vat" { ops.push(self.fixed("vat_food", 0.0)); } } }
        if ops.is_empty() { return None; }
        let n = self.clause(&format!("podatek {new}"));
        let (_, mut fresh) = self.levy(&n)?;
        if let Some(LawOp::Levy { rate, .. }) = fresh.first_mut() { if !n.share().is_some() { *rate = if n.is("polow|half") { sum * 0.5 } else { sum }; } }
        ops.append(&mut fresh);
        Some(ops)
    }
    fn dials(&self, cl: &Clause) -> Guess {
        let k = &self.k.signs;
        let (n, pid, turn) = self.policy(&cl.ws)?;
        let d = &self.data.policies[pid.i()];
        let key = d.id.as_str();
        if key == "sentencing" && cl.is(&k.hardban) && cl.is("pod$|under$") { return None; }
        let both = turn < 0 && cl.is(&k.down) && self.k.policies.get(key).is_some_and(|s| cl.is(s));
        let turn = if both { 0 } else { turn };
        if key == "minimum_wage" && cl.times().or(cl.is("krotnos").then_some(1.0)).is_some() && self.matter(&cl.ws, "limit").is_some_and(|m| m.1.unit == "times") { return None; }
        if key == "antitrust" && self.institution(&cl.ws).is_some() { return None; }
        if d.domain == "tax" && cl.floor().is_some() && self.matter(&cl.ws, "levy").is_some() { return None; }
        let old = self.co().policy(pid);
        let set = |value: f64| vec![LawOp::SetPolicy { policy: d.id.clone(), value: value.clamp(d.min, d.max) }];
        let span = d.max - d.min;
        let (low, high) = if turn < 0 { (d.max, d.min) } else { (d.min, d.max) };
        if key == "working_week" { if let Some(x) = cl.nums.iter().find(|x| (2.0..=7.0).contains(&x.value) && !x.relative && !x.unit.starts_with("godz") && !x.unit.starts_with("hour")) { return Some((n + 8, set(x.value * 8.0))); } }
        let own = self.own(&cl.ws, key);
        let rest: Vec<String> = cl.ws.iter().filter(|w| !own.contains(w)).cloned().collect();
        let (up, down) = (any(&rest, &k.up), any(&rest, &k.down));
        let ban = |lift: bool| (cl.is(&k.ban) || cl.is(&k.remove)) && !(lift && !cl.is("nielegaln|illegal"));
        if key == "border_control" && cl.is("zamkn|zamyk|szczeln|uszczeln|mur$|muru$|plot$|plotu$|zapor|close|seal|shut|wall$|fence") { return Some((n + 6, set(d.max))); }
        if key == "border_control" && cl.is("otworz|otwart|open") { return Some((n + 6, set(d.min))); }
        if key == "immigration" && (cl.is("nielegaln|illegal") || cl.is("uchodz|refugee|asylum|azyl") && cl.is("zadn|nie wpuszcz|no$|zero$|stop$")) { return Some((n + 14, set(old * if cl.is("uchodz|refugee|asylum|azyl") { 0.4 } else { 0.7 }))); }
        if key == "immigration" && cl.is("wpusc|wpuszcz|przyjm|admit|welcome|let$") && cl.is("nie$|zadn|no$|not$|never|nobody") { return Some((n + 8, set(d.min))); }
        if key == "immigration" && cl.is("otworz|otwier|otwar|wpusc|wpuszcz|przyjm|open|admit|welcome|let$") && !cl.is(&k.ban) && !cl.is("nie$|no$|not$|never") { return Some((n + 8, set(if cl.is("wszystk|kazd|all$|every|everyone|anyone|granic|border") { d.max } else { old + 0.3 * span }))); }
        if key == "immigration" && cl.ws.first().is_some_and(|w| ["no", "zadnych", "zero"].contains(&w.as_str())) { return Some((n + 8, set(d.min))); }
        if turn >= 0 && d.unit != "bool" && (!cl.is(&k.remove) || cl.half()) { if let Some(x) = cl.times().map(|x| if down { 1.0 / x } else { x }).or(cl.half().then_some(if up { 1.5 } else { 0.5 })) { return Some((n + 7, set(old * x))); } }
        let up = up || !down && cl.is("dla kazd|dla wszystk|for every|for all");
        let allow = (cl.is(&k.allow) || cl.is(&k.duty)) && !cl.is(&k.remove) || cl.is(&k.lift);
        let ban = ban(allow);
        let toward = |end: f64, dose: f64| if (old - low).abs() < 0.1 * span { low + dose * (end - low) } else { old + dose * (end - old) };
        let step = |sign: f64| old + sign * span * self.k.doses.step * if turn < 0 { -1.0 } else { 1.0 };
        let figure = |x: &Num| -> Option<f64> {
            if x.over || x.under { return None; }
            let sign = if down { -1.0 } else { 1.0 };
            match (d.unit.as_str(), x.kind) {
                ("years", Kind::Plain) if x.relative => Some(old + sign * x.value),
                ("years", Kind::Plain) => (d.min * 0.7..=d.max * 1.3).contains(&x.value).then_some(x.value),
                ("years", _) => None,
                ("wage", Kind::Money) => { let v = self.worth(x) * self.a_month(cl, true) / crate::laws::average_pay(self.co()).max(1e-9); Some(if x.relative { old + sign * v } else { v }) }
                (_, Kind::Money) if key == "carbon_tax" => { let coal = &self.data.goods[self.data.find_good("coal")?.i()]; Some(self.worth(x) * self.k.doses.coal_carbon * coal.tonnes / 1e6) }
                (_, Kind::Money) => None,
                (_, Kind::Plain) => (x.relative && x.value <= 100.0 && x.value >= 1.0 && !x.years() && !x.months()).then(|| old + sign * x.value / 100.0),
                (u, Kind::Percent) => { let v = x.value / 100.0; Some(if !x.relative { v } else if u == "rate" && !x.part || x.points { old + sign * v } else { old * (1.0 + sign * v) }) }
            }
        };
        let value = if d.unit == "bool" { if ban { 0.0 } else { 1.0 } }
            else if cl.is("zera$|zero$|zerow") { d.min.max(0.0) }
            else if let Some(v) = cl.nums.iter().filter(|_| turn == 0).find_map(figure) { v }
            else if turn > 0 && !ban { high }
            else if turn < 0 && any(&rest, &self.k.fight) { toward(low, self.k.doses.introduce) }
            else if turn < 0 && ban { low }
            else if ban { if key == "alcohol_control" { d.max } else { d.min } } else if (allow || cl.is(&k.full)) && (turn == 0 || cl.is(&k.full)) { high } else if down { step(-1.0) }
            else if up && (old - low).abs() < 0.1 * span { toward(high, self.k.doses.introduce) } else if up { step(1.0) }
            else if turn < 0 && self.k.bare.iter().any(|x| x.trim_start_matches('-') == key) { high }
            else if turn == 0 && self.k.bare.iter().any(|x| x == key) { if (old - low).abs() < 0.1 * span { toward(high, self.k.doses.introduce) } else { step(1.0) } } else { return None };
        Some((n + 4, set(value)))
    }
    fn own(&self, ws: &[String], key: &str) -> Vec<String> {
        let best = [&self.k.policies, &self.k.against, &self.k.toward].into_iter().filter_map(|t| t.get(key)).flat_map(|s| s.split('|')).max_by_key(|p| grade(ws, p)).filter(|p| grade(ws, p) > 0).unwrap_or("");
        ws.iter().filter(|w| touched(w, best)).cloned().collect()
    }
    fn spare(&self, cl: &Clause) -> Guess {
        let k = &self.k.signs;
        if !cl.is(&k.drugs) || !(cl.is(&k.own_use) && (cl.is(&k.possess) || !cl.is("sprzeda|handel|handl|sell|sale|trade")) || cl.is(&k.possess) && (cl.is(&k.allow) || cl.is(&k.unpunished))) { return None; }
        Some((40, self.spared(cl)))
    }
    fn spared(&self, cl: &Clause) -> Vec<LawOp> {
        let goods: Vec<String> = match self.good(&cl.ws) { Some((_, g)) if DRUGS.contains(&g.as_str()) && !cl.is("narkotyk|drugs$") => vec![g], _ => DRUGS.map(String::from).to_vec() };
        goods.into_iter().map(|subject| LawOp::Ban { subject, label: String::new(), on: true, penalty: Penalty::Spared, enforcement: 0.5, months: 0 }).collect()
    }
    fn term(&self, cl: &Clause) -> Guess {
        if !cl.is(&self.k.signs.term) { return None; }
        let x = cl.nums.iter().find(|x| x.years() && !x.relative && !x.over)?;
        Some((40, vec![LawOp::TermLength { months: (x.value * 12.0) as i32 }]))
    }
    fn course(&self, cl: &Clause) -> Guess {
        let k = &self.k.signs;
        let (n, kind) = self.k.programmes.iter().enumerate().map(|(i, x)| (grade(&cl.ws, &x.1), i)).filter(|x| x.0 > 0).max_by_key(|x| (x.0, std::cmp::Reverse(x.1))).map(|x| (x.0, self.k.programmes[x.1].0.as_str()))?;
        let budget = cl.nums.iter().find(|x| x.kind == Kind::Percent && x.output).map(|x| x.value / 100.0).or_else(|| cl.sum().map(|x| self.worth(x) * self.a_year(cl) / 1e6 / self.crowd.gdp.max(1e-9)));
        let months = cl.nums.iter().find(|x| (x.years() || x.months()) && !x.under && !x.over).map(|x| if x.years() { x.value * 12.0 } else { x.value } as i32);
        let named = cl.is(&k.program);
        if !named && !(kind == "poverty" && (cl.is(&self.k.fight) || cl.is(&k.remove)) && !cl.is(&k.levy) && !cl.is(&k.benefit)) { return None; }
        if named && cl.is(&k.remove) && budget.is_none() && !cl.is(&self.k.fight) {
            let held: Vec<LawOp> = self.co().measures.iter().filter_map(|m| match &m.op { LawOp::Program { name, kind: q, .. } if q == kind => Some(LawOp::CancelProgram { name: name.clone() }), _ => None }).collect();
            return (!held.is_empty()).then_some((n + 30, held));
        }
        let name: String = cl.raw.trim_matches(|c: char| ".,;!?".contains(c)).chars().take(60).collect();
        Some((n + 30, vec![LawOp::Program { name, kind: kind.into(), target: String::new(), budget: budget.unwrap_or(self.k.doses.programme.budget), months: months.unwrap_or(self.k.doses.programme.months) }]))
    }
    fn levy(&self, cl: &Clause) -> Guess {
        let k = &self.k.signs;
        if !cl.is(&k.levy) || cl.is(&k.taxes) { return None; }
        if let Some(v) = self.tops(cl) { return Some((40, v)); }
        let hit = self.matter(&cl.ws, "levy");
        let tax = self.policy(&cl.ws).filter(|x| self.data.policies[x.1.i()].domain == "tax" && hit.is_none_or(|h| x.0 > h.0 + 8 && cl.floor().is_none()) || self.data.policies[x.1.i()].id == "carbon_tax" && hit.is_none_or(|h| x.0 >= h.0));
        if let Some((n, p, _)) = tax { let d = &self.data.policies[p.i()]; let old = self.co().policy(p); return Some(self.dials(cl).map_or_else(|| (n + 6, vec![LawOp::SetPolicy { policy: d.id.clone(), value: (old + (d.max - d.min) * self.k.doses.step).min(d.max) }]), |x| (x.0 + 2, x.1))); }
        let (n, m) = match hit { Some(h) => h, None => (2, self.data.book.matter("levy", "other")?) };
        if m.id == "other" && cl.ws.iter().all(|w| touched(w, &k.levy) || touched(w, &self.k.fill) || touched(w, &k.up) || touched(w, &k.down) || w.parse::<f64>().is_ok()) { return None; }
        let pct = cl.share().map(|x| (x.value / 100.0).min(1.0));
        let cash = cl.sum().map(|x| self.worth(x) * self.a_year(cl));
        let above = cl.floor().map_or(0.0, |x| self.worth(x));
        let usual = m.amount * self.crowd.mean * 12.0;
        let (rate, amount) = if cl.is(&k.remove) { (0.0, 0.0) } else { match (pct, cash) { (_, Some(a)) => (0.0, a), (Some(r), _) => (r, 0.0), _ => (m.rate, if m.rate > 0.0 { 0.0 } else { usual }) } };
        Some((n + 8, vec![LawOp::Levy { base: m.id.clone(), label: if m.id == "other" { self.label(cl) } else { String::new() }, who: String::new(), rate, amount, above }]))
    }
    fn benefit(&self, cl: &Clause) -> Guess {
        let cash = cl.sum();
        let handed = cash.is_some() && cl.is(&self.k.signs.monthly) && ![&self.k.signs.limit, &self.k.signs.duty, &self.k.signs.ban, &self.k.signs.wage, &self.k.signs.up, &self.k.signs.down].iter().any(|v| cl.is(v));
        let asked = cl.is(&self.k.signs.benefit) || handed && !cl.is(&self.k.signs.levy);
        if !(asked || cash.is_some() && cl.is("dla$|kazdy$|kazda$|kazde$|kazdego$|kazdej$|kazdemu$|for$|every$|each$|per$ child|per$ person|to$")) || cl.is(&self.k.signs.levy) && !asked { return None; }
        let idle = || cl.is("zasil|allowance|benefit").then(|| self.data.book.matter("benefit", "jobless")).flatten().map(|m| (2, m));
        let voucher = || cl.is("bon$|bony$|bonow$|bonu$|voucher").then(|| self.data.book.of("benefit").find(|m| m.id.ends_with("voucher") && any(&cl.ws, &m.say))).flatten().map(|m| (12, m));
        let youth = || cl.nums.iter().any(|x| x.under && x.value <= 35.0 && (x.years() || x.kind == Kind::Plain && cl.is("osob|people|person|ludzi|mlodz"))).then(|| self.data.book.matter("benefit", "young")).flatten().map(|m| (20, m));
        let (n, m) = voucher().or_else(youth).or_else(|| self.matter(&cl.ws, "benefit")).or_else(idle)?;
        let (n, m) = if m.id == "newborn" && cl.is(&self.k.signs.monthly) { (n, self.data.book.matter("benefit", "families").unwrap_or(m)) } else { (n, m) };
        let condition = if m.id != "all" && cl.is("pracuj|podejm prac|prac spol|who work|working people|if they work") { "work" } else if cl.is("szczep|vaccin") { "vaccinated" } else if cl.is("chodz szkol|attend school") { "school" } else if cl.is(&self.k.signs.poorwho) && m.id != "poor" { "poor" } else { "" };
        let yearly = cl.is("roczn|na rok|per year|a year|yearly|annual") && m.id != "newborn";
        let amount = if cl.is(&self.k.signs.remove) { 0.0 } else { cash.map_or(m.amount * self.crowd.mean, |x| self.worth(x) * if yearly { 1.0 / 12.0 } else if m.id == "newborn" { 1.0 } else { self.a_month(cl, false) }) };
        Some((n + if cash.is_some() { 9 } else { 7 }, vec![LawOp::Benefit { who: m.id.clone(), label: String::new(), amount, condition: condition.into() }]))
    }
    fn ban(&self, cl: &Clause) -> Guess {
        let k = &self.k.signs;
        let lifted = cl.is(&k.lift) || cl.is(&k.remove) && cl.is("zakaz|ban$|bans$|prohibition");
        let allow = cl.is(&k.allow) && !cl.is("nielegaln|illegal|nie wolno|not$ allowed") || lifted;
        if !allow && !cl.is(&k.ban) && !cl.is(&k.remove) { return None; }
        let penalty = if cl.is("kar smierc|death penalty|execut") { Penalty::Death } else if cl.is("wiezien|prison|jail|odsiadk") { Penalty::Prison } else if cl.is("licencj|licence|license") { Penalty::License } else if cl.is("upomnien|warning") { Penalty::Warning } else { Penalty::Fine };
        let enforcement = if cl.is("surow|bezwzgled|bezlitos|strict|zero toleranc|harsh") { 0.8 } else { 0.5 };
        let make = |subject: String, label: String| LawOp::Ban { subject, label, on: !allow, penalty, enforcement, months: 0 };
        let compared = cl.is("wiecej niz|ponad|powyz|mniej niz|poniz|dluz|krotsz|more than|less than|over$|above|below|longer|under$") && !cl.nums.is_empty();
        if compared && self.matter(&cl.ws, "ban").is_none() && self.matter(&cl.ws, "limit").is_some() { return None; }
        let hard = if cl.is(&k.hardban) || allow { 9 } else { 0 };
        if cl.is(&k.excused) && (cl.is("narkotyk|drugs$") || self.good(&cl.ws).is_some_and(|g| crate::reform::ILLICIT.contains(&g.1.as_str()))) { return Some((40, self.spared(cl))); }
        if !cl.is(&k.remove) && cl.is(&k.medical) && let Some((n, g)) = self.good(&cl.ws).filter(|g| DRUGS.contains(&g.1.as_str())) { return Some((n + 25, vec![LawOp::Ban { subject: g, label: String::new(), on: true, penalty: Penalty::Prescribed, enforcement, months: 0 }])); }
        if cl.is("narkotyk|drugs$") && !cl.is("heroin|kokain|cocaine|marihuan|marijuana|cannabis") && !cl.is("kartel|cartel|gang|mafi") { return Some((14, ["opiates", "cocaine", "synthetic_drugs"].map(|g| make(g.into(), String::new())).to_vec())); }
        let trade = if cl.is(&k.hardban) && cl.is(&k.acts) { 0 } else { self.industries(&cl.ws).map_or(0, |x| x.0) };
        match (self.subject(&cl.ws), self.good(&cl.ws)) {
            (Some((n, m)), g) if g.as_ref().is_none_or(|g| n + 4 >= g.0) => Some((n + 5 + hard, vec![make(m.id.clone(), if matches!(m.id.as_str(), "dress" | "other_faith") { self.label(cl) } else { String::new() })])),
            (_, Some((n, g))) if trade <= n || !allow && hard == 0 && trade == 0 => Some((n + 5 + hard, vec![make(g, String::new())])),
            (_, Some(_)) => None,
            _ if !allow && hard > 0 => Some((3, vec![make("other".into(), self.label(cl))])),
            _ => None,
        }
    }
    fn subject(&self, ws: &[String]) -> Option<(usize, &MatterDef)> { top(self.data.book.of("ban").filter(|m| m.id != "dress").map(|m| (grade(ws, &m.say), m))).or_else(|| self.matter(ws, "ban")) }
    fn limit(&self, cl: &Clause) -> Guess {
        let freed = cl.is(&self.k.signs.remove) || cl.is(&self.k.signs.lift) || cl.is(&self.k.signs.allow) || cl.is("uwoln") || self.matter(&cl.ws, "limit").is_some_and(|m| m.1.id == "vaccination") && cl.is(&self.k.signs.voluntary);
        let marked = cl.is("bez$ deficyt|without deficit|no$ deficit") || cl.half() || cl.is(&self.k.signs.limit) || cl.is(&self.k.signs.ban) || cl.times().is_some() || cl.is("zrownowazon|balanced|zlozon");
        let bare = !cl.is(&self.k.signs.remove) && !cl.is(&self.k.signs.levy);
        let Some((n, m)) = self.matter(&cl.ws, "limit") else { return (cl.is(&self.k.signs.duty) && cl.ws.len() > 1).then(|| (2, vec![LawOp::Limit { matter: "other".into(), label: self.label(cl), who: String::new(), min: None, max: None, on: true, months: 0 }])) };
        if m.unit == "none" && cl.is(&self.k.signs.grant) { return None; }
        let counted = cl.nums.iter().any(|x| !x.relative);
        let lowered = m.side == "max" && cl.is(&self.k.signs.down) && cl.nums.iter().any(|x| x.relative && x.kind == Kind::Percent);
        let loose = freed && (m.unit == "none" || m.price.is_some());
        if !counted && cl.times().is_none() && !cl.half() && m.unit != "none" && self.policy(&cl.ws).is_some_and(|p| p.0 >= n) { return None; }
        if !marked && !lowered && !loose && !(counted && m.unit != "none") && !(m.unit == "none" && (bare || m.id == "foreign_benefits")) { return None; }
        let pick = |x: &Num| -> Option<f64> { match (m.unit.as_str(), x.kind) {
            ("share", Kind::Percent) => Some(x.value / 100.0), ("share", _) => (x.value < 1.0).then_some(x.value),
            ("money", Kind::Percent) => None, ("money", _) => Some(self.worth(x) / self.crowd.mean.max(1e-9)),
            (_, Kind::Percent | Kind::Money) => None,
            ("months", _) => Some(if x.years() { x.value * 12.0 } else if x.weeks() { x.value / 4.35 } else { x.value }),
            ("days", _) => Some(if x.weeks() { x.value * 5.0 } else { x.value }),
            ("kmh", _) => Some(if cl.p.contains("mph") { x.value * 1.61 } else { x.value }),
            _ => Some(x.value),
        } };
        let forbid = (cl.is(&self.k.signs.ban) || m.id == "deficit" && cl.is("bez$|without|no$")) && m.side == "max" && cl.nums.is_empty();
        let share = cl.nums.iter().find(|x| x.relative).map(|x| if x.kind == Kind::Percent { x.value / 100.0 } else { x.value }).filter(|x| *x < 1.0);
        let multiple = if m.unit != "times" && m.unit != "multiple" { None } else if cl.is("plac minim|minimum wage|najnizsz kraj") { cl.times().map(|k| k * self.co().policy(self.data.policy("minimum_wage"))) } else { cl.times() };
        let cut = if m.side == "max" && (cl.half() || share.is_some()) { Some(if m.price.is_some() { 1.0 } else { m.free } * (1.0 - share.unwrap_or(0.5))) } else { None };
        let picked = cl.nums.iter().find_map(pick);
        if counted && picked.is_none() && multiple.is_none() && cut.is_none() && m.unit != "none" && m.id != "immigrants" && !loose { return None; }
        let v = multiple.or(cut).or(picked).or(forbid.then_some(m.strict)).unwrap_or(if m.unit == "months" && cl.is("rok$|roczny|year$") { 12.0 } else if m.id == "politician_pay" && cl.is("najnizsz|minimaln|minimum") { 0.55 } else { m.default });
        if m.id == "immigrants" {
            let c = self.co();
            let now = (c.society.migration.max(0.0) * 1000.0).max(c.population() * 4.0);
            let share = cl.times().unwrap_or(cl.nums.first()?.value / now.max(1.0)).clamp(0.0, 3.0);
            return Some((n + 9, vec![LawOp::SetPolicy { policy: "immigration".into(), value: (c.policy(self.data.policy("immigration")) * share).min(1.0) }]));
        }
        let curb = self.k.curbs.contains(&m.id);
        let on = m.id == "foreign_benefits" || !(loose && !(curb && cl.is(&self.k.signs.hardban))) && !cl.is("znies|zniesien|zlikwid|uwoln|scrap|abolish|lift$|repeal") && !(cl.is(&self.k.signs.hardban) && m.unit == "none" && !curb) || cl.is("przywroc|bring back");
        if let Some(good) = m.price.clone() { return Some((n + 7, vec![LawOp::PriceControl { good, max_price: on.then_some(v) }])); }
        let (min, max) = match m.side.as_str() { "min" => (Some(v), None), "max" => (None, Some(v)), _ => (None, None) };
        Some((n + if counted { 8 } else { 5 } + if marked { 2 } else { 0 }, vec![LawOp::Limit { matter: m.id.clone(), label: String::new(), who: String::new(), min, max, on, months: 0 }]))
    }
    fn industry(&self, cl: &Clause) -> Guess {
        if cl.is(&self.k.signs.levy) && cl.is(&self.k.signs.remove) && !cl.is("licen|koncesj") { return None; }
        let permits = "licencj|koncesj|zezwolen|licen|permits";
        let rule = if cl.is("monopol") && !cl.is("rozbi|zlam|koniec|break|end$|znies") { Rule::Monopoly }
            else if cl.is(&self.k.signs.take) { Rule::State }
            else if cl.is("uwoln|otworz|kazdy moze|let anyone|anyone can|open up|liberali|dereg") || cl.is("znies|zlikwid|scrap|abolish|bez$|without") && cl.is(permits) { Rule::Open }
            else if cl.is(permits) { Rule::Licensed }
            else if cl.is(&self.k.signs.sell) && !cl.is(&self.k.signs.hardban) { Rule::Private } else if cl.is(&self.k.signs.remove) || cl.is(&self.k.signs.hardban) { Rule::Closed } else { return None };
        if rule == Rule::Closed && cl.is(&self.k.signs.hardban) && cl.is(&self.k.signs.acts) && (self.good(&cl.ws).is_some() || self.subject(&cl.ws).is_some()) { return None; }
        let (n, ids) = self.industries(&cl.ws)?;
        let wider = self.good(&cl.ws).is_none_or(|g| n > g.0);
        let score = n + if rule == Rule::Closed && wider { 9 } else { 0 } + if matches!(rule, Rule::Monopoly | Rule::Open | Rule::Licensed) { 9 } else if rule == Rule::Closed { 1 } else { 5 };
        Some((score, ids.into_iter().map(|industry| LawOp::IndustryRule { industry, rule, compensation: 1.0, months: 0 }).collect()))
    }
    fn agency(&self, cl: &Clause) -> Guess {
        let (n, d) = self.institution(&cl.ws)?;
        let now = self.co().institutions.list.get(&d.id).map(|i| i.now).unwrap_or_default();
        let own: Vec<&str> = d.say.split(['|', ' ']).map(|s| s.trim_end_matches('$')).filter(|s| s.len() > 3).collect();
        let rest: Vec<String> = cl.ws.iter().filter(|w| !own.iter().any(|s| w.starts_with(s))).cloned().collect();
        let on = |v: &str| any(&cl.ws, v);
        let off = |v: &str| any(&rest, v);
        let (mut provider, mut funding, mut access, mut scope) = (None, None, None, None);
        let sale = "sprywatyz|prywatyz|privati";
        let private = on("prywat|privat");
        let gone = on(&self.k.signs.remove);
        if on("monopol") && gone { if d.id == "health" { funding = Some(Funding::Insurance); } else { provider = Some(Provider::Firms); } }
        else if d.id == "health" && gone && on("ubezpiecz|insurance|skladk") && !private { funding = Some(Funding::Insurance); }
        else if (gone || on(&self.k.signs.hardban) || on("no more")) && (private || on("komercj|commerc")) && !on(sale) { provider = Some(Provider::State); }
        else if on(&self.k.signs.take) { provider = Some(Provider::State); }
        else if on(&self.k.signs.sell) || on("firm$|firmy$|firmom$|firmie$|companies|company") { provider = Some(Provider::Firms); }
        else if off(&self.k.signs.charity) { provider = Some(Provider::Nonprofit); }
        else if on(&self.k.signs.local) { provider = Some(Provider::Local); }
        else if gone { provider = Some(Provider::Nobody); }
        if on("defund") { provider = None; scope = Some((now.scope * 0.5).max(0.1)); }
        if funding.is_some() {} else if off(&self.k.signs.insurance) { funding = Some(Funding::Insurance); if provider == Some(Provider::Firms) && !on(sale) { provider = None; } }
        else if on(&self.k.signs.taxes) { funding = Some(Funding::Taxes); }
        else if on(&self.k.signs.pocket) { funding = Some(Funding::Pocket); }
        if on(&self.k.signs.free) { access = Some(Access::All); if matches!(now.funding, Funding::Pocket | Funding::Insurance) || now.access == Access::Workers { funding = Some(Funding::Taxes); } }
        else if on(&self.k.signs.insured) && funding != Some(Funding::Insurance) { access = Some(Access::Insured); }
        else if on(&self.k.signs.poorwho) { access = Some(Access::Poor); }
        else if off(&self.k.signs.allwho) { access = Some(Access::All); if matches!(now.funding, Funding::Pocket | Funding::Insurance) && funding.is_none() { funding = Some(Funding::Taxes); } }
        if on("nfz|krankenkass") && provider == Some(Provider::Nobody) { funding = funding.or(Some(Funding::Taxes)); }
        if funding.is_some() && provider == Some(Provider::Nobody) { provider = None; }
        if d.id == "pensions" && provider.is_none() && funding == Some(Funding::Pocket) { provider = Some(Provider::Nobody); funding = None; }
        if provider == Some(Provider::Firms) && funding.is_none() && matches!(now.funding, Funding::Taxes | Funding::Contributions) && !on("contractor|najemni|outsourc|ochron|zastap|mercenar") { funding = Some(d.sold); }
        if provider == Some(Provider::State) && funding.is_none() && now.provider == Provider::Firms && now.funding != d.funding && d.funding != Funding::Pocket { funding = Some(d.funding); }
        if funding == Some(now.funding) && (provider.is_some() || access.is_some()) { funding = None; }
        if provider.is_none() && funding.is_none() && access.is_none() && scope.is_none() {
            let (up, down) = (on(&self.k.signs.up), on(&self.k.signs.down));
            let (p, _) = d.spend.as_ref().filter(|_| up || down)?;
            let pid = self.data.find_policy(p)?;
            let def = &self.data.policies[pid.i()];
            let k = if on("dwa razy|podwoi|double") { 2.0 } else if on("polow|halve|half") { 0.5 } else if let Some(x) = cl.nums.iter().find(|x| x.kind == Kind::Percent) { if down { 1.0 - x.value / 100.0 } else { 1.0 + x.value / 100.0 } } else if down { 0.75 } else { 1.3 };
            return Some((n + 3, vec![LawOp::SetPolicy { policy: p.clone(), value: (self.co().policy(pid) * k).clamp(def.min, def.max) }]));
        }
        Some((n + 6, vec![LawOp::Institution { institution: d.id.clone(), provider, funding, access, scope, months: 0, compensation: 0.0 }]))
    }
    fn pardon(&self, cl: &Clause) -> Option<Vec<LawOp>> {
        let spared = cl.is(&self.k.signs.pardon) && !cl.is("podat|tax$|taxes$|rebel|partyzant|separat|migra|imigra|uchodz|refugee|zus$|dlug|debt") || cl.is(&self.k.signs.letout) && cl.is(&self.k.signs.inmate) && { let at = |say: &str| cl.ws.iter().position(|w| any(std::slice::from_ref(w), say)); cl.is("wiezn|skazan|osadzon|inmate|prisoner|convict") || at("uwoln|zwolnic$|zwolnij|wypusc|wypuszcz|release|free|let$").is_some_and(|i| at(&self.k.signs.inmate).is_none_or(|j| i < j)) };
        if !spared || cl.is("jencow|jency|prisoners war") || cl.is("nie$|not$|never$|no$|zakaz|koniec$|end$|stop$|ban$") { return None; }
        let kinds = [("violent", "przemoc|zabojc|zabojst|morder|rozboj|pobic|violen|murder|killer|robber|assault"), ("property", "kradziez|zlodzie|wlaman|majatk|oszust|mieni|theft|thie|burgl|property|fraud"), ("drugs", "narkot|drug|marihuan|marijuana|cannabis"), ("political", "polityczn|political|opozyc|opposition|dysydent|dissident|sumieni|conscience")];
        let mild = cl.is("bez przemoc|nonviolent|non violent|without violen");
        let except = cl.is("oprocz|wyjatk|poza$|except|excluding|but$|apart");
        let named: Vec<&str> = kinds.iter().filter(|x| cl.is(x.1) && !(mild && x.0 == "violent")).map(|x| x.0).collect();
        let who: Vec<&str> = if except && !named.is_empty() { HELD.into_iter().filter(|k| !named.contains(k)).collect() }
            else if !named.is_empty() { named }
            else if mild { vec!["property", "drugs", "other"] }
            else if cl.is("tymczasow|remand|awaiting|pretrial|bez wyrok|przed proces|before trial") { vec!["remand"] }
            else { vec!["all"] };
        let share = cl.nums.iter().find(|x| x.kind == Kind::Percent).map(|x| x.value / 100.0).or(cl.is("polow|half").then_some(0.5)).or(cl.is("jedn trzeci|co trzeci|a$ third|one third|every third").then_some(1.0 / 3.0)).or(cl.is("co dziesiat|jedn dziesiat|every tenth|a$ tenth|one tenth").then_some(0.1)).unwrap_or(1.0).clamp(0.0, 1.0);
        let brief = cl.is("mniej$ niz$ rok$|ponizej roku$|less$ than$ a$ year$|under$ a$ year$").then_some(12.0);
        let term = brief.or(cl.nums.iter().find(|x| x.kind == Kind::Plain && (x.years() || x.months())).map(|x| if x.years() { x.value * 12.0 } else { x.value }));
        let months = term.or(cl.is("krotk|drobn|short|petty|minor").then_some(12.0)).unwrap_or(0.0) as i32;
        Some(who.into_iter().map(|k| LawOp::Amnesty { who: k.into(), share, months }).collect())
    }
    fn solemn(&self, cl: &Clause) -> Guess {
        if cl.is(&self.k.signs.levy) || cl.is(&self.k.signs.benefit) || cl.is("prac|handl|work|trade") { return None; }
        let (n, m) = self.matter(&cl.ws, "declaration")?;
        Some((n + 6, vec![LawOp::Declaration { matter: m.id.clone(), label: cl.raw.trim_matches(|c: char| ".,;!?".contains(c)).chars().take(80).collect(), on: !cl.is("znies|zlikwid|abolish|scrap") }]))
    }

    fn parse(&self, s: &str) -> Option<Vec<LawOp>> {
        let cl = self.clause(s);
        if cl.ws.is_empty() { return None; }
        if let Some(v) = self.pardon(&cl) { return Some(v); }
        if let Some(v) = self.frontier(&cl) { return Some(v); }
        if let Some(v) = self.trade(&cl) { return Some(v); }
        if let Some(v) = self.swap(s) { return Some(v); }
        let mut all: Vec<(usize, Vec<LawOp>)> = [self.spare(&cl), self.term(&cl), self.course(&cl), self.pit(&cl), self.many(&cl), self.system(&cl), self.agency(&cl), self.levy(&cl), self.benefit(&cl), self.limit(&cl), self.ban(&cl), self.industry(&cl), self.dials(&cl), self.solemn(&cl)].into_iter().flatten().collect();
        let pct = cl.share().map(|x| x.value / 100.0).or(cl.half().then_some(0.5));
        if cl.is("dotac|doplat|subsyd|subsid") { if let Some((n, ids)) = self.industries(&cl.ws) { all.push((n + 6, ids.into_iter().map(|industry| LawOp::Subsidy { industry, rate: if cl.is(&self.k.signs.remove) { 0.0 } else { pct.unwrap_or(0.1) } }).collect())); } }
        if cl.is("cen$|ceny$|cena$|price") && cl.is("zamroz|maksym|gorn|cap$|freez|max|nie drozs|limit") { if let Some((n, good)) = self.good(&cl.ws) { all.push((n + 8, vec![LawOp::PriceControl { good, max_price: Some(pct.unwrap_or(1.0)) }])); } }
        let mut best = all.into_iter().fold(None, |a: Guess, b| if a.as_ref().is_none_or(|a| b.0 > a.0) { Some(b) } else { a })?.1;
        for op in &mut best { self.modify(op, &cl, false); }
        Some(best)
    }
    fn modify(&self, op: &mut LawOp, cl: &Clause, alone: bool) -> bool {
        let slow = cl.is("w$|in$|do$|by$") && !cl.is("wiezien|prison|jail") && cl.nums.iter().any(|x| x.years() || x.months()) || cl.is("ciagu$|przez$|stopniow|okres przejsc|over$|within$|gradual|phase") || alone && cl.is("za$|od$|in$|after$");
        let span = cl.nums.iter().filter(|x| slow && x.kind == Kind::Plain).find_map(|x| if x.years() { Some((x.value * 12.0) as i32) } else if x.months() { Some(x.value as i32) } else { None }).or(cl.is("stopniow|gradual").then_some(60));
        let earned = cl.is("praw nabyt|nabyt praw|acquired right|vested right");
        let owed = if earned { Some(1.0) } else if cl.is("bez odszkod|bez rekompens|without compens|no compens") { Some(0.0) } else if cl.is("odszkod|rekompens|oddac skladk|oddac ludzi|zwroc skladk|zwrot skladk|compensat|refund|pay back|buy out|wykup") { Some(cl.nums.iter().find(|x| x.kind == Kind::Percent).map_or(1.0, |x| (x.value / 100.0).clamp(0.0, 1.0))) } else { None };
        let mut done = false;
        match op {
            LawOp::Institution { months, compensation, access, funding, provider, .. } => {
                if let Some(m) = span.or(earned.then_some(240)) { *months = m; done = true; }
                if let Some(x) = owed { *compensation = x; done = true; }
                if alone {
                    let mut pays = |f: Funding| { *funding = Some(f); if *provider == Some(Provider::Nobody) { *provider = None; } done = true; };
                    if cl.is(&self.k.signs.poorwho) { if cl.is(&self.k.signs.taxes) || cl.is("panstw|state|government|pomoc|oplac") { *access = Some(Access::Poor); done = true; } }
                    else if cl.is(&self.k.signs.taxes) { pays(Funding::Taxes); }
                    else if cl.is(&self.k.signs.insurance) { pays(Funding::Insurance); }
                    else if cl.is(&self.k.signs.pocket) || cl.is("placi$|placa$|zaplaci") && cl.is("kazdy|sam$|sami$|wlasn") { pays(Funding::Pocket); }
                }
            }
            LawOp::IndustryRule { months, compensation, .. } => { if let Some(m) = span { *months = m; done = true; } if let Some(x) = owed { *compensation = x; done = true; } }
            LawOp::Ban { months, penalty, enforcement, .. } => {
                if let Some(m) = span { *months = m; done = true; }
                if alone { if cl.is("wiezien|prison|jail") { *penalty = Penalty::Prison; done = true; } else if cl.is("kar smierc|death") { *penalty = Penalty::Death; done = true; } else if cl.is("grzywn|mandat|kara|fine$|fines$") { *penalty = Penalty::Fine; *enforcement = enforcement.max(0.55); done = true; } }
            }
            LawOp::Limit { months, .. } if alone => { if let Some(m) = span { *months = m; done = true; } done |= cl.is("grzywn|mandat|kara|fine$|penalt"); }
            LawOp::Levy { rate, amount, .. } if alone && cl.ws.iter().all(|w| w.parse::<f64>().is_ok() || touched(w, &self.k.fill) || touched(w, &self.k.signs.levy) || self.k.coins.contains_key(w) || touched(w, &self.k.signs.yearly) || touched(w, &self.k.signs.monthly)) => {
                if let Some(x) = cl.share() { *rate = (x.value / 100.0).min(1.0); *amount = 0.0; done = true; } else if let Some(x) = cl.sum() { *amount = self.worth(x) * self.a_year(cl); *rate = 0.0; done = true; }
            }
            LawOp::Benefit { condition, .. } if alone => { let c = if cl.is("pracuj|podejm prac|work") { "work" } else if cl.is("szczep|vaccin") { "vaccinated" } else if cl.is(&self.k.signs.poorwho) { "poor" } else { "" }; if !c.is_empty() { *condition = c.into(); done = true; } }
            _ => {}
        }
        done
    }
    fn text(&self, key: &str, x: &str) -> String { self.data.text(&self.w.settings.lang, &format!("reading.{key}")).replace("{x}", x) }
    fn refusal(&self, b: &str, key: &str, x: &str) -> String { format!("{} — {}", bare_text(b), self.text(key, x)) }
    pub fn guard(&self, s: &str) -> Option<&'static str> {
        let p = plain(s);
        let ws = words(&self.k.turned(&p));
        let first = |i: usize| ws.get(i).map_or("", String::as_str);
        if touched(first(0), &self.k.asks) && (p.trim_end().ends_with('?') || first(0) == "czy") || p.trim_end().ends_with('?') { return Some("question"); }
        let lead = if touched(first(0), "do$|we$|please$|prosze$|nalezy$|mamy$") { 1 } else { 0 };
        let g = &self.k.signs;
        if touched(first(lead), &self.k.keeps) && [&g.up, &g.down, &g.ban, &g.remove, &g.sell, &g.take, &g.levy, &g.allow].iter().any(|v| touched(first(lead + 1), v)) && !touched(first(lead + 1), "woln|wpuszcz|zezwal|pozwal|dopuszcz|nalezy|allow$|let$|permit") { return Some("keeps"); }
        let near = |i: usize| touched(first(i), "in$|w$|we$|na$|for$|dla$|within$|przez$|od$");
        if (0..ws.len()).any(|i| touched(first(i), &g.only) && near(i + 1)) && any(&ws, &format!("{}|{}|{}", g.steer, g.up, g.down)) && !any(&ws, "vat$ na|gotowk") { return Some("narrow"); }
        if any(&ws, &g.exempt) && any(&ws, &g.steer) && any(&ws, "osob|people|person|ludzi|mlod|young|under$|ponizej|rodzin|famil|emeryt|pensioner|student|matk|mother|nauczyciel|teacher|firm|compan") { return Some("narrow"); }
        if any(&ws, &g.vague) { return Some("vague"); }
        None
    }
    fn stray(&self, cl: &Clause, left: &[String], ops: &[LawOp]) -> Option<&'static str> {
        let harsh = ops.iter().any(|o| matches!(o, LawOp::Ban { on: true, .. } | LawOp::IndustryRule { .. } | LawOp::Institution { provider: Some(Provider::Nobody), .. }));
        let at = |w: &String| cl.ws.iter().position(|x| x == w).unwrap_or(0);
        if left.iter().any(|w| at(w) == 0 && ["ac", "ic", "yc"].iter().any(|t| w.ends_with(t))) { return Some("weak"); }
        let g = &self.k.signs;
        if left.iter().any(|w| touched(w, &g.body)) && (cl.is(&g.ban) || cl.is(&g.remove)) || left.iter().any(|w| at(w) == 0 && touched(w, &self.k.orders.dismiss)) { return Some("unknown"); }
        if !harsh { return None; }
        if cl.ws.windows(2).any(|p| touched(&p[0], "nad$|over$") && touched(&p[1], "miast|cities|city|town|wsia|wsi$|village")) { return Some("narrow"); }
        let town = "miast$|miastach$|miasta$|city$|cities$|towns$|town$|village|wsiach$";
        if (0..cl.ws.len()).any(|i| touched(&cl.ws[i], "in$|w$|we$") && cl.ws[i + 1..].iter().take(3).any(|w| touched(w, town) && !ops.iter().any(|o| self.about(o).is_some_and(|s| touched(w, &s))))) { return Some("narrow"); }
        if (0..cl.ws.len()).any(|i| touched(&cl.ws[i], "po$|after$|przed$|before$") && cl.ws.get(i + 1).and_then(|w| w.trim_end_matches("pm").trim_end_matches("am").parse::<f64>().ok()).is_some_and(|x| x <= 24.0) && !cl.ws.get(i + 2).is_some_and(|w| touched(w, "lat$|lata$|latach$|rok|mies|year|month|tyg|week|dni$|dniach$|day"))) { return Some("narrow"); }
        let verb = cl.ws.iter().position(|w| [&g.ban, &g.remove, &g.take, &g.hardban].iter().any(|v| touched(w, v)));
        let object: Vec<&String> = verb.map_or(vec![], |v| cl.ws[v + 1..].iter().take_while(|w| !touched(w, &self.k.narrow)).filter(|w| w.len() > 2 && !touched(w, &self.k.fill)).collect());
        if !object.is_empty() && object.iter().all(|o| left.contains(o)) { return Some("unknown"); }
        if ops.iter().any(|o| matches!(o, LawOp::Ban { label, .. } if label.is_empty())) && cl.ws.iter().any(|w| touched(w, &g.trades) && !ops.iter().any(|o| self.about(o).is_some_and(|s| touched(w, &s)))) { return Some("narrow"); }
        left.iter().any(|w| (1..=2).any(|d| at(w).checked_sub(d).is_some_and(|i| touched(&cl.ws[i], &self.k.narrow)))).then_some("narrow")
    }
    fn about(&self, op: &LawOp) -> Option<String> {
        let v = serde_json::to_value(op).ok()?;
        let id = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let named = |x: [&str; 2]| x.iter().flat_map(|n| words(&plain(n))).map(|w| stem(&w)).collect::<Vec<_>>().join("|");
        let matter = |kind: &str, id: &str| self.data.book.matter(kind, id).map_or(String::new(), |m| format!("{}|{}", m.say, named([&m.name_pl, &m.name_en])));
        let good = |id: &str| { let d = self.data.find_good(id).map_or(String::new(), |g| { let d = &self.data.goods[g.i()]; named([&d.name_pl, &d.name_en]) }); format!("{}|{d}", self.k.goods.iter().filter(|x| x.0 == id).map(|x| x.1.as_str()).collect::<Vec<_>>().join("|")) };
        Some(match op {
            LawOp::SetPolicy { policy, .. } => { let d = &self.data.policies[self.data.find_policy(policy)?.i()]; let say: Vec<&str> = [&self.k.policies, &self.k.against, &self.k.toward].iter().filter_map(|t| t.get(policy)).map(String::as_str).collect(); format!("{}|{}", say.join("|"), named([&d.name_pl, &d.name_en])) }
            LawOp::Ban { label, .. } | LawOp::Levy { label, .. } | LawOp::Limit { label, .. } if !label.is_empty() => return None,
            LawOp::Ban { subject, .. } => format!("{}|{}", matter("ban", subject), good(subject)),
            LawOp::Levy { base, .. } => matter("levy", base), LawOp::Benefit { who, .. } => matter("benefit", who), LawOp::Limit { matter: m, .. } => matter("limit", m),
            LawOp::Institution { institution, .. } => { let d = self.data.book.institution(institution)?; format!("{}|{}", d.say, named([&d.name_pl, &d.name_en])) }
            LawOp::IndustryRule { industry, .. } | LawOp::Subsidy { industry, .. } => { let d = &self.data.industries[self.data.find_industry(industry)?.i()]; format!("{}|{}", self.k.industries.iter().filter(|x| x.0.contains(industry)).map(|x| x.1.as_str()).collect::<Vec<_>>().join("|"), named([&d.name_pl, &d.name_en])) }
            LawOp::PriceControl { good: g, .. } => format!("{}|{}", good(g), self.data.book.of("limit").filter(|m| m.price.as_deref() == Some(g)).map(|m| m.say.as_str()).collect::<Vec<_>>().join("|")),
            LawOp::ExportBan { .. } => good(&id("good")),
            _ => return None,
        })
    }
    fn covers(&self, cl: &Clause, ops: &[LawOp], figures: bool) -> bool {
        let g = &self.k.signs;
        let about: Vec<String> = ops.iter().filter_map(|o| self.about(o)).collect();
        about.len() == ops.len() && !ops.iter().any(crate::reform::unset) && cl.ws.iter().all(|w| [&self.k.fill, &g.up, &g.down, &g.remove, &g.ban, &g.levy].iter().any(|s| touched(w, s)) || TIMES.iter().any(|t| touched(w, t.0)) || figures && (w.parse::<f64>().is_ok() || touched(w, "polow|half|halv|procent|percent")) || about.iter().any(|s| touched(w, s)))
    }
    fn idle(&self, cl: &Clause, ops: &[LawOp]) -> Option<(Vec<String>, f64)> {
        let g = &self.k.signs;
        let about: Vec<String> = ops.iter().map(|o| self.about(o)).collect::<Option<_>>()?;
        let known: Vec<&str> = [&g.pardon, &g.ban, &g.allow, &g.remove, &g.sell, &g.take, &g.local, &g.charity, &g.free, &g.pocket, &g.insurance, &g.taxes, &g.allwho, &g.poorwho, &g.insured, &g.levy, &g.benefit, &g.limit, &g.lift, &g.duty, &g.up, &g.down, &g.pit, &g.full, &g.own_use, &g.possess, &g.unpunished, &g.medical, &g.voluntary, &g.wage, &g.output, &g.points, &g.yearly, &g.monthly, &g.program, &g.incomes, &g.holds, &g.term, &g.steer, &g.make, &g.rich, &g.poor, &g.paying, &g.hourly, &g.daily, &g.weekly, &self.k.fight, &self.k.narrow, &self.k.above, &self.k.below].into_iter().map(String::as_str).collect();
        let known: Vec<&str> = known.into_iter().chain(cl.is(&g.steer).then_some(g.exempt.as_str())).collect();
        let free: Vec<&String> = cl.ws.iter().filter(|w| w.len() > 2 && !w.chars().any(|c| c.is_ascii_digit()) && !touched(w, &self.k.fill)).collect();
        let left: Vec<String> = free.iter().filter(|w| !known.iter().any(|s| touched(w, s)) && !about.iter().any(|s| touched(w, s)) && !self.k.coins.contains_key(w.as_str()) && self.k.numbers(w).is_empty()).map(|w| w.to_string()).collect();
        let strange = left.iter().filter(|w| !self.k.places.iter().any(|x| touched(w, &x.1))).count();
        Some((left, if free.is_empty() { 1.0 } else { 1.0 - strange as f64 / free.len() as f64 }))
    }
    fn reason(&self, b: &str) -> String {
        let cl = self.clause(b);
        if cl.is(&self.k.signs.levy) && cl.ws.len() <= 3 && self.matter(&cl.ws, "levy").is_none() { return self.refusal(b, "object", ""); }
        match self.policy(&cl.ws).filter(|x| x.0 >= 5) { Some((_, p, _)) => { let d = &self.data.policies[p.i()]; self.refusal(b, "way", if self.w.settings.lang == "pl" { &d.name_pl } else { &d.name_en }) } None => self.refusal(b, "vague", "") }
    }
    pub fn verb(&self, s: &str) -> String {
        let t: Vec<&str> = s.split_whitespace().collect();
        let at = t.iter().take(5).position(|w| { let ws = words(&plain(w)); !any(&ws, "polow|half") && [self.k.signs.ban.as_str(), &self.k.signs.allow, &self.k.signs.remove, &self.k.signs.sell, &self.k.signs.take, &self.k.signs.levy, &self.k.signs.up, &self.k.signs.down, &self.k.signs.make, "refund|dofinans|darmow|reimburs"].iter().any(|v| any(&ws, v)) });
        let p = plain(s);
        let governed = ["podatku ", "podatkow ", "oplaty ", "oplat ", "skladek ", "danin ", "akcyzy "].iter().any(|x| p.starts_with(x)) || p.ends_with(" tax") && !p.contains("a ") && at.is_some_and(|i| i + 1 == t.len());
        if governed { return String::new(); }
        at.map_or(String::new(), |i| t[..=i].join(" "))
    }
}

fn worthy(ear: &Ear, b: &str, v: &Option<Vec<LawOp>>) -> bool {
    let cl = ear.clause(b);
    !cl.nums.is_empty() || v.as_ref().is_some_and(|v| ear.idle(&cl, v).is_none_or(|(left, share)| share > 0.0 || left.is_empty()))
}
fn bare_text(b: &str) -> &str { b.trim().trim_matches(|c: char| ".,;!".contains(c)) }
pub fn pieces(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = vec![String::new()];
    for (i, ch) in chars.iter().enumerate() {
        let digit = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(|x| x.is_ascii_digit());
        let split = match ch { ';' | '\n' | '!' => true, '.' | ',' => !(digit(i.checked_sub(1)) && digit(Some(i + 1))), _ => false };
        if split { out.push(String::new()); } else if let Some(l) = out.last_mut() { l.push(*ch); }
    }
    out.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}
pub fn conjuncts(s: &str, ordinal: &str) -> Vec<String> {
    let verbal = s.contains(" ma ") || s.contains(" są ") || s.contains(" była ") || s.contains(" by ") || s.contains(" żeby ");
    let english = [" the ", " of ", " for ", " by a ", " to a ", " with ", " an "].iter().any(|x| s.contains(x));
    let mut v = vec![s.to_string()];
    for sep in [" oraz ", " i ", " and ", " a ", " ale ", " but "] { if sep == " a " && (!verbal || english) { continue; } v = v.iter().flat_map(|x| x.split(sep).map(String::from).collect::<Vec<_>>()).collect(); }
    let mut out: Vec<String> = vec![];
    for x in v.iter().map(|x| x.trim()).filter(|x| !x.is_empty()) {
        match out.last_mut().filter(|l| any(&words(&plain(l.rsplit(' ').next().unwrap_or_default())), ordinal)) { Some(l) => { l.push_str(if s.contains(" and ") { " and " } else { " i " }); l.push_str(x); } None => out.push(x.to_string()) }
    }
    out
}
fn same_subject(a: &LawOp, b: &LawOp) -> bool {
    match (a, b) {
        (LawOp::SetPolicy { policy: x, .. }, LawOp::SetPolicy { policy: y, .. }) | (LawOp::Institution { institution: x, .. }, LawOp::Institution { institution: y, .. }) | (LawOp::Ban { subject: x, .. }, LawOp::Ban { subject: y, .. })
        | (LawOp::Limit { matter: x, .. }, LawOp::Limit { matter: y, .. }) | (LawOp::Levy { base: x, .. }, LawOp::Levy { base: y, .. }) | (LawOp::Benefit { who: x, .. }, LawOp::Benefit { who: y, .. }) | (LawOp::IndustryRule { industry: x, .. }, LawOp::IndustryRule { industry: y, .. }) => x == y && x != "other",
        (LawOp::ChangeRegime { .. }, LawOp::ChangeRegime { .. }) => true,
        (LawOp::Border { country: a, matter: x, .. }, LawOp::Border { country: b, matter: y, .. }) => a == b && x == y,
        _ => a == b,
    }
}
fn merge(out: &mut Vec<LawOp>, op: LawOp) {
    if let LawOp::Institution { institution, provider, funding, access, scope, months, compensation } = &op {
        if let Some(LawOp::Institution { provider: a, funding: b, access: c, scope: d, months: m, compensation: x, .. }) = out.iter_mut().find(|o| matches!(o, LawOp::Institution { institution: q, .. } if q == institution)) {
            *a = provider.or(*a); *b = funding.or(*b); *c = access.or(*c); *d = scope.or(*d); *m = (*m).max(*months); *x = x.max(*compensation);
            return;
        }
    }
    if matches!(op, LawOp::ChangeRegime { regime: Regime::Autocracy }) && out.iter().any(|o| matches!(o, LawOp::ChangeRegime { .. })) { return; }
    out.retain(|o| !same_subject(o, &op));
    out.push(op);
}

pub struct Heard { pub ops: Vec<LawOp>, pub lost: Vec<String>, pub unread: Vec<String> }
pub fn draft_from_text(w: &World, data: &GameData, c: CountryId, text: &str) -> (Vec<LawOp>, Vec<String>) { let h = listen(w, data, c, text); (h.ops, h.lost) }
pub fn listen(w: &World, data: &GameData, c: CountryId, text: &str) -> Heard {
    let ear = Ear::new(w, data, c);
    let turn = |spell: bool| { ear.spell.set(spell); let (ops, lost) = hear(&ear, text); Heard { ops, lost, unread: ear.unread.take() } };
    let first = turn(false);
    if murky(&first.ops, &first.lost) == 0 { return first; }
    let second = turn(true);
    if murky(&second.ops, &second.lost) < murky(&first.ops, &first.lost) { second } else { first }
}
pub fn murky(ops: &[LawOp], lost: &[String]) -> usize { lost.len() * 2 + ops.iter().filter(|o| crate::reform::unset(o)).count() + if ops.is_empty() { 100 } else { 0 } }
pub fn hear(ear: &Ear, text: &str) -> (Vec<LawOp>, Vec<String>) {
    ear.unread.borrow_mut().clear();
    hear_out(ear, &joined(ear, text))
}
fn joined(ear: &Ear, text: &str) -> String {
    let toks: Vec<&str> = text.split_inclusive(char::is_whitespace).collect();
    let act = |i: usize| toks.get(i).is_some_and(|t| words(&plain(t)).first().is_some_and(|w| touched(w, &ear.k.signs.acts)));
    let link = |i: usize| toks.get(i).is_some_and(|t| ["i", "oraz", "lub", "and", "or", "&"].contains(&t.trim()));
    let mut out = String::new();
    let mut i = 0;
    while i < toks.len() {
        if act(i) && toks[i].trim_end().ends_with(',') && act(i + 1) { i += 1; } else if act(i) && link(i + 1) && act(i + 2) { i += 3; } else { out.push_str(toks[i]); i += 1; }
    }
    out
}
fn apart(ear: &Ear, bits: &[String]) -> (Vec<LawOp>, Vec<String>) {
    let (mut ops, mut lost): (Vec<LawOp>, Vec<String>) = (vec![], vec![]);
    let mut verb = String::new();
    for b in bits {
        let own = ear.verb(b);
        let (o, l) = hear_out(ear, &if own.is_empty() && !verb.is_empty() { format!("{verb} {b}") } else { b.clone() });
        for op in o { merge(&mut ops, op); }
        lost.extend(l);
        if !own.is_empty() { verb = own; }
    }
    (ops, lost)
}
fn hear_out(ear: &Ear, text: &str) -> (Vec<LawOp>, Vec<String>) {
    if let Some(why) = ear.guard(text) { return (vec![], vec![ear.refusal(text, why, "")]); }
    if let Some(v) = ear.swap(text).or_else(|| ear.priority(text)) { return (v, vec![]); }
    let (mut ops, mut lost): (Vec<LawOp>, Vec<String>) = (vec![], vec![]);
    let vague = |v: &Option<Vec<LawOp>>| v.as_ref().is_none_or(|v| v.iter().any(crate::reform::unset));
    let mut inner = String::new();
    let mut place: Option<&InstitutionDef> = None;
    let mut lead = String::new();
    let mut head = String::new();
    for part in pieces(text) {
        if let Some(why) = ear.guard(&part) { lost.push(ear.refusal(&part, why, "")); continue; }
        let opening = words(&plain(&part));
        let bare = opening.iter().find(|w| !["ale", "a", "but", "and", "i", "lecz"].contains(&w.as_str()));
        if !ops.is_empty() && !opening.is_empty() && opening.iter().all(|w| touched(w, &ear.k.signs.emphasis) || ["i", "a", "and"].contains(&w.as_str())) { continue; }
        if !ops.is_empty() && ear.clause(&part).is(&ear.k.signs.paid_by) { continue; }
        if !ops.is_empty() && bare.is_some_and(|w| touched(w, &ear.k.keeps)) && ear.verb(&part).is_empty() { continue; }
        let bits: Vec<String> = conjuncts(&part, &ear.k.signs.ordinal).into_iter().enumerate().filter(|(i, b)| { let ws = words(&plain(b)); *i == 0 || !ws.iter().all(|w| touched(w, &ear.k.signs.emphasis)) && !(touched(ws.first().map_or("", String::as_str), &ear.k.keeps) && ear.verb(b).is_empty()) }).map(|x| x.1).collect();
        let (kept, bits): (Vec<String>, Vec<String>) = bits.into_iter().partition(|b| ear.stays(b));
        let mut saved: Vec<(String, Vec<LawOp>)> = vec![];
        let mut narrowed = !kept.is_empty();
        lost.extend(kept.iter().map(|b| ear.refusal(b, "keeps", "")));
        let bits: Vec<String> = bits.into_iter().filter_map(|b| {
            let Some((order, rest)) = ear.aside(&b) else { return Some(b) };
            if ear.parse(&b).is_some_and(|v| v.iter().any(|o| matches!(o, LawOp::ChangeRegime { .. }))) { return Some(b); }
            narrowed = true;
            let (all, kept) = (ear.parse(&order).unwrap_or_default(), ear.parse(&format!("{} {rest}", ear.verb(&order))).unwrap_or_default());
            if !all.iter().any(|o| kept.iter().any(|k| same_subject(o, k))) { lost.push(ear.refusal(&b, "narrow", "")); return None; }
            saved.push((order.clone(), kept));
            Some(order)
        }).collect();
        let part = if narrowed { bits.join(" oraz ") } else { part };
        let mut parsed: Vec<Option<Vec<LawOp>>> = vec![];
        let mut borrowed: Vec<bool> = vec![];
        for b in &bits {
            if ear.guard(b).is_some() { parsed.push(None); continue; }
            let cl = ear.clause(b);
            let named = ear.institution(&cl.ws).map(|x| x.1);
            let source = named.is_none() && cl.is("finansow|oplacan|financed|funded|paid for");
            let mut got = match place.filter(|_| source) { Some(d) => ear.parse(&format!("{} {b}", d.name_pl)), None => ear.parse(b) };
            if let Some((_, k)) = saved.iter().find(|x| x.0 == *b) { got = got.map(|v| v.into_iter().filter(|o| !k.iter().any(|k| same_subject(o, k))).collect()); }
            if named.is_some() { place = named; }
            if source && !vague(&got) { parsed.push(got); continue; }
            borrowed.resize(parsed.len(), false);
            borrowed.push(vague(&got));
            let own = ear.verb(b);
            let noun = !own.is_empty() && !inner.is_empty() && any(&words(&plain(&own)), &ear.k.signs.levy) && words(&plain(&own)).iter().all(|w| touched(w, &ear.k.signs.levy) || touched(w, &ear.k.fill));
            if noun && any(&words(&plain(&inner)), &format!("{}|{}", ear.k.signs.remove, ear.k.signs.down)) { let more = ear.parse(&format!("{inner} {b}")); if !vague(&more) { parsed.push(more); continue; } }
            if own.is_empty() && !head.is_empty() && vague(&got) && words(&plain(b)).first().is_some_and(|w| touched(w, "od$|na$|on$|of$")) { let more = ear.parse(&format!("{head} {b}")); if !vague(&more) && worthy(ear, b, &more) { got = more; } }
            if own.is_empty() && !lead.is_empty() && vague(&got) { let more = ear.parse(&format!("{lead} {b}")); if !vague(&more) && worthy(ear, b, &more) { got = more; } }
            if own.is_empty() && !inner.is_empty() { let more = ear.parse(&format!("{inner} {b}")); if !vague(&more) && worthy(ear, b, &more) && got.as_ref().is_none_or(|g| matches!((g.first(), more.as_ref().and_then(|m| m.first())), (Some(a), Some(b)) if same_subject(a, b))) { got = more; } }
            let stub = b.rsplit_once(' ').map_or(String::new(), |x| x.0.to_string());
            if parsed.is_empty() { let toks: Vec<&str> = b.split_whitespace().collect(); head = toks.iter().position(|t| touched(&plain(t), "od$|na$|on$|of$")).map_or(String::new(), |i| toks[..i].join(" ")); }
            if !own.is_empty() { inner = own; lead = stub; } else if !stub.is_empty() && !inner.is_empty() && !vague(&got) { lead = format!("{inner} {stub}"); }
            parsed.push(got);
        }
        let whole = if bits.len() > 1 && saved.is_empty() { ear.parse(&part) } else { None };
        let fresh = whole.as_ref().is_some_and(|v| v.iter().any(|o| !parsed.iter().flatten().flatten().any(|p| same_subject(o, p))));
        let (from, missed) = (ops.len(), lost.len());
        let covered = |b: &String| whole.as_ref().is_some_and(|v| ear.covers(&ear.clause(b), v, true));
        let single = bits.iter().skip(1).all(|b| ear.verb(b).is_empty());
        let split = parsed.iter().filter(|v| !vague(v)).flatten().flatten().any(|p| whole.as_ref().is_some_and(|v| !v.iter().any(|o| same_subject(o, p))));
        if bits.len() > 1 && single && !split && bits.iter().all(covered) {
            for op in whole.into_iter().flatten() { merge(&mut ops, op); }
        } else if fresh && single && !vague(&whole) && parsed.iter().any(vague) && !bits.iter().any(|b| ear.guard(b).is_some()) {
            let tail = ear.clause(&part);
            for mut op in whole.into_iter().flatten() { ear.modify(&mut op, &tail, true); merge(&mut ops, op); }
            for op in parsed.into_iter().filter(|v| !vague(v)).flatten().flatten() { if !ops.iter().any(|o| same_subject(o, &op)) { merge(&mut ops, op); } }
        } else {
            borrowed.resize(bits.len(), false);
            for ((b, got), lent) in bits.iter().zip(parsed).zip(borrowed) {
                if let Some(why) = ear.guard(b) { lost.push(ear.refusal(b, why, "")); continue; }
                if lent && ops.last().is_some_and(|o| ear.verb(b).is_empty() && !matches!(o, LawOp::Institution { .. }) && ear.covers(&ear.clause(b), std::slice::from_ref(o), false)) { continue; }
                let refund = ear.clause(b).is("oddac skladk|oddac ludzi|zwroc skladk|zwrot skladk|pay back|refund") && matches!(ops.last(), Some(LawOp::Institution { .. }));
                if vague(&got) || refund { let cl = ear.clause(b); if ops.last_mut().is_some_and(|last| ear.modify(last, &cl, true)) { continue; } }
                match got { Some(v) => for op in v { merge(&mut ops, op); }, None => if ops.len() == from || !words(&plain(b)).iter().all(|w| touched(w, &ear.k.fill)) { lost.push(ear.reason(b)) } }
            }
        }
        if bits.len() > 1 && ops.len() > from { for b in &bits {
            if lost[missed..].iter().any(|l| l.starts_with(bare_text(b))) { continue; }
            if ear.idle(&ear.clause(b), &ops[from..]).is_some_and(|(left, share)| share <= 0.0 && left.len() > 1) { lost.push(ear.reason(b)); }
        } }
        let failed: Vec<&String> = bits.iter().filter(|b| lost[missed..].iter().any(|l| l.starts_with(bare_text(b)))).collect();
        let cl = if failed.is_empty() || failed.len() == bits.len() { ear.clause(&part) } else { ear.clause(&bits.iter().filter(|b| !failed.contains(b)).cloned().collect::<Vec<_>>().join(" ")) };
        if let Some((left, share)) = ops.get(from.min(ops.len())..).filter(|v| !v.is_empty()).and_then(|v| ear.idle(&cl, v)) {
            if let Some(why) = ear.stray(&cl, &left, &ops[from..]).or((share < ear.k.doses.weak).then_some("weak")) {
                ops.truncate(from);
                lost.truncate(missed);
                if bits.len() > 1 { let (o, l) = apart(ear, &bits); for op in o { merge(&mut ops, op); } lost.extend(l); } else { lost.push(ear.refusal(&part, why, "")); }
            }
            else if lost.is_empty() { ear.unread.borrow_mut().extend(left); }
        }
    }
    if ear.clause(text).is("praw nabyt|nabyt praw|acquired right|vested right") { for op in &mut ops { if let LawOp::Institution { months, compensation, .. } = op { *compensation = 1.0; *months = (*months).max(240); } } }
    (ops, lost)
}

pub fn alternatives(ops: &[LawOp]) -> Vec<Vec<LawOp>> {
    let mut out = vec![];
    for (i, op) in ops.iter().enumerate() {
        let new = match op.clone() {
            LawOp::Institution { institution, provider: Some(Provider::Firms), access, scope, months, compensation, .. } => LawOp::Institution { institution, provider: Some(Provider::Firms), funding: Some(Funding::Taxes), access, scope, months, compensation },
            LawOp::Institution { institution, provider: Some(Provider::Nobody), access, scope, months: 0, .. } => LawOp::Institution { institution, provider: Some(Provider::Nobody), funding: None, access, scope, months: 120, compensation: 1.0 },
            LawOp::IndustryRule { industry, rule: Rule::State, compensation, months } => LawOp::IndustryRule { industry, rule: Rule::State, compensation: if compensation > 0.5 { 0.0 } else { 1.0 }, months },
            LawOp::Ban { subject, label, on: true, penalty: Penalty::Fine, enforcement, months } => LawOp::Ban { subject, label, on: true, penalty: Penalty::Prison, enforcement: enforcement.max(0.8), months },
            _ => continue,
        };
        let mut v = ops.to_vec();
        v[i] = new;
        if v != ops { out.push(v); }
    }
    out.truncate(3);
    out
}
