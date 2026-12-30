#![allow(dead_code)]
use EntityRef as E;
use ni_core::prelude::*;
use ni_people::PeopleSystem;
use std::sync::{Arc, OnceLock};

pub struct Stage;
const FIRMS: [(&str, &str); 9] = [("Northern Steelworks", "steel"), ("Central Energy", "power"), ("Merchants' Bank", "finance"), ("Car Factory", "auto"), ("Chemical Works", "chem"), ("Retail Chain", "retail"), ("National Construction", "constr"), ("Pharmacy Plus", "pharma"), ("Techno Systems", "software")];
impl System for Stage {
    fn id(&self) -> &'static str { "stage" }
    fn init(&self, w: &mut World, ctx: &Ctx) {
        let d = ctx.data;
        for c in w.country_ids() {
            if !w.country(c).full() { continue; }
            let iso = &d.countries[c.i()].iso3;
            let raw = d.extra(&format!("politics/{iso}.json")).unwrap_or_default();
            let co = w.country_mut(c);
            let po = &mut co.politics;
            for q in raw["parties"].as_array().into_iter().flatten() {
                let i = po.parties.len() as u8;
                let views: Views = serde_json::from_value(q["views"].clone()).unwrap();
                po.parties.push(Party { name_pl: q["name_pl"].as_str().unwrap().into(), name_en: q["name_en"].as_str().unwrap().into(), short: q["short"].as_str().unwrap().into(), views, leader_name: q["leader"].as_str().unwrap().into(), leader_female: q["female"] == true, seats: q["seats"].as_u64().unwrap() as u32, polls: q["polls"].as_f64().unwrap(), vote: q["vote"].as_f64().unwrap(), cohesion: 0.9, ..Default::default() });
                if q["gov"] == true { po.government.coalition.push(i); }
                if q["lead"] == true { po.government.leader_name = q["leader"].as_str().unwrap().into(); }
            }
            if po.government.coalition.is_empty() && !po.parties.is_empty() { po.government.coalition.push(0); }
            if let Some(n) = raw["president"]["name"].as_str() { po.presidency = Some(Presidency { name: n.into(), female: raw["president"]["female"] == true, ..Default::default() }); }
            if let Some(n) = raw["ruler"]["name"].as_str() { po.ruler = Some(Ruler { name: n.into(), born: raw["ruler"]["born"].as_i64().unwrap_or(1960) as i32, ..Default::default() }); }
            let gdp = co.econ.m.gdp;
            for (i, (name, key)) in FIRMS.iter().enumerate() {
                let industry = d.industries.iter().position(|x| x.id.contains(key)).unwrap_or(i);
                let acc = co.econ.ledger.open(AccKind::Firm, true);
                let bank = co.econ.bank;
                co.econ.ledger.pay(bank, acc, gdp * 0.002, Flow::Loan);
                let id = FirmId::new(c, i);
                let owners = if i == 1 { vec![(E::Country(c), 1.0)] } else { vec![] };
                co.firms.push(serde_json::from_value(json!({"id": id, "name": format!("{name} {iso}"), "industry": IndustryId(industry as _), "hq": co.regions[i % co.regions.len()].id, "ownership": if i == 1 { Ownership::State } else { Ownership::Private }, "acc": acc, "debt": 0.0, "owners": owners, "ceo": null, "share_price": 1.0, "shares": gdp * 0.01, "revenue_y": gdp * 0.03 / (1.0 + i as f64), "profit_y": gdp * 0.002, "workers": 10.0, "bankrupt": false, "tax_evasion": 0.1, "profit_hist": []})).unwrap());
            }
        }
        for (i, (name, home)) in [("Harbour Brotherhood", "ITA"), ("Eastern Cartel", "RUS"), ("Caravan", "TUR")].into_iter().enumerate() {
            let h = d.find_country(home).unwrap();
            let acc = w.country_mut(h).econ.ledger.open(AccKind::Gang, true);
            w.gangs.push(serde_json::from_value(json!({"id": GangId(i as _), "name": name, "home": h, "acc": acc, "power": 0.5, "heat": 0.5, "goods": [GoodId(0)], "presence": [(d.find_country("DEU").unwrap(), 0.3)], "boss": null})).unwrap());
        }
        let holders: Vec<(E, f64)> = ["USA", "RUS", "PRK", "IRN"].iter().filter_map(|k| d.find_country(k)).map(|c| (E::Country(c), 5000.0)).collect();
        w.crypto.push(serde_json::from_value(json!({"name": "Orbit", "code": "ORB", "price": 40000.0, "supply": 1e6, "trust": 0.6, "mining": 1.0, "holdings": holders, "history": [], "privacy": 0.3, "proof_of_work": 1.0, "appeal": 1.0, "price0": 40000.0})).unwrap());
    }
}
pub fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
pub fn systems() -> Vec<Box<dyn System>> { vec![Box::new(Stage), Box::new(PeopleSystem)] }
pub fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), systems(), Box::new(Idle), seed, "pl"); e.paranoid = true; quarrel(&mut e.world); e }
pub fn quarrel(w: &mut World) {
    let ids: Vec<CountryId> = w.country_ids().collect();
    let list: Vec<[f32; 3]> = ids.iter().flat_map(|a| ids.iter().map(move |b| (*a, *b))).map(|(a, b)| [if a == b { 0.0 } else { (-w.diplomacy.score(a, b) / 100.0).max(0.0) as f32 }, 0.0, 0.0]).collect();
    w.diplomacy.designs = list;
}
pub fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
pub fn rich(e: &mut Engine, c: CountryId) { let co = e.world.country_mut(c); co.politics.capital = 1e4; co.services.points = 1e4; }
pub fn cmd(c: CountryId, action: &str, p: Value) -> Command { Command::new(c, Source::Player, action, p) }
pub fn me(c: CountryId) -> Viewer { Viewer { country: Some(c), omniscient: false } }
