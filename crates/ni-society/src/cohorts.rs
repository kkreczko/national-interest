use ni_core::prelude::*;
use EntityRef as E;
use MarkKind as K;

pub const SPAN: i32 = 12;
const FORM: (i32, i32) = (15, 25);
struct Table { effect: Vec<([f64; 4], f64, f64, f64)>, past: Value }
fn table(d: &GameData) -> &'static Table {
    d.table(|d| {
        let v = d.extra("society/generations.json").unwrap_or_default();
        let effect = K::ALL.iter().map(|k| {
            let x = &v["kinds"][k.id()];
            let views: [f64; 4] = std::array::from_fn(|i| x["views"][i].as_f64().unwrap_or(0.0));
            (views, x["trust"].as_f64().unwrap_or(0.0), x["protest"].as_f64().unwrap_or(0.0), x["practice"].as_f64().unwrap_or(0.0))
        }).collect();
        Table { effect, past: v["past"].clone() }
    })
}
fn band(year: i32, start: i32) -> i32 { start - (start - year).div_euclid(SPAN) * SPAN }

pub fn init(w: &mut World, d: &GameData) {
    let t = table(d);
    let year = w.date.year();
    let first = band(year - 85, year - 20);
    for c in &mut w.countries {
        let mut list: Vec<Cohort> = (0..)
            .map(|i| first + i * SPAN)
            .take_while(|b| *b <= year - 16)
            .map(|born| Cohort { born, ..Default::default() })
            .collect();
        for x in t.past[&c.iso3].as_array().into_iter().flatten() {
            let (from, to) = (x["from"].as_i64().unwrap_or(0) as i32, x["to"].as_i64().unwrap_or(0) as i32);
            let Some(kind) = x["kind"].as_str().and_then(K::parse) else { continue };
            if from > year { continue; }
            let about = x["about"].as_str().and_then(|k| d.find_country(k));
            let weight = x["weight"].as_f64().unwrap_or(0.5);
            for g in list.iter_mut() {
                let (lo, hi) = (g.born + FORM.0, (g.born + SPAN - 1 + FORM.1).min(g.born + SPAN - 1 + FORM.1));
                let share = overlap(from, to.min(year), lo, hi) / (FORM.1 - FORM.0 + SPAN) as f64;
                if share < 0.1 { continue; }
                let w = weight * share.min(1.0);
                g.weight[kind.i()] = (g.weight[kind.i()] + w).min(1.6);
                g.marks.push(Mark { kind, weight: w, year: from.max(g.born + FORM.0), about, key: format!("{}-{}", from, to), pl: x["pl"].as_str().unwrap_or("").into(), en: x["en"].as_str().unwrap_or("").into(), estimated: true });
            }
        }
        for g in list.iter_mut() {
            g.marks.sort_by(|a, b| b.weight.total_cmp(&a.weight));
            g.marks.truncate(4);
            shape(g, t);
        }
        c.society.generations = Generations { ready: true, list, live: vec![], base: vec![] };
    }
}
fn overlap(a: i32, b: i32, c: i32, d: i32) -> f64 { (b.min(d) - a.max(c) + 1).max(0) as f64 }

fn shape(g: &mut Cohort, t: &Table) {
    let (mut v, mut trust, mut protest) = ([0.0; 4], 0.0, 0.0);
    for (i, w) in g.weight.iter().enumerate() {
        let (views, tr, pr, _) = t.effect[i];
        for a in 0..4 { v[a] += views[a] * w; }
        trust += tr * w;
        protest += pr * w;
    }
    g.views = v.map(|x| x.clamp(-0.5, 0.5));
    g.trust = trust.clamp(-0.4, 0.3);
    g.protest = protest.clamp(-0.3, 0.4);
    let mut foes: Vec<(CountryId, f64)> = vec![];
    for m in &g.marks {
        let Some(o) = m.about else { continue };
        let hostile = matches!(m.kind, K::War | K::Occupation | K::Repression) as u8 as f64 - 0.35 * matches!(m.kind, K::Freedom | K::Prosperity) as u8 as f64;
        if hostile == 0.0 { continue; }
        match foes.iter_mut().find(|x| x.0 == o) { Some(x) => x.1 = (x.1 + m.weight * hostile).clamp(-1.0, 1.6), None => foes.push((o, m.weight * hostile)) }
    }
    g.foes = foes;
}

