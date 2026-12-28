use crate::{agenda, laws, speech::{self, Clause, Ear, any, plain, words}};
use ni_core::prelude::*;

pub const WORDS: &str = "miedzymorz|intermarium|federacj|sojusz|przymierz|alliance|dyplomat|diplomatic|ambasad|embassy|ambassador|stosunk|zazada|zadamy|domaga|ultimatum|demand|wojne|wojna|wojny|wypowiedz|traktat|treaty|reparac|reparation|odmow|refus|elektrown|europejsk|european|polnocnoatlant|mobilizac|dyplomatycz";
const LEAVE: &str = "wyjsci|wyjsc|wyjdz|wychodz|wystap|wystep|opusc|opuszcz|wycofa|wypisa|koniec$ czlonk|exit|leave|leaving|quit|withdraw|polexit|frexit|germexit|huexit|italexit";
const JOIN: &str = "wstap|przystap|dolacz|wejsci|wejsc|akcesj|join|enter|accession|czlonkostw|membership";
const BREAK: &str = "zerwa|zrywa|zerwij|zerwac|break|cut$|sever|end$ diplom|koniec$ stosunk";
const BLOCS: &[(&str, &str)] = &[("EU", "ue$|unia europ|unii europ|unie europ|unii$|unie$|unia$|eu$|european union|polexit|frexit|germexit|huexit|italexit|brukse"), ("NATO", "nato$|sojusz polnocnoatlant|pakt polnocnoatlant|north atlantic"), ("BRICS", "brics"), ("EFTA", "efta$"), ("SCO", "szanghajsk|sco$|shanghai"), ("CSTO", "csto$|odkb"), ("EAEU", "eurazjat|eaeu|eurasian")];
const TOPICS: &[(&str, &str)] = &[("green_deal", "zielon lad|green deal"), ("treaty", "traktat|treaty|treaties"), ("common_army", "wspoln armi|armi europejsk|armia europejsk|european army|common army|eu army"), ("migration", "pakt migrac|relokac|migration pact|relocation"), ("primacy", "pierwszenstw konstyt|wyzszosc konstyt|nadrzedn konstyt|primacy|supremacy")];
const SEA: [&str; 11] = ["LTU", "LVA", "EST", "CZE", "SVK", "HUN", "ROU", "BGR", "HRV", "SVN", "UKR"];
const REFUSED: [&str; 16] = ["w przypadku odmowy", "w razie odmowy", "gdy odmow", "gdyby odmow", "jesli odmow", "jezeli odmow", "a jak odmow", "jak odmow", "a jak nie", "jesli nie", "jezeli nie", "w przeciwnym razie", "if they refuse", "if refused", "in case of refusal", "or else"];
const PROJECTS: &[(&str, &str, Option<&str>)] = &[
    ("blok jadrow|bloki jadrow|blokow jadrow|elektrown jadrow|elektrown atomow|reaktor|nuclear plant|nuclear power|nuclear reactor|nuclear station", "power_plant", Some("power_nuclear")), ("elektrown weglow|coal plant|coal power", "power_plant", Some("power_coal")), ("elektrown gazow|gas plant|gas power", "power_plant", Some("power_gas")), ("farm wiatr|wiatrak|elektrown sloneczn|wind farm|solar farm", "power_plant", Some("power_renewable")),
    ("gazoport|lng$", "lng", None), ("gazociag|gas pipeline", "pipeline_gas", None), ("ropociag|oil pipeline", "pipeline_oil", None), ("kolej|tor kolej|railway|high speed rail", "rail", None), ("autostrad|drog ekspres|motorway|highway", "road", None), ("port$|portu$|porty$|seaport|harbour", "port", None), ("szpital|hospital", "hospital", None), ("uniwersyt|universit", "university", None), ("fabryk|factory|factories", "factory", None), ("swiatlowod|fibre|broadband", "digital", None),
];

