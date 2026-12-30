use ni_core::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const SHOWN: [&str; 16] = ["CHN", "RUS", "IRN", "PRK", "USA", "ISR", "TUR", "IND", "GBR", "FRA", "DEU", "BEL", "DNK", "IRL", "ESP", "POL"];

fn main() {
    let arg = |i: usize, usual: i32| std::env::args().nth(i).and_then(|x| x.parse().ok()).unwrap_or(usual);
    let (seed, years) = (arg(1, 1), arg(2, 3));
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = ni_server::new_engine(data.clone(), seed as u64, "en");
    let who: Vec<CountryId> = SHOWN.iter().map(|k| data.find_country(k).unwrap()).collect();
    let mut asked: BTreeMap<CountryId, [u32; 5]> = BTreeMap::new();
    let mut winners: BTreeMap<CountryId, BTreeMap<String, u32>> = BTreeMap::new();
    for m in 0..years * 12 {
        let ctx = e.ctx();
        let w = &e.world;
        for c in &who {
            let co = w.country(*c);
            let list = e.candidates(*c);
            let sum = asked.entry(*c).or_default();
            sum[0] += 1;
            let wish = list.iter().find(|o| o.action == "people.steal_tech").cloned();
            let picked = ni_nations::pick(w, &ctx, *c, list.clone(), ni_nations::Purse { capital: co.politics.capital, covert: co.services.points, most: 2 });
            for (cmd, _) in &picked { *winners.entry(*c).or_default().entry(cmd.action.clone()).or_default() += 1; }
            let Some(o) = wish else { continue };
            sum[1] += 1;
            let alone = ni_nations::pick(w, &ctx, *c, vec![o.clone()], ni_nations::Purse { capital: co.politics.capital, covert: co.services.points, most: 2 });
            sum[2] += u32::from(!alone.is_empty());
            sum[3] += u32::from(picked.iter().any(|x| x.0.action == "people.steal_tech"));
            sum[4] += u32::from(co.ai.recent.iter().any(|r| r.1.contains("steal_tech")));
            if m % 12 != 0 { continue; }
            let p = ni_core::prelude::Command::new(*c, Source::Algorithm, &o.action, o.params.clone());
            let sys = ctx.systems.iter().find(|s| s.id() == "people").unwrap();
            let shown = sys.preview(w, &ctx, &p);
            let (win, cost, gain) = shown.as_ref().map_or((0.0, 0.0, 0.0), |x| (x.success.unwrap_or(1.0), x.cost.covert, x.effects.get("stolen").copied().unwrap_or(0.0)));
            println!("{} {} wants {} from {}: worth {:.2} {:?} gain {gain:.0} months, success {win:.2}, service {:.2}, points {:.0} of {cost:.0}, goals growth {:.2} security {:.2} ideology {:.2}, relations {:.0}{}", w.date.year(), co.iso3, o.params["field"], o.params["country"], ni_nations::worth(co, &o), o.value, co.services.foreign, co.services.points, co.ai.goals["growth"], co.ai.goals["security"], co.ai.goals.get("ideology").copied().unwrap_or(0.4), o.params["country"].as_str().and_then(|s| s.parse::<EntityRef>().ok()).map_or(0.0, |x| if let EntityRef::Country(x) = x { w.diplomacy.score(x, *c) } else { 0.0 }), shown.err().map(|x| format!(" REFUSED {x}")).unwrap_or_default());
        }
        e.step_month(&[]);
    }
    for (c, x) in &asked {
        let mut best: Vec<_> = winners.get(c).into_iter().flatten().collect();
        best.sort_by(|a, b| b.1.cmp(a.1));
        println!("{} months {}: wished {}, worth it alone {}, chosen {}, waiting after the last {}; service {:.2}; most chosen {:?}", e.world.country(*c).iso3, x[0], x[1], x[2], x[3], x[4], e.world.country(*c).services.foreign, best.iter().take(6).collect::<Vec<_>>());
    }
}