fn kinds_now(c: &Country, war: bool, occupied: bool, revolt: bool) -> [f64; 9] {
    let m = &c.econ.m;
    let q = &c.society.response;
    let damage = c.regions.iter().map(|r| r.damage * r.pop.total()).sum::<f64>() / c.population().max(1e-9);
    let free = c.politics.regime.democratic() as u8 as f64;
    let mut v = [0.0; 9];
    v[K::War.i()] = if war { 0.7 + 1.5 * damage } else { 2.0 * damage };
    v[K::Occupation.i()] = if occupied { 1.0 } else { 0.0 };
    v[K::Hyperinflation.i()] = ((m.inflation - 0.12) / 0.5).clamp(0.0, 1.0);
    v[K::Slump.i()] = ((m.unemployment - 0.1) * 5.0).clamp(0.0, 1.0).max((-m.growth - 0.02) * 12.0).min(1.0);
    v[K::Prosperity.i()] = ((m.growth - 0.035) * 20.0).clamp(0.0, 1.0) * (1.0 - (m.unemployment - 0.08).clamp(0.0, 1.0));
    v[K::Plague.i()] = (q.dead * 1000.0 / c.population().max(1e-9) * 1000.0 / 25.0).min(1.0);
    v[K::Repression.i()] = ((1.0 - free) * 0.5 + 0.9 * average_fear(c) - 0.25).clamp(0.0, 1.0);
    v[K::Revolution.i()] = if revolt { 1.0 } else { (c.regions.iter().map(|r| r.unrest).fold(0.0, f64::max) - 0.45).clamp(0.0, 0.6) };
    v[K::Freedom.i()] = 0.0;
    v
}
fn average_fear(c: &Country) -> f64 { crate::opinion::average(c, |g| g.fear) }

pub fn month(c: &mut Country, d: &GameData, now: Date, war: bool, occupied: bool, revolt: bool) {
    if !c.society.generations.ready { return; }
    let t = table(d);
    let year = now.year();
    let newest = c.society.generations.list.last().map_or(year, |g| g.born);
    if year - 16 >= newest + SPAN {
        let born = newest + SPAN;
        let mut g = Cohort { born, ..Default::default() };
        shape(&mut g, t);
        c.society.generations.list.push(g);
    }
    let live = kinds_now(c, war, occupied, revolt);
    let young = band(year - 20, year - 20);
    let ages = &mut c.society.generations;
    for (i, x) in live.iter().enumerate() {
        if *x <= 0.02 { continue; }
        let kind = K::ALL[i];
        match ages.live.iter_mut().find(|y| y.0 == year && y.1 == kind) { Some(y) => y.2 = y.2.max(*x), None => ages.live.push((year, kind, *x)) }
        for g in ages.list.iter_mut().filter(|g| g.born + 25 >= year - SPAN && g.born + 15 <= year) {
            let share = overlap(year, year, g.born + FORM.0, g.born + SPAN - 1 + FORM.1) / 12.0;
            g.weight[i] = (g.weight[i] + x * share / (FORM.1 - FORM.0) as f64).min(1.6);
        }
    }
    let marks: Vec<(usize, f64)> = live.iter().enumerate().filter(|(_, x)| **x > 0.35).map(|(i, x)| (i, *x)).collect();
    for g in ages.list.iter_mut() {
        if g.born == young {
            for (i, x) in &marks {
                let key = format!("{year}");
                let kind = K::ALL[*i];
                match g.marks.iter_mut().find(|m| m.kind == kind && m.key == key) { Some(m) => m.weight = m.weight.max(*x / 6.0), None => g.marks.push(Mark { kind, weight: *x / 6.0, year, about: None, key, pl: String::new(), en: String::new(), estimated: false }) }
            }
        }
        shape(g, t);
    }
    let mut sizes = vec![0.0; ages.list.len()];
    for r in &c.regions {
        for (b, a) in r.pop.ages.iter().enumerate() {
            let age = b as i32 * 5 + 2;
            let born = year - age;
            if let Some(i) = ages.list.iter().position(|g| born >= g.born && born < g.born + SPAN) { sizes[i] += a.iter().sum::<f64>(); }
        }
    }
    for (g, n) in ages.list.iter_mut().zip(sizes) { g.size = n; }
    apply(c, year);
}

fn weights(c: &Country, year: i32) -> Vec<f64> {
    let n: f64 = c.society.generations.list.iter().map(|g| g.size * voice(g.born, year)).sum();
    c.society.generations.list.iter().map(|g| g.size * voice(g.born, year) / n.max(1e-9)).collect()
}
fn voice(born: i32, year: i32) -> f64 { let age = year - born - SPAN / 2; if age < 18 { 0.0 } else { (1.0 + 0.012 * (age - 18) as f64).min(1.4) } }