const SACK: &str = "zwolnij|zwolnic|zwalnia|odwolaj|odwolac|odwoluj|zdymisj|dymisj|wyrzuc|wywal|dismiss|fire$|firing|sack$|get$ rid|remove";
const NAME: &str = "mianuj|mianow|powolaj|powolac|powoluj|zostani|appoint|nominat|make$|name$";
const POSTS: &[(&str, &str)] = &[
    ("foreign", "minist spraw zagran|szef dyplomac|foreign minist|foreign secretar|minist of foreign"), ("interior", "minist spraw wewn|interior minist|minist of interior|home secretar"), ("finance", "minist finans|finance minist|minist of finance|treasury secretar"),
    ("defense", "minist obron|defence minist|defense minist|minist of defen|defense secretar|defence secretar"), ("justice", "minist sprawiedliw|justice minist|minist of justice"), ("economy", "minist gospodark|economy minist|minist of econom"), ("education", "minist edukac|minist oswiat|education minist|minist of education"),
    ("health", "minist zdrow|health minist|minist of health|health secretar"), ("energy", "minist energi|energy minist|minist of energy"), ("intelligence_chief", "szef wywiad|szefa wywiad|intelligence chief|chief of intelligence|spy chief"), ("army_chief", "dowodc armi|szef sztab|szefa sztab|army chief|chief of staff"),
    ("central_bank_governor", "prezes bank central|prezesa bank central|prezes nbp|prezesa nbp|central bank governor|governor of central|governor of the"),
];

