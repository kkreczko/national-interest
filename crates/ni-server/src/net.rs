use crate::{game::*, views};
use ni_core::prelude::*;
use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, sync::{Arc, atomic::{AtomicU64, Ordering}, mpsc}};

const MAX_FRAME: usize = 16 << 20;
pub fn frame(v: &Value) -> Vec<u8> {
    let body = v.to_string().into_bytes();
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend(body);
    out
}
pub fn read_frame(s: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut len = [0; 4];
    s.read_exact(&mut len)?;
    let n = u32::from_be_bytes(len) as usize;
    if n > MAX_FRAME { return Err(std::io::Error::other("frame too large")); }
    let mut b = vec![0; n];
    s.read_exact(&mut b)?;
    Ok(b)
}

pub struct Client { pub id: u64, pub player: u8, pub authorized: bool }

pub fn leave_when_alone(shared: Arc<Shared>, seconds: u64) {
    shared.private.store(true, Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut since = std::time::Instant::now();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if shared.busy() || !shared.clients.lock().unwrap_or_else(|e| e.into_inner()).is_empty() { since = std::time::Instant::now(); }
            if since.elapsed().as_secs() >= seconds { shared.settle(); std::process::exit(0); }
        }
    });
}

pub fn serve(shared: Arc<Shared>, listener: TcpListener, token: Option<String>) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    { let s = shared.clone(); std::thread::spawn(move || s.clock()); }
    for stream in listener.incoming().flatten() {
        let (shared, token) = (shared.clone(), token.clone());
        std::thread::spawn(move || {
            let id = NEXT.fetch_add(1, Ordering::SeqCst);
            let mut me = Client { id, player: 0, authorized: token.is_none() };
            let _ = client(&shared, stream, &mut me, token.as_deref());
            shared.clients.lock().unwrap().remove(&id);
            if let Some(g) = shared.write().as_mut() { if me.player > 0 { if let Some(p) = g.meta.players.iter_mut().find(|p| p.id == me.player) { p.online = false; } } }
        });
    }
}
fn client(shared: &Arc<Shared>, mut stream: TcpStream, me: &mut Client, token: Option<&str>) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let mut out = stream.try_clone()?;
    std::thread::spawn(move || { for m in rx { if out.write_all(&m).is_err() { break; } } let _ = out.shutdown(std::net::Shutdown::Both); });
    if me.authorized { shared.clients.lock().unwrap().insert(me.id, tx.clone()); }
    loop {
        let raw = read_frame(&mut stream)?;
        let q: Value = match serde_json::from_slice(&raw) { Ok(v) => v, Err(e) => { let _ = tx.send(frame(&json!({"id": null, "ok": false, "error": e.to_string()}))); continue; } };
        let (id, method, params) = (q["id"].clone(), q["method"].as_str().unwrap_or_default().to_string(), q.get("params").cloned().unwrap_or(json!({})));
        if !me.authorized {
            let ok = method == "hello" && params["token"].as_str() == token;
            if ok { me.authorized = true; shared.clients.lock().unwrap().insert(me.id, tx.clone()); }
            let _ = tx.send(frame(&if ok { json!({"id": id, "ok": true, "result": {}}) } else { json!({"id": id, "ok": false, "error": "enter the server password"}) }));
            if !ok { return Ok(()); }
            continue;
        }
        if method == "game.join" {
            let r = join(shared, me, &params);
            let _ = tx.send(frame(&views::envelope(id, r)));
            continue;
        }
        if views::slow(&method) {
            let (shared, tx, player) = (shared.clone(), tx.clone(), me.player);
            std::thread::spawn(move || { let r = views::handle(&shared, player, &method, &params); let _ = tx.send(frame(&views::envelope(id, r))); });
        } else {
            let r = views::handle(shared, me.player, &method, &params);
            if tx.send(frame(&views::envelope(id, r))).is_err() { return Ok(()); }
        }
    }
}
fn join(shared: &Shared, me: &mut Client, p: &Value) -> Result<Value, String> {
    let name = p["name"].as_str().ok_or("enter a player name")?.to_string();
    let r = shared.with_idle(|g| {
        if let Some(q) = g.meta.players.iter_mut().find(|q| q.name == name) {
            if q.online && q.id != me.player { return Err("this player is already connected".into()); }
            q.online = true;
            return Ok(q.id);
        }
        let data = g.engine.data.clone();
        let c = data.find_country(p["country"].as_str().unwrap_or_default()).ok_or("unknown country")?;
        if !g.engine.world.country(c).full() || matches!(g.engine.world.country(c).controller, Controller::Player { .. }) { return Err("this country is taken or unavailable".into()); }
        let id = g.meta.players.iter().map(|q| q.id).max().unwrap_or(0).checked_add(1).ok_or("too many players")?;
        g.engine.execute(control(&data, c, &Controller::Player { player: id }))?;
        g.engine.execute(crate::game::usual(c))?;
        g.meta.players.push(Player { id, name, country: Some(c), turn_months: 3, interrupt: 60.0, ready: false, online: true });
        Ok(id)
    })?;
    me.player = r;
    shared.push("players", Value::Null);
    Ok(json!({"player": r}))
}
