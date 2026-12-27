//! Co jest w linku mega, zanim coś się pobierze: nazwy, rozmiary, długość filmów i miniatury. Wszystko z samej listy,
//! więc nie zużywa limitu transferu.
use super::*;

/// Plik z listy mega.
pub(super) struct Item { pub parts: Vec<String>, pub size: u64, pub key: Vec<u8>, pub node: String, pub fa: String, pub ts: i64 }
/// Link obejrzany przed chwilą: klucze i adresy miniatur, żeby nie pytać o listę drugi raz.
pub(super) struct Look { link: String, share: String, files: HashMap<String, (Vec<u8>, String)>, urls: Mutex<HashMap<String, (String, Instant)>> }
const LOOKS: usize = 12;

impl Engine {
    /// Zawartość linku do okna wyboru.
    pub fn peek(&self, link: &str) -> J {
        let r = parse_link(link).map_err(E::Msg).and_then(|i| self.peek_at(link, &i).map_err(|e| match e { E::Api(c) => E::msg(api_text(c, i.folder)), e => e }));
        r.unwrap_or_else(|e| json!({"ok": false, "error": e.text()}))
    }
    fn peek_at(&self, link: &str, info: &Link) -> R<J> {
        let end = Instant::now() + secs(60.0);
        let alive = || if self.stopping.load(SeqCst) { Err(E::Stop) } else if Instant::now() > end { Err(E::msg("mega chwilowo nie oddaje tego linku — spróbuję jeszcze raz")) } else { Ok(()) };
        let (name, items) = if info.folder { self.folder(info, &alive)? } else { (String::new(), vec![self.single(info, &alive)?]) };
        let files: Vec<J> = items.iter().map(|i| {
            let (name, kind) = (i.parts.last().map_or("", |s| s), so::kind_of(i.parts.last().map_or("", |s| s)));
            let dir = i.parts[..i.parts.len().saturating_sub(1)].iter().skip(usize::from(info.folder && info.node.is_empty())).cloned().collect::<Vec<_>>().join("/");
            let m = media(&i.fa, &i.key).filter(|_| kind != Kind::Photo).unwrap_or_default();
            json!({"n": i.node, "name": name, "dir": dir, "size": i.size, "ts": i.ts, "kind": kind.name(), "secs": m.0, "w": m.1, "h": m.2, "pic": attr(&i.fa, 0).is_some()})
        }).collect();
        let look = Look { link: link_id(link), share: if info.folder { info.id.clone() } else { String::new() }, files: items.into_iter().map(|i| (i.node, (i.key, i.fa))).collect(), urls: Mutex::default() };
        let mut l = lock(&self.looks);
        l.retain(|x| x.link != look.link);
        l.push_back(Arc::new(look));
        if l.len() > LOOKS { l.pop_front(); }
        Ok(json!({"ok": true, "name": name, "files": files}))
    }
    /// Miniatury plików z obejrzanego linku -> {plik: obrazek jako data:}. Czego nie ma, tego brakuje w odpowiedzi.
    pub fn peek_pics(&self, link: &str, nodes: &[String]) -> J {
        let id = link_id(link);
        let Some(look) = lock(&self.looks).iter().find(|x| x.link == id).cloned() else { return json!({}) };
        let mut groups: HashMap<String, Vec<(&String, String)>> = HashMap::new(); // każda grupa leży na innym serwerze
        for n in nodes.iter().take(200) {
            if let Some((g, h)) = look.files.get(n).and_then(|f| attr(&f.1, 0)) { groups.entry(g).or_default().push((n, h)) }
        }
        let (groups, next, out) = (groups.into_iter().collect::<Vec<_>>(), AtomicUsize::new(0), Mutex::new(serde_json::Map::new()));
        std::thread::scope(|s| for _ in 0..groups.len().min(8) {
            s.spawn(|| while let Some((g, list)) = groups.get(next.fetch_add(1, SeqCst)) {
                for again in [false, true] { // adres z pamięci mógł już wygasnąć
                    match self.pics_of(&look, g, list, again) {
                        Ok(got) => { lock(&out).extend(got); break }
                        Err(e) => if cfg!(test) { println!("grupa {g}: {}", e.text()) }
                    }
                }
            });
        });
        J::Object(out.into_inner().unwrap_or_else(|e| e.into_inner()))
    }
    fn pics_of(&self, look: &Look, group: &str, list: &[(&String, String)], fresh: bool) -> R<Vec<(String, J)>> {
        let known = lock(&look.urls).get(group).filter(|u| !fresh && u.1.elapsed().as_secs() < 60).map(|u| u.0.clone());
        let url = match known { Some(u) => u, None => {
            let params = if look.share.is_empty() { String::new() } else { format!("&n={}", look.share) };
            let u = js(&self.api_once(None, &json!({"a": "ufa", "fah": list[0].1, "ssl": 2, "r": 1}), &params, 15)?, "p").to_string();
            if !u.starts_with("http") { return Err(E::msg("mega: niezrozumiała odpowiedź")) }
            lock(&look.urls).insert(group.into(), (u.clone(), Instant::now()));
            u
        } };
        let ids: Vec<(Vec<u8>, &String)> = list.iter().filter_map(|(n, h)| Some((b64_dec(h).filter(|h| h.len() == 8)?, *n))).collect();
        let body: Vec<u8> = ids.iter().flat_map(|x| x.0.clone()).collect();
        // przy „Connection: close” serwer z miniaturami oddaje pustą odpowiedź
        let mut r = net::ask(None, "POST", &format!("{url}/0"), &[("Connection", "keep-alive")], Some(&body), Duration::from_secs(20))?;
        if r.status != 200 { return Err(E::Http(r.status)) }
        let data = r.read_all(64 << 20)?;
        if cfg!(test) { println!("grupa {group}: {} próśb, {} B", ids.len(), data.len()) }
        let (mut at, mut out) = (0, vec![]);
        while let Some(head) = data.get(at..at + 12) { // 8 bajtów numeru, 4 bajty długości, zaszyfrowany obrazek
            let len = u32::from_le_bytes(head[8..].try_into().unwrap()) as usize;
            let Some(pic) = data.get(at + 12..at + 12 + len) else { break };
            for (_, n) in ids.iter().filter(|x| x.0 == head[..8]) {
                let pic = cbc_decrypt(&split_key(&look.files[*n].0).0, pic);
                if pic.starts_with(&[0xff, 0xd8]) { out.push((n.to_string(), json!(format!("data:image/jpeg;base64,{}", b64_enc(&pic))))) }
            }
            at += 12 + len;
        }
        Ok(out)
    }
}

