use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Cover { pub direct: f64, pub above: f64, pub roof: f64, pub advance: f64, pub ground: f64, pub reserve: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Digging { pub pace: f64, pub field: f64, pub works: f64, pub ready: f64, pub keep: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct March { pub wheels: f64, pub foot: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Through { pub hold: f64, pub breach: f64, pub pace: f64, pub works: f64, pub rugged: f64, pub wet: f64, pub march: March, pub leave: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Harm { pub ruin: f64, pub kill: f64, pub bomb: f64, pub strike: f64, pub homes: f64, pub mend: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Rules { pub above: [bool; 8], pub cover: Cover, pub dig: Digging, pub through: Through, pub harm: Harm }
impl Rules {
    fn under(&self, dug: f64) -> [f64; 2] {
        let k = &self.cover;
        let front = k.direct * dug;
        let roof = ((dug - k.roof) / (1.0 - k.roof)).clamp(0.0, 1.0);
        [1.0 - front, 1.0 - if dug < k.roof { front } else { k.direct * k.roof + (k.above - k.direct * k.roof) * roof }]
    }
    fn place(&self, q: &Piece, ground: u8) -> f64 {
        let k = &self.cover;
        match q.task { Task::Advance => cover(ground).powf(k.ground) * k.advance, Task::Reserve => cover(ground) * k.reserve, _ => cover(ground) }
    }
}

pub const TICK: u32 = 4;
pub const START: f64 = 10.0;
pub const DEPTH: f64 = 56.0;
pub const REAR: f64 = 14.0;
pub const LANES: usize = 5;
const KILL: f64 = 0.14;

pub const OPEN: u8 = 0;
pub const FOREST: u8 = 1;
pub const TOWN: u8 = 2;
pub const HILLS: u8 = 3;
pub const WATER: u8 = 4;
pub const MARSH: u8 = 5;
pub const WORKS: u8 = 6;
pub const CELLS: [&str; 7] = ["open", "forest", "town", "hills", "water", "marsh", "works"];

pub struct Site { pub hills: f64, pub forest: f64, pub town: f64, pub river: f64, pub low: f64, pub fort: f64 }

fn noise(rng: &mut Rng, cols: usize, rows: usize, step: usize) -> Vec<f64> {
    let (gc, gr) = (cols / step + 2, rows / step + 2);
    let g: Vec<f64> = (0..gc * gr).map(|_| rng.f()).collect();
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    (0..rows * cols).map(|i| {
        let (x, y) = ((i % cols) as f64 / step as f64, (i / cols) as f64 / step as f64);
        let (cx, cy) = (x as usize, y as usize);
        let (fx, fy) = (ease(x.fract()), ease(y.fract()));
        let at = |a: usize, b: usize| g[b * gc + a];
        (at(cx, cy) * (1.0 - fx) + at(cx + 1, cy) * fx) * (1.0 - fy) + (at(cx, cy + 1) * (1.0 - fx) + at(cx + 1, cy + 1) * fx) * fy
    }).collect()
}
fn paint(cells: &mut [u8], field: &[f64], share: f64, kind: u8) {
    let n = (share.clamp(0.0, 0.95) * cells.len() as f64).round() as usize;
    let mut order: Vec<usize> = (0..cells.len()).collect();
    order.sort_by(|a, b| field[*b].total_cmp(&field[*a]).then(a.cmp(b)));
    for i in order.into_iter().take(n) { cells[i] = kind; }
}
pub type Lane = Vec<[f32; 2]>;
pub fn terrain(seed: u64, cols: usize, rows: usize, s: &Site) -> Vec<u8> { relief(seed, cols, rows, s).0 }
pub fn relief(seed: u64, cols: usize, rows: usize, s: &Site) -> (Vec<u8>, Vec<Lane>) {
    let mut rng = Rng::derive(seed, 0, "battle.terrain", 0);
    let mut cells = vec![OPEN; cols * rows];
    let f = noise(&mut rng, cols, rows, 5);
    paint(&mut cells, &f, s.low * 0.5, MARSH);
    let f = noise(&mut rng, cols, rows, 4);
    paint(&mut cells, &f, s.forest * 0.9, FOREST);
    let f = noise(&mut rng, cols, rows, 5);
    paint(&mut cells, &f, (s.hills - 0.15).max(0.0) * 0.9, HILLS);
    let f = noise(&mut rng, cols, rows, 3);
    paint(&mut cells, &f, (s.town * 0.75).min(0.7), TOWN);
    let mut rivers = vec![];
    if s.river > 0.28 {
        let mut lane = vec![];
        let mut y = rows as f64 * rng.range(0.22, 0.4);
        for x in 0..cols {
            y = (y + rng.range(-0.8, 0.8)).clamp(rows as f64 * 0.18, rows as f64 * 0.5);
            if !rng.chance(0.5 - 0.35 * s.river) { cells[y as usize * cols + x] = WATER; }
            lane.push([(x as f32 + 0.5) * 2.0, (y as usize as f32 + 0.5) * 2.0]);
        }
        rivers.push(lane);
    }
    if s.fort > 0.12 {
        for line in 0..(1.0 + s.fort * 2.4) as usize {
            let y = ((START + 3.0 + 9.0 * line as f64) / DEPTH * rows as f64) as usize;
            for x in 0..cols { let i = y.min(rows - 1) * cols + x; if cells[i] != WATER && cells[i] != TOWN && rng.chance(0.4 + 0.6 * s.fort) { cells[i] = WORKS; } }
        }
    }
    (cells, rivers)
}
pub fn roads(seed: u64, cols: usize, rows: usize, cells: &[u8], main: usize, cross: usize, bridges: bool) -> (Vec<Lane>, Vec<u8>) {
    let mut rng = Rng::derive(seed, 0, "battle.roads", 0);
    let mut ways = vec![0u8; cells.len()];
    let mut out = vec![];
    let cost = |i: usize| match cells[i] { TOWN => 0.2, MARSH | WATER => 3.0, HILLS => 1.8, FOREST => 1.3, _ => 1.0 };
    for k in 0..main + cross {
        let long = k < main;
        let (len, wide) = if long { (rows, cols) } else { (cols, rows) };
        let mut at = if long { wide as f64 * ((k as f64 + 0.5) / main as f64 + rng.range(-0.12, 0.12)) } else { (START / 2.0 + 4.0 + 8.0 * (k - main) as f64 + rng.range(-1.5, 1.5)).min(wide as f64 - 2.0) };
        let mut lane: Lane = vec![];
        let mut last: Option<usize> = None;
        for step in 0..len {
            let place = |q: usize| if long { step * cols + q } else { q * cols + step };
            let here = at.clamp(0.0, wide as f64 - 1.0) as usize;
            let near = here.saturating_sub(1)..=(here + 1).min(wide - 1);
            let best = near.min_by(|a, b| (cost(place(*a)) + 0.35 * a.abs_diff(here) as f64).total_cmp(&(cost(place(*b)) + 0.35 * b.abs_diff(here) as f64))).unwrap_or(here);
            for q in best.min(last.unwrap_or(best))..=best.max(last.unwrap_or(best)) { let i = place(q); if cells[i] != WATER || bridges { ways[i] = 1; } }
            last = Some(best);
            at = best as f64 + 0.5 + rng.range(-0.55, 0.55);
            let (x, y) = if long { (best, step) } else { (step, best) };
            lane.push([(x as f32 + 0.5) * 2.0, (y as f32 + 0.5) * 2.0]);
        }
        out.push(lane);
    }
    (out, ways)
}

fn spot(b: &Battle, x: f64, y: f64) -> usize {
    let c = (x / b.width.max(1.0) * b.cols as f64).clamp(0.0, b.cols as f64 - 1.0) as usize;
    let r = (y / b.depth.max(1.0) * b.rows as f64).clamp(0.0, b.rows as f64 - 1.0) as usize;
    r * b.cols as usize + c
}
pub fn road(b: &Battle, x: f64, y: f64) -> bool { b.ways.get(spot(b, x, y)).is_some_and(|k| *k > 0) }
pub fn going(b: &Battle, x: f64, y: f64) -> f64 {
    let k = cell(b, x, y);
    if !road(b, x, y) { pace(k) } else if k == WATER { 0.6 } else { (pace(k) * 1.25).max(0.75) }
}
pub fn limit(b: &Battle) -> u32 { if b.plans.iter().any(|p| p.manual) || b.pieces.iter().any(|p| p.own.is_some()) { b.limit * 2 } else { b.limit } }

pub fn cell(b: &Battle, x: f64, y: f64) -> u8 {
    b.cells.get(spot(b, x, y)).copied().unwrap_or(OPEN)
}
fn cover(k: u8) -> f64 { match k { FOREST => 0.72, TOWN => 0.5, HILLS => 0.62, WORKS => 0.55, MARSH => 0.95, _ => 1.0 } }
fn pace(k: u8) -> f64 { match k { FOREST => 0.6, TOWN => 0.5, HILLS => 0.5, WATER => 0.16, MARSH => 0.45, WORKS => 0.55, _ => 1.0 } }
fn hide(k: u8) -> f64 { match k { FOREST => 0.6, TOWN => 0.65, HILLS => 0.8, _ => 1.0 } }

pub fn support(a: Arm) -> bool { matches!(a, Arm::Artillery | Arm::AirDefense | Arm::Logistics) }
fn alive(p: &Piece) -> bool { p.fate == Fate::Fighting }
pub fn grade(b: &Battle, s: u8) -> f64 {
    let (mut a, mut n) = (0.0, 0.0);
    for p in b.pieces.iter().filter(|p| p.side == s && !support(p.arm)) { n += p.full; if alive(p) { a += p.org * p.men; } }
    if n > 0.0 { a / n } else { 0.0 }
}
pub fn strength(b: &Battle, s: u8) -> f64 { b.pieces.iter().filter(|p| p.side == s && alive(p)).map(|p| (p.soft + 0.7 * p.hard) * p.men / p.full.max(1.0) * p.skill * (0.3 + 0.7 * p.org)).sum() }

fn lanes(b: &Battle) -> [f64; LANES] {
    let mut best = [0.0f64; LANES];
    for p in b.pieces.iter().filter(|p| p.side == b.attacker && alive(p) && !support(p.arm) && p.task != Task::Reserve) {
        let l = ((p.x / b.width * LANES as f64) as usize).min(LANES - 1);
        best[l] = best[l].max(p.y);
    }
    best
}
pub fn taken(b: &Battle) -> f64 { lanes(b).iter().map(|y| (y - START).max(0.0)).sum::<f64>() * b.width / LANES as f64 }
pub fn breach(b: &Battle) -> f64 { lanes(b).iter().filter(|y| **y >= START + REAR).count().max(1) as f64 * b.width / LANES as f64 }
pub fn front(b: &Battle) -> f64 {
    let mut best = lanes(b);
    best.sort_by(|a, b| b.total_cmp(a));
    (best[0] + best[1] + best[2]) / 3.0
}

fn think(b: &mut Battle, rng: &mut Rng) {
    let (a, d) = (b.attacker, 1 - b.attacker);
    let now = front(b);
    let lane = |b: &Battle, s: u8, x: f64, w: f64| b.pieces.iter().filter(|p| p.side == s && alive(p) && (p.x - x).abs() < w && !support(p.arm)).map(|p| (p.soft + p.hard) * p.org * p.men / p.full.max(1.0)).sum::<f64>();
    let ai = a as usize;
    if !b.plans[ai].manual && b.plans[ai].intent == Intent::Assault {
        let sees = b.recon[ai];
        let best = (0..7).map(|i| { let x = b.width * (0.15 + 0.7 * i as f64 / 6.0); let mut cost = lane(b, d, x, b.width * 0.16) * (1.0 + (1.0 - sees) * 0.5 * rng.normal()); for y in 0..6 { cost *= 1.0 + 0.12 * (1.0 - going(b, x, START + 3.0 * y as f64)).max(0.0); } (cost, x) }).min_by(|p, q| p.0.total_cmp(&q.0)).map_or(b.width * 0.5, |p| p.1);
        let fresh = b.hour < 24;
        let quality = grade(b, a);
        let p = &mut b.plans[ai];
        if fresh { p.axis = best; p.breadth = b.width * if b.limited { 0.3 } else { 0.42 }; }
        if !p.commit && b.hour >= 48 && (now > START + 5.0 || quality < 0.55 || b.hour > 168) { p.commit = true; p.reserve_x = p.axis; }
        let (x, axis) = (b.pieces.iter().filter(|q| q.side == d && alive(q) && q.seen > 0.35).min_by(|p, q| ((p.x - best).abs() + (p.y - now).abs()).total_cmp(&((q.x - best).abs() + (q.y - now).abs()))).map(|q| [q.x, q.y]), b.plans[ai].axis);
        b.plans[ai].fire = x.or(Some([axis, now + 4.0]));
        b.plans[ai].air = true;
    }
    let di = d as usize;
    if !b.plans[di].manual && b.plans[di].intent != Intent::Retreat {
        let deep = b.pieces.iter().filter(|p| p.side == a && alive(p) && !support(p.arm)).max_by(|p, q| p.y.total_cmp(&q.y)).map(|p| (p.x, p.y));
        let quality = grade(b, d);
        let line = b.plans[di].line;
        let p = &mut b.plans[di];
        if let Some((x, y)) = deep { if y > line - 2.0 && b.hour >= 24 { p.commit = true; p.reserve_x = x; } p.fire = Some([x, y]); }
        if now > line + 5.0 || quality < 0.42 && now > line - 1.0 { p.line = (now.max(line) + 7.0).min(DEPTH - 8.0); }
        p.air = true;
    }
}

fn orders(b: &mut Battle, r: &Rules) {
    let (width, plans, attacker, hour) = (b.width, b.plans, b.attacker, b.hour);
    let now = front(b);
    let key = |p: &Piece| (p.side, p.own.map_or(0, |o| o.axis.to_bits().max(1)));
    let mut rank: std::collections::BTreeMap<(u8, u64), usize> = Default::default();
    let mut total: std::collections::BTreeMap<(u8, u64), usize> = Default::default();
    for p in b.pieces.iter().filter(|p| alive(p) && !support(p.arm) && p.task != Task::Reserve) { *total.entry(key(p)).or_default() += 1; }
    let pressed: Vec<bool> = b.pieces.iter().map(|p| b.pieces.iter().any(|q| q.side != p.side && alive(q) && (p.x - q.x).hypot(p.y - q.y) < p.range)).collect();
    let mut gone = vec![];
    for (i, p) in b.pieces.iter_mut().enumerate() {
        let before = p.task;
        direct(p, &plans, attacker, hour, now, width, &mut rank, &total, key(p), &r.dig, pressed[i]);
        if p.task == Task::Fallback && before != Task::Fallback && alive(p) { gone.push(Shot { hour, act: Act::Retreat, side: p.side, from: Some(i as u16), at: [p.x as f32, p.y as f32], goal: [p.tx as f32, p.ty as f32], ..Default::default() }); }
    }
    b.trace.extend(gone);
}
#[allow(clippy::too_many_arguments)]
fn direct(p: &mut Piece, plans: &[Plan; 2], attacker: u8, hour: u32, now: f64, width: f64, rank: &mut std::collections::BTreeMap<(u8, u64), usize>, total: &std::collections::BTreeMap<(u8, u64), usize>, key: (u8, u64), dig: &Digging, pressed: bool) {
        if !alive(p) { return; }
        let plan = &p.own.unwrap_or(plans[p.side as usize]);
        let up = if p.side == attacker { 1.0 } else { -1.0 };
        let home = if p.side == attacker { 0.0 } else { DEPTH };
        if plan.intent == Intent::Retreat { p.task = Task::Fallback; p.tx = p.x; p.ty = home; return; }
        if support(p.arm) {
            p.task = Task::Support;
            p.tx = p.x;
            let post = if p.side == attacker { (now - 12.0).max(2.0) } else { (plan.line.max(now) + 13.0).min(DEPTH - 2.0) };
            if p.dug <= 0.05 || (p.ty - post).abs() > dig.keep { p.ty = post; }
            return;
        }
        if p.org < 0.26 { p.task = Task::Fallback; p.tx = p.x; p.ty = (p.y - up * 9.0).clamp(1.0, DEPTH - 1.0); return; }
        if p.task == Task::Reserve {
            if plan.commit { p.task = if plan.intent == Intent::Assault { Task::Advance } else { Task::Hold }; } else { return; }
            if plan.intent != Intent::Assault { p.tx = plan.reserve_x; p.ty = (plan.line + 1.5).min(DEPTH - 3.0); return; }
        }
        if p.task == Task::Fallback && p.org < 0.45 { return; }
        if plan.intent == Intent::Assault {
            let place = rank.entry(key).or_default();
            let k = *place;
            *place += 1;
            let slot = if total.get(&key).copied().unwrap_or(0) > 1 { (k % 6) as f64 / 5.0 - 0.5 } else { 0.0 };
            p.task = Task::Advance;
            p.tx = (plan.axis + slot * plan.breadth).clamp(1.0, width - 1.0);
            p.ty = if p.side == attacker { DEPTH - 3.0 } else { 3.0 };
        } else {
            p.task = Task::Hold;
            if plan.commit && hour % 24 == 0 && !(pressed && p.dug > dig.field) && (p.x - plan.reserve_x).abs() < width * 0.4 { p.tx = p.x + (plan.reserve_x - p.x) * 0.45; }
            if p.dug <= 0.05 || (p.ty - plan.line).abs() > dig.keep { p.ty = plan.line + if (p.unit & 1) == 0 { 0.0 } else { 4.0 * -up }; }
        }
}

fn step(b: &mut Battle, rules: &Rules) {
    let mut rng = Rng::derive(b.seed, b.hour as u64, "battle.step", 0);
    if b.hour % 24 == 0 { think(b, &mut rng); }
    { let h = b.hour; b.trace.retain(|t| t.hour + 24 > h); }
    orders(b, rules);
    let night = matches!(b.hour % 24, 0..=4 | 20..=23);
    let mud = 1.0 - 0.6 * b.mud - 0.3 * b.snow;
    let n = b.pieces.len();
    let was: Vec<(f64, f64, u8, bool, f64)> = b.pieces.iter().map(|p| (p.x, p.y, p.side, alive(p), (p.soft + p.hard) * p.men / p.full.max(1.0) * (0.3 + 0.7 * p.org) * p.skill * (p.ammo * 4.0).min(1.0) * (0.4 + 0.6 * b.supply[p.side as usize].min(1.0)) * if p.task == Task::Advance { 1.0 } else { (1.0 + 0.9 * p.dug) / cover(cell(b, p.x, p.y)).sqrt() })).collect();
    for i in 0..n {
        if !was[i].3 { continue; }
        let s = was[i].2 as usize;
        let (mut near, mut foe, mut own) = (f64::MAX, 0.0, 0.0);
        for (j, q) in was.iter().enumerate() {
            if !q.3 { continue; }
            let d = (q.0 - was[i].0).hypot(q.1 - was[i].1);
            if q.2 != was[i].2 { near = near.min(d); if d < 6.0 { foe += q.4; } } else if d < 6.0 || i == j { own += q.4; }
        }
        let here = cell(b, was[i].0, was[i].1);
        let (paved, ease) = (road(b, was[i].0, was[i].1), going(b, was[i].0, was[i].1));
        let mud = if paved { 1.0 - 0.4 * (1.0 - mud) } else { mud };
        let sight = b.recon[1 - s];
        let supply = b.supply[s];
        let p = &mut b.pieces[i];
        let spot = (if near < 5.0 { 0.35 } else if near < 12.0 { 0.12 } else { 0.03 } + 0.16 * sight) * hide(here) * if night { 0.6 } else { 1.0 };
        p.seen = (p.seen * 0.88 + spot).clamp(0.0, 1.0);
        let (dx, dy) = (p.tx - p.x, p.ty - p.y);
        let far = dx.hypot(dy);
        let mut go = p.speed * 0.36 * ease * mud * (0.35 + 0.65 * supply.min(1.0)) * if night { 0.6 } else { 1.0 };
        let retreat = p.task == Task::Fallback;
        if p.task == Task::Advance && (near < 9.0 || p.side == b.attacker && was[i].1 > START + 1.0) { go *= 0.4; }
        if !retreat && near < 3.2 && !support(p.arm) {
            let edge = own / f64::max(foe, 1e-6);
            go *= if p.task == Task::Advance { ((edge - 1.8) * 0.06).clamp(0.0, 0.3) } else { 0.3 };
        }
        if far > 0.05 && go > 0.0 { let k = (go / far).min(1.0); p.x += dx * k; p.y += dy * k; if go * k > 0.25 { p.dug = 0.0; } }
        if matches!(p.task, Task::Hold | Task::Support) && far < 1.5 {
            let k = &rules.dig;
            let most = if p.hit > 0.0 || !support(p.arm) && near < p.range { rules.cover.roof } else { k.field + k.works * b.fort };
            p.dug = (p.dug + k.pace).min(most).max(p.dug).max(if p.side != b.attacker { k.ready * b.fort } else { 0.0 });
        }
        p.x = p.x.clamp(0.3, b.width - 0.3);
        p.y = p.y.clamp(0.0, DEPTH);
    }
    let mut hurt = vec![(0.0f64, 0.0f64); n];
    let sight = b.recon;
    let mut shots: Vec<Shot> = vec![];
    for i in 0..n {
        let p = &b.pieces[i];
        if !alive(p) || p.ammo <= 0.0 { continue; }
        let s = p.side as usize;
        let long = p.range > 10.0;
        let focus = p.own.and_then(|o| o.fire).or(b.plans[s].fire);
        let mut pick: Option<(f64, usize)> = None;
        for (j, q) in b.pieces.iter().enumerate() {
            if q.side == p.side || !alive(q) { continue; }
            let d = (p.x - q.x).hypot(p.y - q.y);
            if d > p.range || long && q.seen < 0.25 { continue; }
            let value = if long { let f = focus.map_or(0.0, |f| (f[0] - q.x).hypot(f[1] - q.y)); 1.0 / (1.0 + 0.12 * f) * (0.3 + q.seen) * if q.task == Task::Advance { 1.5 } else { 1.0 } } else { 1.0 / (0.5 + d) };
            if pick.is_none_or(|x| value > x.0) { pick = Some((value, j)); }
        }
        let Some((_, j)) = pick else { continue };
        let q = &b.pieces[j];
        let d = (p.x - q.x).hypot(p.y - q.y);
        let plate = q.armor / (q.armor + 55.0);
        let (soft, hard) = (p.soft * (1.0 - plate), p.hard * plate * 0.8);
        let might = soft + hard;
        let above = (soft * p.above[0] + hard * p.above[1]) / might.max(1e-9);
        let reach = if long { (0.45 + 0.55 * sight[s]) * (0.35 + 0.65 * q.seen) } else { (1.15 - 0.55 * d / p.range).clamp(0.4, 1.1) };
        let ground = cell(b, q.x, q.y);
        let [front, roof] = rules.under(q.dug);
        let shelter = rules.place(q, ground) * front;
        let pierce = (1.0 - above) + above * roof / front;
        let river = if p.task == Task::Advance && cell(b, p.x, p.y) == WATER { 0.4 } else { 1.0 };
        let shot = KILL * might * reach * shelter * river * p.skill * (0.25 + 0.75 * p.org) * (p.men / p.full.max(1.0)).min(1.0) * b.command[s] * (0.5 + 0.5 * b.supply[s].min(1.0)) * if night { 0.55 } else { 1.0 } * rng.range(0.7, 1.3);
        let shot = shot * if p.ammo < 0.25 { p.ammo * 4.0 } else { 1.0 };
        let kill = shot * pierce;
        shots.push(Shot { hour: b.hour, act: if long { Act::Shell } else { Act::Fire }, side: p.side, from: Some(i as u16), to: Some(j as u16), at: [p.x as f32, p.y as f32], goal: [q.x as f32, q.y as f32], area: if long { 0.9 } else { 0.0 }, n: kill as f32 });
        hurt[j].0 += kill;
        hurt[j].1 += shot * if long { 1.4 } else { 1.0 };
    }
    for s in 0..2usize {
        let (force, ask) = (b.air[s], b.plans[s].air);
        if force <= 0.0 || !ask || night { continue; }
        let at = b.plans[s].fire.unwrap_or([b.width * 0.5, front(b)]);
        let guard: f64 = b.pieces.iter().filter(|p| p.side as usize != s && alive(p) && p.arm == Arm::AirDefense).map(|p| p.org * p.men / p.full.max(1.0)).sum();
        let near: Vec<usize> = (0..n).filter(|i| { let p = &b.pieces[*i]; p.side as usize != s && alive(p) && (p.x - at[0]).hypot(p.y - at[1]) < 9.0 }).collect();
        if near.is_empty() { continue; }
        let down = 0.5 * force * guard / (guard + 4.0);
        b.planes[s] += down;
        b.downed[s] += down;
        let from = if s as u8 == b.attacker { 0.0 } else { DEPTH };
        shots.push(Shot { hour: b.hour, act: Act::Air, side: s as u8, at: [at[0] as f32, from as f32], goal: [at[0] as f32, at[1] as f32], area: 4.5, n: down as f32, ..Default::default() });
        for i in &near { let x = 130.0 * force.powf(1.7) / (1.0 + 0.5 * guard) / near.len() as f64; hurt[*i].0 += x; hurt[*i].1 += x * 3.0; }
    }
    b.trace.append(&mut shots);
    let mut dead = [0.0; 2];
    let mut fallen = vec![];
    for i in 0..n {
        let (kill, shock) = hurt[i];
        let p = &mut b.pieces[i];
        if !alive(p) { continue; }
        let s = p.side as usize;
        let lost = kill.min(p.men * 0.25);
        p.men -= lost;
        p.lost += lost;
        p.hit = lost;
        dead[s] += lost;
        let nerve = 0.65 + 0.7 * p.morale;
        p.org -= (lost / p.full.max(1.0) * 1.9 + shock / p.full.max(1.0) * 0.6) / nerve;
        let busy = if shock > 0.0 { 1.0 } else { 0.0 };
        let used = if busy > 0.0 || p.task == Task::Advance { 0.009 } else { 0.0015 };
        let feed = 0.0085 * b.supply[s];
        b.ammo_spent[s] += used * p.full;
        p.ammo = (p.ammo - used + feed).clamp(0.0, 1.0);
        p.org = (p.org + 0.006 * (1.0 - busy * 0.8) * (0.2 + 0.8 * b.supply[s]) - if p.task == Task::Advance { 0.0022 } else { 0.0 } - if p.ammo < 0.05 { 0.02 } else { 0.0 }).clamp(0.0, 1.0);
        if p.men < 0.3 * p.full { p.fate = Fate::Destroyed; fallen.push((s, p.unit, "destroyed")); shots.push(Shot { hour: b.hour, act: Act::Destroyed, side: p.side, from: Some(i as u16), at: [p.x as f32, p.y as f32], ..Default::default() }); }
        else if p.org < 0.09 { p.fate = Fate::Broken; fallen.push((s, p.unit, "broken")); shots.push(Shot { hour: b.hour, act: Act::Broken, side: p.side, from: Some(i as u16), at: [p.x as f32, p.y as f32], ..Default::default() }); }
        else if p.task == Task::Fallback && p.own.unwrap_or(b.plans[s]).intent == Intent::Retreat && (p.side == b.attacker && p.y < 1.0 || p.side != b.attacker && p.y > DEPTH - 1.0) { p.fate = Fate::Withdrawn; }
    }
    b.losses[0] += dead[0];
    b.losses[1] += dead[1];
    for (s, unit, what) in fallen { let h = b.hour; b.log.push((h, format!("battle.log.{what}"), args! {"unit" => unit, "side" => s})); }
    b.trace.append(&mut shots);
    let tick = b.hour;
    b.hour += TICK;
    let f = front(b);
    let wall = b.plans[1 - b.attacker as usize].line + 3.0;
    if f > wall && b.front <= wall { let (side, x) = (b.attacker, b.plans[b.attacker as usize].axis as f32); b.trace.push(Shot { hour: tick, act: Act::Breach, side, at: [x, wall as f32], goal: [x, f as f32], area: 3.0, n: (f - START) as f32, ..Default::default() }); }
    for k in [8.0, 16.0, 24.0, 32.0] { if f >= START + k && b.front < START + k { let h = b.hour; b.log.push((h, "battle.log.advance".into(), args! {"km" => k as u32})); } }
    b.front = b.front.max(f);
    if b.log.len() > 80 { let k = b.log.len() - 80; b.log.drain(..k); }
}

fn judge(b: &Battle, r: &Rules) -> Option<(u8, &'static str)> {
    let (a, d) = (b.attacker, 1 - b.attacker);
    let live = |s: u8| b.pieces.iter().filter(|p| p.side == s && alive(p) && !support(p.arm)).count();
    let share = |s: u8| b.losses[s as usize] / b.men[s as usize].max(1.0);
    let f = front(b);
    if live(d) == 0 { return Some((a, if b.plans[d as usize].intent == Intent::Retreat { "defender_withdrew" } else { "breakthrough" })); }
    if live(a) == 0 { return Some((d, if b.plans[a as usize].intent == Intent::Retreat { "attacker_withdrew" } else { "repelled" })); }
    if b.hour < 24 { return None; }
    if f > DEPTH - 12.0 || f > START + REAR && strength(b, a) > r.through.breach * strength(b, d) { return Some((a, "breakthrough")); }
    if !b.plans[a as usize].manual {
        let (tired, bled) = if b.limited { (0.4, 0.1) } else { (0.3, 0.24) };
        if grade(b, a) < tired || share(a) > bled { return Some(if f - START >= 9.0 { (a, "ground_gained") } else { (d, "culminated") }); }
    }
    if b.hour >= limit(b) { return Some(if f - START >= 8.0 { (a, "ground_gained") } else { (d, "line_held") }); }
    None
}

pub fn run(b: &mut Battle, r: &Rules, hours: u32) {
    let until = b.hour + hours;
    while b.hour < until && b.verdict.is_none() {
        step(b, r);
        if let Some((winner, reason)) = judge(b, r) {
            let km = if winner == b.attacker { b.front - START } else { front(b) - START }.max(0.0);
            b.verdict = Some(Verdict { winner, reason: reason.into(), km, ..Default::default() });
        }
    }
}