#[derive(Clone, Debug)]
pub struct Deed { pub action: &'static str, pub params: Value, pub refused: bool }

fn places(ear: &Ear, ws: &[String]) -> Vec<String> {
    let me = &ear.w.country(ear.c).iso3;
    let mut found: Vec<(usize, String)> = vec![];
    let mut note = |at: usize, iso: &str| if iso != me && ear.data.find_country(iso).is_some() && !found.iter().any(|f| f.1 == iso) { found.push((at, iso.to_string())); };
    let mut used = vec![false; ws.len()];
    for (iso, say) in &ear.k.places { for (i, _) in ws.iter().enumerate() { let n = if say.split('|').any(|s| s.contains(' ') && any(&ws[i..(i + 2).min(ws.len())], s)) { 2 } else { 1 }; if any(&ws[i..(i + n).min(ws.len())], say) { note(i, iso); used[i] = true; } } }
    for i in 0..ws.len() { if used[i] { continue; } for d in &ear.data.countries { if ear.k.places.iter().any(|p| p.0 == d.iso3) { continue; } let k = words(&plain(&d.name_pl)).iter().filter(|x| x.len() > 2).count().max(1); let part = &ws[i..(i + k).min(ws.len())]; if ear.named(part, [&d.name_pl, &d.name_en]) >= 4 { note(i, &d.iso3); } } }
    found.sort();
    found.into_iter().map(|f| f.1).collect()
}
fn threat(cl: &Clause) -> &'static str { if cl.is("atomow|nuklear|nuclear") { "nuclear" } else if cl.is("wojn|war$|napas|zaatak|attack|invad") { "war" } else if cl.is("stosunk|zerw|diplomat") { "break_relations" } else if cl.is("pomoc|aid$") { "end_aid" } else { "sanctions" } }

fn coin(cl: &Clause, leave: bool) -> Option<Value> {
    let rate = cl.is("kurs|exchange rate|peg$|pegged|currency|walut|zlot");
    if rate && cl.is("plynn|uwoln|floating|free float|float$") { return Some(json!({"regime": "float"})); }
    let sum = cl.ws.iter().any(|x| x.parse::<f64>().is_ok());
    let anchor = if cl.is("euro$|eurozone|eur$") { "EUR" } else if cl.is("dolar|dollar|usd$") { "USD" } else if cl.is("frank$|franka$|franc$") && cl.is("szwajcar|swiss") { "CHF" } else { "" };
    if rate && cl.is("sztywn|staly|stalego|stala|powiaz|zwiaz|peg$|pegged|fixed") { return Some(json!({"regime": "peg", "anchor": if anchor.is_empty() { "EUR" } else { anchor }})); }
    if anchor.is_empty() || sum || !cl.is("przyj|wprowadz|przejsc|przechodz|strefa|strefy|strefe|adopt|join|introduc|zamiast zlot|zastap|replace|eurozone|euroizac|dolaryzac|dollari|zadn|nie$|no$|wlasn walut") { return None; }
    if leave || cl.is("zadn|nie$|no$") { return Some(json!({"regime": "float"})); }
    Some(json!({"regime": if anchor == "EUR" { "union" } else { "adopted" }, "anchor": anchor}))
}

fn staff(ear: &Ear, cl: &Clause) -> Option<(&'static str, Value)> {
    let (w, c) = (ear.w, ear.c);
    let known = |p: PersonId| w.person(p).active() && ["pl", "en"].iter().any(|l| ear.named(&cl.ws, [spelled(&w.person(p).last, l); 2]) >= 3);
    let post = POSTS.iter().find(|p| cl.is(p.1)).map(|p| p.0);
    if let Some(o) = post.and_then(Office::parse).filter(|_| cl.is(NAME)) {
        if let Some(who) = crate::government::nominees(w, c, Viewer { country: Some(c), omniscient: false }, o).into_iter().find(|p| known(*p)) { return Some(("politics.appoint", json!({"office": o.id(), "person": EntityRef::Person(who)}))); }
    }
    if !cl.is(SACK) { return None; }
    let office = post.or_else(|| if cl.is("podat|oplat|sklad|tax|fee$|fees$|vat$") { None } else { w.country(c).politics.offices.iter().find(|x| crate::actions::filled(x.0) && known(x.1)).map(|x| x.0.id()) })?;
    Some(("politics.dismiss", json!({"office": office})))
}
pub fn called(w: &World, data: &GameData, lang: &str, action: &str, params: &Value) -> String {
    let name = data.text(lang, &format!("action.{action}")).to_string();
    if !matches!(action, "politics.appoint" | "politics.dismiss") { return name; }
    let Some(office) = params["office"].as_str().and_then(Office::parse) else { return name };
    let person = params["person"].as_str().and_then(|p| match p.parse() { Ok(EntityRef::Person(p)) if p.i() < w.people.len() => Some(w.person(p).called(lang)), _ => None });
    let what = data.text(lang, &format!("office.{}", office.id())).to_string();
    format!("{name}: {}", person.map_or(what.clone(), |p| format!("{p}, {what}")))
}

pub fn deeds(ear: &Ear, text: &str, hint: &[String]) -> Vec<Deed> {
    let low = plain(text);
    let cut = REFUSED.iter().filter_map(|m| low.find(m).map(|i| (i, m.len()))).min();
    let chars: Vec<char> = text.chars().collect();
    let (first, second) = match cut { Some((i, n)) => (chars[..low[..i].chars().count().min(chars.len())].iter().collect::<String>(), Some(chars[(low[..i + n].chars().count()).min(chars.len())..].iter().collect::<String>())), None => (text.to_string(), None) };
    let cl = ear.clause(&first);
    let here = places(ear, &cl.ws);
    let who = if here.is_empty() { hint.to_vec() } else { here.clone() };
    let mut out: Vec<Deed> = vec![];
    let mut push = |action: &'static str, params: Value| out.push(Deed { action, params, refused: false });
    let bloc = BLOCS.iter().find(|b| cl.is(b.1)).map(|b| b.0);
    let topic = TOPICS.iter().find(|t| cl.is(t.1)).map(|t| t.0);
    let leave = cl.is(LEAVE);
    let against = leave || cl.is("wypowiedz|odrzuc|zerwa|koniec$|precz|nie$|stop$|reject|scrap|end$|no$|rezygnac|zrezygn");
    let force = cl.is("wojn|najazd|napas|zaatak|podbi|zbombard|declare war|war on|attack|invade|conquer") && !cl.is("wojn celn|trade war|zakoncz|end$|koniec$|unik");
    if let Some((action, params)) = staff(ear, &cl) { push(action, params); }
    else if let Some(d) = cl.is("zazada|zadam|zadac|domag|ultimatum|demand|zwrot$|zwroc").then(|| who.first()).flatten() {
        let what = if cl.is("reparac|odszkod|trybut|zaplac|kontrybuc|reparation|tribute|pay$") { "tribute" } else if cl.is("wycofa|withdraw|wojsk z") { "withdraw" } else if cl.is("znies sankc|zniesien sankc|lift sanction") { "lift_sanctions" } else if cl.is("wystap sojusz|opusc sojusz|leave alliance") { "leave_alliance" } else if cl.is("program atom|program jadr|program nukle|nuclear program|atomic program") { "end_atom" } else if cl.is("ustap spor|ustapien spor|zrzec roszcz|zrzeczen roszcz|give way disput|drop claim|renounce claim") { "yield_dispute" } else if cl.is("otwar ryn|otworz ryn|open market") { "open_market" } else { "return_object" };
        let region = ear.data.countries.iter().find(|c| c.iso3 == *d).and_then(|_| { let id = ear.data.find_country(d)?; ear.w.country(id).regions.iter().map(|r| r.id).find(|r| { let n = ear.w.name(ear.data, EntityRef::Region(*r), "pl"); ear.named(&cl.ws, [&n, &n]) >= 5 && !places(ear, &words(&plain(&n))).contains(d) }) });
        let means = second.as_ref().map_or(threat(&cl), |s| threat(&ear.clause(s)));
        let mut p = json!({"country": d, "demand": what, "means": means, "months": 6});
        if let Some(r) = region { p["demand"] = json!("cede_region"); p["region"] = json!(EntityRef::Region(r)); }
        else if what == "return_object" { let object: Vec<&str> = first.split_whitespace().filter(|x| { let w = ear.clause(x); !w.is("zazada|zadam|zadac|domag|ultimatum|demand|zwrot|zwroc|od$|from$|the$|of$|that$|return") && places(ear, &w.ws).is_empty() }).collect(); p["object"] = json!(object.join(" ").trim_matches(|c: char| !c.is_alphanumeric())); }
        push("nations.demand", p);
    }
    else if topic.is_some() && !cl.is("klimat|climate") && (bloc.is_some() || topic != Some("treaty") || cl.is("lizbon|lisbon|maastricht")) { push("nations.bloc_stance", json!({"bloc": bloc.unwrap_or("EU"), "topic": topic, "stance": if topic == Some("primacy") || against { "reject" } else { "support" }})); }
    else if let Some(b) = bloc.filter(|_| leave) { push("nations.bloc", json!({"bloc": b, "step": "leave"})); }
    else if let Some(b) = bloc.filter(|_| cl.is(JOIN)) { push("nations.bloc", json!({"bloc": b, "step": "apply"})); }
    else if let Some(p) = coin(&cl, leave) { push("economy.currency_regime", p); }
    else if cl.is("stosunk|dyplomat|ambasad|relacj|diplomat|ties$|embassy|ambassador|relations") && !who.is_empty() {
        let step = if cl.is("ambasador|ambassador|dyplomatow$|diplomats") && cl.is("wydal|wyrzuc|expel|odesl|kick out|throw out") { "expel" } else if cl.is(BREAK) || cl.is("zamkn|close") { "break" } else if cl.is("przywroc|nawiaz|odnow|restore|resume") { "restore" } else { "" };
        if !step.is_empty() { for k in &who { push("nations.diplomatic_ties", json!({"country": k, "step": step})); } }
    }
    else if cl.is("miedzymorz|intermarium|trojmorz|federacj|konfederacj|nowy sojusz|nowa unia|nowa unie|nowy blok|blok panstw|new alliance|new union|new bloc|federation") {
        let members: Vec<String> = if here.is_empty() { SEA.iter().filter(|x| **x != ear.w.country(ear.c).iso3).map(|x| x.to_string()).collect() } else { here.clone() };
        let name = if cl.is("miedzymorz|intermarium") { ear.data.text(&ear.w.settings.lang, "bloc.intermarium") } else if cl.is("trojmorz") { ear.data.text(&ear.w.settings.lang, "bloc.three_seas") } else { first.trim() };
        push("nations.found_bloc", json!({"name": name.chars().take(60).collect::<String>(), "members": members, "kind": if cl.is("federacj|konfederacj|unia$|unie$|union|federation") { "union" } else { "alliance" }}));
    }
    else if force && !who.is_empty() { for k in &who { push("nations.war", json!({"country": k, "goal": if cl.is("obali|zmian rzad|zmian wladz|topple|regime") { "regime" } else { "punish" }})); } }
    else if cl.is("zolnierz|wojsk$|wojska$|troops|soldiers") && cl.is("zadn|nie wysyl|nie wysl|bez$|no$|never|keep out") && !who.is_empty() { for k in &who { push("nations.pledge", json!({"country": k, "what": "no_troops"})); } }
    else if cl.is("sojusz|przymierz|alliance|ally$|pakt|pact|wolny handel|wolnym handl|free trade") && !who.is_empty() {
        let kind = if cl.is("wolny handel|wolnym handl|free trade") { "free_trade" } else if cl.is("nieagres|non aggression") { "non_aggression" } else if cl.is("obronn|defence pact|defense pact") { "defense_pact" } else { "alliance" };
        for k in &who { push(if cl.is(BREAK) || against && !cl.is("nie$") { "nations.end_treaty" } else { "nations.treaty" }, json!({"country": k, "kind": kind})); }
    }
    else if cl.is("sankcj|sanction") && !who.is_empty() { for k in &who { if cl.is("znies|zniesien|lift|end$") { push("nations.lift_sanctions", json!({"country": k})); } else { push("nations.sanction", json!({"country": k, "scope": if cl.is("technolog") { "technology" } else if cl.is("energ|gaz|rop") { "energy" } else if cl.is("bank|finans") { "finance" } else { "everything" }})); } } }
    else if cl.is("bomb atom|bron atom|broni atom|glowic|nuclear weapon|nuclear bomb|atom bomb|nukes") && !cl.is("zakaz|zadn|ban$") { push("nations.nuclear_program", json!({"share": 0.003})); }
    else if cl.is("mobilizac|mobilize|mobilise|mobilization") { push("nations.mobilize", json!({"level": if cl.is("czesciow|partial") { "partial" } else if cl.is("koniec$|end$") { "peace" } else { "full" }})); }
    else if cl.is("budow|wybud|zbud|postaw|build|construct") { if let Some((_, kind, industry)) = PROJECTS.iter().find(|x| cl.is(x.0)) { let mut p = json!({"kind": kind, "count": cl.count().unwrap_or(1.0).clamp(1.0, 100.0)}); if let Some(i) = industry { p["industry"] = json!(i); } push("economy.project", p); } }
    if let Some(s) = second { let near = if here.is_empty() { hint.to_vec() } else { here }; for d in deeds(ear, &s, &near) { out.push(Deed { refused: true, ..d }); } }
    out
}

pub fn split(text: &str) -> (Option<String>, Vec<String>) {
    let number = |t: &str| t.len() > 1 && t.trim_end_matches(['.', ')']).len() < t.len() && t.trim_end_matches(['.', ')']).chars().all(|c| c.is_ascii_digit()) && t.len() <= 4;
    let mut out: Vec<(bool, String)> = vec![];
    for line in text.lines() {
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.is_empty() { continue; }
        let many = toks.iter().filter(|t| number(t)).count() > 1;
        let mut now = String::new();
        let mut marked = false;
        for (i, t) in toks.iter().enumerate() {
            let bullet = i == 0 && matches!(*t, "-" | "•" | "*" | "–" | "—");
            if bullet || number(t) && (i == 0 || many) { if !now.trim().is_empty() { out.push((marked, std::mem::take(&mut now))); } marked = true; continue; }
            if !now.is_empty() { now.push(' '); }
            now.push_str(t);
        }
        if !now.trim().is_empty() { out.push((marked, now)); }
    }
    let listed = out.iter().filter(|x| x.0).count() > 0;
    let title = if out.len() > 1 && (listed && !out[0].0 || out[0].1.trim_end().ends_with(':')) { Some(out.remove(0).1.trim_end_matches(':').to_string()) } else { None };
    (title, out.into_iter().map(|x| x.1.trim_start_matches(['-', '•']).trim().to_string()).take(60).collect())
}

pub struct Point { pub text: String, pub laws: Vec<LawOp>, pub deeds: Vec<Deed>, pub lost: Vec<String>, pub unread: Vec<String> }
pub fn read(ear: &Ear, text: &str) -> Point {
    let weight = |p: &Point| if p.deeds.is_empty() { speech::murky(&p.laws, &p.lost) } else { p.lost.len() };
    ear.spell.set(false);
    let first = attempt(ear, text);
    if weight(&first) == 0 { return first; }
    ear.spell.set(true);
    let second = attempt(ear, text);
    ear.spell.set(false);
    if weight(&second) < weight(&first) { second } else { first }
}
pub fn heard(w: &World, data: &GameData, c: CountryId, text: &str) -> Point { read(&Ear::new(w, data, c), text) }
fn post(ear: &Ear, cl: &Clause) -> Option<Office> { ear.k.orders.posts.iter().map(|x| (speech::grade(&cl.ws, &x.1), x)).filter(|x| x.0 > 0).fold(None, |a: Option<(usize, &(String, String))>, b| if a.is_none_or(|a| b.0 > a.0) { Some(b) } else { a }).and_then(|x| Office::parse(&x.1.0)) }
fn orders(ear: &Ear, text: &str) -> (Vec<Deed>, String) {
    let o = &ear.k.orders;
    let (mut found, mut rest): (Vec<Deed>, Vec<String>) = (vec![], vec![]);
    let (mut dismissing, mut dissolving, mut dropped) = (false, false, false);
    let seizing = { let cl = ear.clause(text); cl.is(&o.crowned) || cl.is(&o.alone) };
    let english = ear.w.settings.lang != "pl" || text.contains(" and ") || text.contains(" the ");
    for part in speech::pieces(text) {
        let mut kept: Vec<String> = vec![];
        let chiefs = ear.clause(&part).is(&o.chief);
        for b in speech::conjuncts(&part, &ear.k.signs.ordinal) {
            let cl = ear.clause(&b);
            let calm = b.trim_end().ends_with('?') || cl.ws.iter().take(3).any(|w| speech::touched(w, &ear.k.keeps));
            let again = dissolving;
            dissolving = !calm && (cl.is(&o.dissolve) || dissolving && cl.ws.len() <= 2 && cl.is(&o.houses));
            if dissolving && (seizing || again) { dropped = true; continue; }
            let who = post(ear, &cl);
            let gone = !calm && cl.is(&o.dismiss) && chiefs && who.is_some();
            let more = dismissing && who.is_some() && cl.ws.len() <= 4 && ear.verb(&b).is_empty();
            dismissing = gone || more;
            let deed = if dismissing { who.map(|x| ("politics.dismiss", json!({"office": x.id()}))) }
                else if calm { None }
                else if cl.is(&o.snap) || dissolving { Some(("politics.early_election", json!({}))) }
                else if cl.is(&o.trust) { Some(("politics.confidence_vote", json!({}))) }
                else if cl.is(&o.crisis) { let months = cl.nums.iter().find(|x| x.months() && !x.under).map_or(ear.k.doses.emergency, |x| x.value.clamp(1.0, 12.0)); Some(("politics.emergency", json!({"months": if cl.is(&ear.k.signs.remove) || cl.is(&ear.k.signs.lift) { 0.0 } else { months }}))) }
                else { None };
            match deed { Some((action, params)) => found.push(Deed { action, params, refused: false }), None => kept.push(b) }
        }
        if !kept.is_empty() { rest.push(kept.join(if english { " and " } else { " i " })); }
    }
    let rest = if found.is_empty() && !dropped { text.to_string() } else { rest.join("; ") };
    (found, rest)
}
fn attempt(ear: &Ear, text: &str) -> Point {
    let (found, rest) = orders(ear, text);
    if found.is_empty() && rest == text { return laws_and_deeds(ear, text); }
    let mut p = if rest.is_empty() { Point { text: String::new(), laws: vec![], deeds: vec![], lost: vec![], unread: vec![] } } else { laws_and_deeds(ear, &rest) };
    p.deeds.extend(found);
    Point { text: text.into(), ..p }
}
fn own_deeds(ear: &Ear, text: &str) -> Option<Vec<Deed>> {
    let low = plain(text);
    if REFUSED.iter().any(|m| low.contains(m)) { return None; }
    let mut groups: Vec<String> = vec![];
    for part in speech::pieces(text) { for b in speech::conjuncts(&part, &ear.k.signs.ordinal) {
        let alone = deeds(ear, &b, &["XXX".into()]).is_empty();
        match groups.last_mut().filter(|_| alone) { Some(l) if !places(ear, &ear.clause(&b).ws).is_empty() => { l.push_str(", "); l.push_str(&b); } _ => groups.push(b) }
    } }
    let each: Vec<Vec<Deed>> = groups.iter().map(|g| deeds(ear, g, &[])).filter(|v| !v.is_empty()).collect();
    let kinds: std::collections::BTreeSet<&str> = each.iter().flatten().map(|d| d.action).collect();
    (each.len() > 1 && kinds.len() > 1).then(|| each.into_iter().flatten().collect())
}
fn laws_and_deeds(ear: &Ear, text: &str) -> Point {
    let deeds = own_deeds(ear, text).unwrap_or_else(|| deeds(ear, text, &[]));
    if deeds.is_empty() { let (laws, lost) = speech::hear(ear, text); return Point { text: text.into(), laws, deeds, lost, unread: ear.unread.take() }; }
    let mut laws = vec![];
    let mut lost = vec![];
    for part in speech::pieces(text) { for b in speech::conjuncts(&part, &ear.k.signs.ordinal) {
        let cl = ear.clause(&b);
        if !self::deeds(ear, &b, &["XXX".into()]).is_empty() || !places(ear, &cl.ws).is_empty() || REFUSED.iter().any(|r| plain(&b).contains(r)) || cl.ws.len() < 3 { continue; }
        let (ops, _) = speech::hear(ear, &b);
        let clear: Vec<LawOp> = ops.into_iter().filter(|o| !crate::reform::unset(o)).collect();
        if clear.is_empty() { lost.push(b); } else { laws.extend(clear); }
    } }
    if deeds.iter().any(|d| d.action == "nations.bloc_stance" && d.params["topic"] == "green_deal" && d.params["stance"] == "reject") && laws.is_empty() { laws = speech::hear(ear, "Koniec polityki klimatycznej").0; }
    Point { text: text.into(), laws, deeds, lost, unread: vec![] }
}

pub fn plan(w: &World, ctx: &Ctx, c: CountryId, lang: &str, text: &str) -> Value {
    let ear = Ear::new(w, ctx.data, c);
    let (title, points) = split(text);
    let known: Vec<ActionDef> = ctx.systems.iter().flat_map(|s| s.actions()).collect();
    let points: Vec<Value> = points.iter().map(|t| {
        let p = read(&ear, t);
        let (laws, problem) = if p.laws.is_empty() { (vec![], None) } else { match ni_core::laws::validate(w, ctx.data, c, &p.laws) { Ok(v) => (v, None), Err(e) => (p.laws.clone(), Some(e)) } };
        let actions: Vec<Value> = p.deeds.iter().map(|d| {
            let exists = known.iter().any(|a| a.id == d.action);
            let cmd = Command::new(c, Source::Player, d.action, d.params.clone());
            let trouble = if !exists { Some(ctx.data.text(lang, "politics.plan.missing").to_string()) } else { ctx.systems.iter().find(|s| s.actions().iter().any(|a| a.id == d.action)).and_then(|s| s.preview(w, ctx, &cmd).err()) };
            json!({"action": d.action, "params": d.params, "name": called(w, ctx.data, lang, d.action, &d.params), "when": if d.refused { "refused" } else { "now" }, "available": exists, "problem": trouble})
        }).collect();
        let condition = p.deeds.iter().any(|d| d.refused).then(|| ctx.data.text(lang, "politics.plan.refused").to_string());
        json!({"text": p.text, "title": if laws.is_empty() { String::new() } else { agenda::title(w, ctx.data, &laws) }, "laws": laws, "changes": laws::describe_ops_for(w, ctx.data, Some(c), lang, &laws), "parts": laws::parts(w, ctx.data, c, lang, &laws), "constitutional": crate::parliament::constitutional(w.country(c), ctx.data, &laws), "problem": problem, "actions": actions, "condition": condition, "unsupported": p.lost, "unread": p.unread})
    }).collect();
    json!({"title": title, "points": points})
}