/// „825:0*ihB0H9HoRAQ/191:8*S8dghrOSNxI” -> (grupa, treść) danego rodzaju: 0 = miniatura, 8 = dane filmu.
fn attr(fa: &str, kind: u32) -> Option<(String, String)> {
    let mark = format!("{kind}*");
    fa.split('/').find_map(|p| { let (g, rest) = p.split_once(':')?; Some((g.to_string(), rest.strip_prefix(&mark)?.to_string())) })
}
/// (długość w sekundach, szerokość, wysokość) filmu; zapis jak w programach mega.
fn media(fa: &str, key: &[u8]) -> Option<(u32, u32, u32)> {
    let raw = b64_dec(&attr(fa, 8)?.1).filter(|r| r.len() == 8 && key.len() == 32)?;
    let k: Vec<u32> = key[16..].chunks_exact(4).map(|c| u32::from_be_bytes(c.try_into().unwrap())).collect();
    let mut d = [0, 4].map(|i| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap()));
    const DELTA: u32 = 0x9E37_79B9;
    let mut sum = DELTA.wrapping_mul(32); // XXTEA dla dwóch liczb: 6 + 52 / 2 rund
    while sum != 0 {
        let e = (sum >> 2 & 3) as usize;
        for p in [1, 0] {
            let (z, y) = (d[1 - p], d[1 - p]);
            d[p] = d[p].wrapping_sub(((z >> 5 ^ y << 2).wrapping_add(y >> 3 ^ z << 4)) ^ ((sum ^ y).wrapping_add(k[p ^ e] ^ z)));
        }
        sum = sum.wrapping_sub(DELTA);
    }
    let v: Vec<u32> = d.iter().flat_map(|x| x.to_le_bytes()).map(u32::from).collect();
    if v[7] >= 254 { return None } // mega nie rozpoznało pliku
    let mut w = (v[0] >> 1) + ((v[1] & 127) << 7);
    if v[0] & 1 > 0 { w = (w << 3) + 16384 }
    let mut h = v[2] + ((v[3] & 63) << 8);
    if v[1] & 128 > 0 { h = (h << 3) + 16384 }
    let mut t = (v[4] >> 7) + (v[5] << 1) + (v[6] << 9);
    if v[4] & 64 > 0 { t = t * 60 + 131100 }
    Some((t, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Prawdziwe mega, folder testowy z kodu mega: cargo test looking -- --ignored --nocapture
    #[test]
    #[ignore]
    fn looking() {
        let e = Engine::new("https://g.api.mega.co.nz/cs", std::env::temp_dir().join("mb-look"), String::new(), |_, _| 0);
        let link = std::env::var("MB_LOOK").unwrap();
        let (t, j) = (Instant::now(), e.peek(&link));
        let all = jlist(&j, "files");
        println!("{} plików w {:.1} s, z długością {}", all.len(), t.elapsed().as_secs_f64(), all.iter().filter(|f| ji(f, "secs") > 0).count());
        for f in all.iter().filter(|f| ji(f, "secs") > 0).take(6) { println!("{} s, {}x{}, {} MB", f["secs"], f["w"], f["h"], ji(f, "size") >> 20) }
        let want: Vec<String> = all.iter().filter(|f| jb(f, "pic")).take(60).map(|f| js(f, "n").to_string()).collect();
        for _ in 0..2 { let t = Instant::now(); let p = e.peek_pics(&link, &want); println!("miniatury: {} z {} w {:.1} s", p.as_object().unwrap().len(), want.len(), t.elapsed().as_secs_f64()) }
    }
}
