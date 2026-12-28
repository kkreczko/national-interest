use ni_core::prelude::*;
use ni_economy::{calib::*, stat::*};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let year = args.iter().find_map(|a| a.parse::<i32>().ok());
    let d = year.map_or_else(|| GameData::load(&GameData::locate()), |y| GameData::load_start(&GameData::locate(), y)).unwrap();
    let st = Stat::new(&d);
    let w = ni_core::genesis::new_world(&d, 1, "pl");
    let mut pol: Vec<Vec<f64>> = w.countries.iter().map(|c| c.policies.clone()).collect();
    for (i, p) in pol.iter_mut().enumerate() { fit_government(&st, &d, CountryId(i as u16), &d.countries[i], p); }
    let t = std::time::Instant::now();
    let mut s = solve(&st, &d, &pol);
    eprintln!("solve {:?}", t.elapsed());
    let show = args;
    if show.iter().any(|a| a == "starts") {
        illegal(&st, &d, &mut s);
        ni_economy::trade::bilateral(&st, &d, &w, &mut s);
        refine(&st, &d, &mut s, 40);
        for (c, f) in s.iter().zip(&d.countries).filter(|(_, f)| show.contains(&f.iso3)) {
            let mut v: Vec<usize> = (0..st.ng).collect();
            v.sort_by(|a, b| (c.e[*b] + c.m[*b]).total_cmp(&(c.e[*a] + c.m[*a])));
            eprintln!("{} {:.7?} {}", f.iso3, k(c), v.iter().take(12).map(|g| format!("{} made {:.3} used {:.3} out {:.3} in {:.3}", d.goods[*g].id, c.q[*g] / c.gdp, c.demand[*g] / c.gdp, c.e[*g] / c.gdp, c.m[*g] / c.gdp)).collect::<Vec<_>>().join("; "));
        }
        const DUG: [&str; 9] = ["crude_oil", "natural_gas", "coal", "iron_ore", "copper_ore", "cereals", "rice", "oilseeds", "sugar_crops"];
        let record = recorded(&st, &d).0;
        let dug = |ci: usize| DUG.map(|n| { let g = d.good(n).i(); let made: f64 = s.iter().map(|c| c.q[g]).sum(); if record[ci][g] > 1e-5 { format!("{:.2}", s[ci].q[g] / made / record[ci][g]) } else { String::new() } }).join(",");
        println!("state,gdp_musd,gdp_ratio,exports,exports_source,imports,imports_source,consumption,consumption_source,mining,manufacturing,manufacturing_source,farming,farming_source,{}", DUG.join(","));
        for (ci, (c, f)) in s.iter().zip(&d.countries).enumerate() {
            let v = |x| va(&st, &d, c, x) / c.gdp;
            let gdp = [Sec::Agr, Sec::Mining, Sec::Manuf, Sec::Utility, Sec::Constr, Sec::Service].iter().map(|x| v(*x)).sum::<f64>() + c.product_tax / c.gdp;
            let part = |x: &[f64]| x.iter().sum::<f64>() / c.gdp;
            println!("{},{:.0},{gdp:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}", f.iso3, c.gdp, part(&c.e), f.ind("exports_gdp"), part(&c.m), f.ind("imports_gdp"), part(&c.cons) + c.product_tax / c.gdp, f.ind("priv_cons"), v(Sec::Mining), v(Sec::Manuf), f.ind("va_manuf"), v(Sec::Agr), f.ind("va_agr"), dug(ci));
        }
        return;
    }
    let mut rows = vec![];
    for (c, f) in s.iter().zip(&d.countries) {
        let b = c.gdp - c.product_tax;
        let v = |x| va(&st, &d, c, x) / b;
        let ind = v(Sec::Mining) + v(Sec::Manuf) + v(Sec::Utility) + v(Sec::Constr);
        let gdp = [Sec::Agr, Sec::Mining, Sec::Manuf, Sec::Utility, Sec::Constr, Sec::Service].iter().map(|x| va(&st, &d, c, *x)).sum::<f64>() + c.product_tax;
        let pairs = [("C", (c.cons.iter().sum::<f64>() + c.product_tax) / c.gdp, f.ind("priv_cons")), ("X", c.e.iter().sum::<f64>() / c.gdp, f.ind("exports_gdp")), ("M", c.m.iter().sum::<f64>() / c.gdp, f.ind("imports_gdp")),
            ("agr", v(Sec::Agr), f.ind("va_agr")), ("man", v(Sec::Manuf), f.ind("va_manuf")), ("ind", ind, f.ind("va_ind")), ("srv", v(Sec::Service), f.ind("va_srv"))];
        rows.push((f, c, gdp / c.gdp, pairs));
    }
    for (name, full) in [("Full", true), ("Simple", false)] {
        let r: Vec<_> = rows.iter().filter(|r| (r.0.tier == "Full") == full).collect();
        print!("{name}: mean error (pp of GDP) ");
        for k in 0..7 { print!("{} {:.1} [max {}]  ", r[0].3[k].0, r.iter().map(|x| (x.3[k].1 - x.3[k].2).abs()).sum::<f64>() / r.len() as f64 * 100.0, r.iter().max_by(|a, b| (a.3[k].1 - a.3[k].2).abs().total_cmp(&(b.3[k].1 - b.3[k].2).abs())).map(|x| format!("{} {:+.1}", x.0.iso3, (x.3[k].1 - x.3[k].2) * 100.0)).unwrap()); }
        println!();
    }
    for r in rows.iter().filter(|r| show.contains(&r.0.iso3)) {
        print!("{} {:.0} {:.3}", r.0.iso3, r.1.gdp, r.2);
        for p in &r.3 { print!(" {} {:.2}({:.2})", p.0, p.1, p.2); }
        println!(" kcap {:.2} el {:.2} {:.2?}", r.1.cap_scale, r.1.intensity[st.id.electricity], k(r.1));
    }
    let w: f64 = s.iter().map(|c| c.gdp).sum();
    println!("good   world/GDP");
    if show.contains(&"goods".to_string()) { for g in 0..st.ng { let q: f64 = s.iter().map(|c| c.q[g]).sum(); let e: f64 = s.iter().map(|c| c.e[g]).sum(); if q > 0.0 { print!("{} {:.2}%/{:.0}%  ", d.goods[g].id, q / w * 100.0, e / q * 100.0); } } }
    println!();
}
fn k(c: &Solved) -> [f64; 7] { c.multipliers() }