fn apply(c: &mut Country, year: i32) {
    let w = weights(c, year);
    let ages = &c.society.generations;
    let (mut views, mut trust, mut protest) = ([0.0; 4], 0.0, 0.0);
    for (g, k) in ages.list.iter().zip(&w) {
        for a in 0..4 { views[a] += g.views[a] * k; }
        trust += g.trust * k;
        protest += g.protest * k;
    }
    let now = [views[0], views[1], views[2], views[3], trust, protest];
    if c.society.generations.base.is_empty() { c.society.generations.base = now.to_vec(); return; }
    let base = c.society.generations.base.clone();
    let shift: Vec<f64> = now.iter().zip(&base).map(|(a, b)| a - b).collect();
    for r in &mut c.regions {
        for g in &mut r.groups {
            for a in 0..4 { g.roots[a] = (g.roots[a] + shift[a] / 160.0).clamp(-1.0, 1.0); }
            g.radicalism = (g.radicalism + shift[5] / 900.0).clamp(0.0, 1.0);
        }
    }
    let faith = c.society.trust;
    c.society.trust = (faith + shift[4] / 700.0).clamp(0.02, 1.0);
    c.blame_trust("why.trust.generations", faith, None);
}

pub fn feelings(w: &World, c: CountryId) -> Vec<(CountryId, f64)> {
    let co = w.country(c);
    let year = w.date.year();
    let w8 = weights(co, year);
    let mut out: Vec<(CountryId, f64)> = vec![];
    for (g, k) in co.society.generations.list.iter().zip(&w8) {
        for (o, x) in &g.foes { match out.iter_mut().find(|y| y.0 == *o) { Some(y) => y.1 += x * k, None => out.push((*o, x * k)) } }
    }
    out
}

pub fn abroad(w: &mut World) {
    let n = w.countries.len();
    for i in 0..n {
        let c = CountryId(i as u16);
        if !w.country(c).society.generations.ready { continue; }
        for (o, x) in feelings(w, c) {
            if o == c || x.abs() < 0.02 { continue; }
            let want = -26.0 * x.clamp(-1.0, 1.6);
            let r = w.diplomacy.rel_mut(c, o);
            let gap = want - r.base;
            if gap.abs() > 0.3 { r.base = (r.base + gap / 900.0).clamp(-100.0, 100.0); }
        }
    }
}

pub fn overview(w: &World, ctx: &Ctx, c: &Country) -> Value {
    let lang = &w.settings.lang;
    let pl = lang == "pl";
    let year = w.date.year();
    let w8 = weights(c, year);
    let parties: Vec<&Party> = c.politics.parties.iter().filter(|p| p.live()).collect();
    let list: Vec<Value> = c.society.generations.list.iter().zip(&w8).map(|(g, k)| {
        let votes: Vec<Value> = {
            let mut v: Vec<(f64, usize)> = parties.iter().enumerate().map(|(i, p)| {
                let d2: f64 = p.views.iter().zip(g.views.iter().zip(mean_views(c))).map(|(a, (b, m))| (a - (m + b)).powi(2)).sum();
                ((-2.2 * d2 + 0.8 * g.protest * (p.views.iter().map(|x| x * x).sum::<f64>().sqrt() - 0.7).max(0.0)).exp(), i)
            }).collect();
            let sum: f64 = v.iter().map(|x| x.0).sum::<f64>().max(1e-9);
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v.into_iter().take(4).map(|(x, i)| json!({"party": E::Party(c.id, i as u8), "name": if pl { &parties[i].name_pl } else { &parties[i].name_en }, "share": x / sum, "color": parties[i].color})).collect()
        };
        json!({"born": g.born, "until": g.born + SPAN - 1, "age": [year - g.born - SPAN + 1, year - g.born], "size": g.size, "weight": k, "views": g.views, "trust": g.trust, "protest": g.protest,
            "marks": g.marks.iter().map(|m| json!({"kind": m.kind.id(), "name": ctx.data.text(lang, &format!("mark.{}", m.kind.id())), "text": if pl { &m.pl } else { &m.en }, "weight": m.weight, "year": m.year, "about": m.about.map(E::Country), "estimated": m.estimated})).collect::<Vec<_>>(),
            "foes": g.foes.iter().filter(|x| x.1.abs() > 0.08).map(|(o, x)| json!({"country": E::Country(*o), "name": w.name(ctx.data, E::Country(*o), lang), "feeling": -x})).collect::<Vec<_>>(),
            "votes": votes})
    }).collect();
    json!({"country": E::Country(c.id), "span": SPAN, "estimated": true, "cohorts": list,
        "feelings": feelings(w, c.id).into_iter().filter(|x| x.1.abs() > 0.05).map(|(o, x)| json!({"country": E::Country(o), "name": w.name(ctx.data, E::Country(o), lang), "feeling": -x, "relation": w.diplomacy.score(c.id, o)})).collect::<Vec<_>>(),
        "live": c.society.generations.live.iter().rev().take(12).map(|(y, k, x)| json!({"year": y, "kind": k.id(), "name": ctx.data.text(lang, &format!("mark.{}", k.id())), "weight": x})).collect::<Vec<_>>()})
}
fn mean_views(c: &Country) -> Views { std::array::from_fn(|a| crate::opinion::average(c, |g| g.views[a])) }
