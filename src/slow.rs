//! Czemu pobieranie jest wolne: przez internet czy przez stronę.
//! Gdy coś idzie wolno przez dłuższą chwilę, pobieram mały kawałek z szybkiego serwera testowego i porównuję.
use crate::{net, util::*};
use std::{collections::{HashMap, HashSet, VecDeque}, io::Read, sync::{Arc, Mutex}, time::Instant};

const M: f64 = 1_048_576.0;
const SLOW: f64 = 1.5 * M; // poniżej mówię, że jest wolno
const FINE: f64 = 2.0 * M; // dopiero powyżej przestaję (żeby napis nie migał)
const WAIT: f64 = 20.0; // tyle sekund musi iść wolno, zanim zacznę sprawdzać
const AGAIN: f64 = 300.0; // ponowny test najwcześniej po tylu sekundach
const SIZE: usize = 6_000_000; // test pobiera najwyżej tyle bajtów...
const LIMIT: f64 = 4.0; // ...i trwa najwyżej tyle sekund
const SERVERS: [&str; 2] = ["https://speed.cloudflare.com/__down?bytes=6000000", "https://proof.ovh.net/files/10Mb.dat"];
pub const CHECKING: &str = "wolno, sprawdzam dlaczego…";
pub const UNKNOWN: &str = "wolno, ale nie udało się sprawdzić dlaczego";

/// Coś, co się teraz pobiera. Pliki z jednej grupy (mega) liczę razem.
#[derive(Clone)]
pub struct Live { pub id: String, pub group: String, pub done: u64, pub proxy: bool }

fn size(b: f64) -> String { if b >= M { format!("{:.1} MB/s", b / M) } else { format!("{:.0} KB/s", b / 1024.0) } }

/// Prędkość łącza w tej chwili (bajty na sekundę) albo None, gdy żaden serwer nie odpowiada.
pub fn measure() -> Option<f64> {
    SERVERS.iter().find_map(|url| {
        let (_, mut r) = net::open(url, &[], None, 6.0).ok()?;
        let (start, mut got, mut first) = (Instant::now(), 0usize, None);
        let mut buf = vec![0; 65536];
        while got < SIZE && start.elapsed().as_secs_f64() < LIMIT {
            let n = r.read(&mut buf).unwrap_or(0);
            if n == 0 { break }
            got += n;
            if first.is_none() && got >= 262_144 { first = Some((Instant::now(), got)) } // rozpędzanie połączenia nie wlicza się do wyniku
        }
        match first {
            Some((t, b)) if t.elapsed().as_secs_f64() > 0.02 && got - b >= 262_144 => Some((got - b) as f64 / t.elapsed().as_secs_f64()),
            _ if got > 0 => Some(got as f64 / start.elapsed().as_secs_f64().max(0.001)),
            _ => None,
        }
    })
}
/// speed: ta pozycja, total: wszystko, co pobiera program, free: wynik testu puszczonego obok.
fn verdict(speed: f64, total: f64, free: Option<f64>, proxy: bool) -> String {
    let Some(free) = free else { return UNKNOWN.into() };
    if free >= (2.5 * speed).max(512.0 * 1024.0) { // obok zmieściło się dużo więcej, więc to nie łącze
        return format!("wolno przez {} — Twój internet ma jeszcze zapas ok. {}", if proxy { "proxy" } else { "stronę" }, size(free));
    }
    if total - speed > (1.5 * speed).max(512.0 * 1024.0) { return format!("łącze zajmują inne pobierania — razem idzie ok. {}", size(total)) }
    format!("wolno przez internet — Twoje łącze daje teraz ok. {}", size(total.max(free)))
}

#[derive(Default)]
struct Mem { marks: HashMap<String, VecDeque<(f64, u64)>>, since: HashMap<String, f64>, was: HashSet<String>, free: Option<f64>, at: Option<f64> }
pub struct Slow { texts: Mutex<HashMap<String, String>>, mem: Mutex<Mem> }
impl Slow {
    pub fn new() -> Arc<Slow> { Arc::new(Slow { texts: Default::default(), mem: Default::default() }) }
    pub fn why(&self, id: &str) -> String { lock(&self.texts).get(id).cloned().unwrap_or_default() }
    pub fn start(self: &Arc<Self>, active: impl Fn() -> Vec<Live> + Send + 'static) {
        let me = self.clone();
        spawn(move || { let t = Instant::now(); loop { nap(2.0); me.step(t.elapsed().as_secs_f64(), &active(), &measure) } });
    }
    fn step(&self, now: f64, live: &[Live], test: &dyn Fn() -> Option<f64>) {
        let m = &mut *lock(&self.mem);
        m.marks.retain(|k, _| live.iter().any(|l| l.id == *k));
        let mut groups: Vec<(String, String, f64, bool)> = vec![]; // grupa, jej pierwszy plik, prędkość, proxy
        for l in live {
            let q = m.marks.entry(l.id.clone()).or_default();
            q.push_back((now, l.done));
            while now - q[0].0 > WAIT + 4.0 { q.pop_front(); }
            let t = now - q[0].0;
            let v = if t > 0.0 { l.done.saturating_sub(q[0].1) as f64 / t } else { 0.0 };
            match groups.iter_mut().find(|g| g.0 == l.group) { Some(g) => { g.2 += v; g.3 = l.proxy } None => groups.push((l.group.clone(), l.id.clone(), v, l.proxy)) }
        }
        m.since = groups.iter().map(|g| (g.0.clone(), m.since.get(&g.0).copied().unwrap_or(now))).collect();
        let slow: Vec<_> = groups.iter().filter(|g| now - m.since[&g.0] >= WAIT && g.2 < if m.was.contains(&g.0) { FINE } else { SLOW }).collect();
        let fresh = slow.iter().any(|g| !m.was.contains(&g.0));
        let was = std::mem::replace(&mut m.was, slow.iter().map(|g| g.0.clone()).collect());
        if slow.is_empty() { lock(&self.texts).clear(); return }
        if m.at.is_none_or(|t| now - t >= if fresh { 60.0 } else { AGAIN }) {
            let new = slow.iter().map(|g| (g.1.clone(), Some(self.why(&g.1)).filter(|t| was.contains(&g.0) && !t.is_empty()).unwrap_or(CHECKING.into()))).collect();
            *lock(&self.texts) = new;
            (m.free, m.at) = (test(), Some(now));
        }
        let total = groups.iter().map(|g| g.2).sum();
        *lock(&self.texts) = slow.iter().map(|g| (g.1.clone(), verdict(g.2, total, m.free, g.3))).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    fn sim(rates: &[(&str, &str, &dyn Fn(f64) -> f64)], free: Option<f64>, steps: usize, proxy: bool) -> (Arc<Slow>, usize) {
        let (s, n) = (Slow::new(), Cell::new(0));
        let mut done = vec![0f64; rates.len()];
        for i in 0..steps {
            let t = i as f64 * 2.0;
            let live: Vec<Live> = rates.iter().zip(&done).map(|(r, d)| Live { id: r.0.into(), group: r.1.into(), done: *d as u64, proxy }).collect();
            s.step(t, &live, &|| { n.set(n.get() + 1); free });
            for (r, d) in rates.iter().zip(done.iter_mut()) { *d += (r.2)(t + 2.0) * 2.0 }
        }
        (s, n.get())
    }
    #[test]
    fn reasons() {
        let r = |v: f64| move |_: f64| v * M;
        let (s, n) = sim(&[("a", "a", &r(0.3))], Some(10.0 * M), 16, false);
        assert_eq!(s.why("a"), "wolno przez stronę — Twój internet ma jeszcze zapas ok. 10.0 MB/s");
        assert_eq!(n, 1);
        assert_eq!(sim(&[("a", "a", &r(0.3))], Some(10.0 * M), 9, false).1, 0);
        assert!(sim(&[("a", "a", &r(0.3))], Some(0.25 * M), 16, false).0.why("a").starts_with("wolno przez internet"));
        assert_eq!(sim(&[("a", "a", &r(0.0))], None, 16, false).0.why("a"), UNKNOWN);
        let (s, _) = sim(&[("a", "a", &r(0.3)), ("b", "b", &r(6.0))], Some(0.5 * M), 16, false);
        assert!(s.why("a").starts_with("łącze zajmują") && s.why("b").is_empty());
        let v = r(0.4);
        let many: Vec<(&str, &str, &dyn Fn(f64) -> f64)> = ["1", "2", "3", "4", "5", "6"].iter().map(|i| (*i, "mega", &v as _)).collect();
        assert_eq!(sim(&many, Some(9.0 * M), 16, false).1, 0);
        let v = r(0.05);
        let many: Vec<(&str, &str, &dyn Fn(f64) -> f64)> = ["1", "2", "3"].iter().map(|i| (*i, "mega", &v as _)).collect();
        let (s, _) = sim(&many, Some(9.0 * M), 16, true);
        assert!(s.why("1").contains("proxy") && s.why("2").is_empty());
        assert!(sim(&[("a", "a", &|t: f64| if t < 40.0 { 0.3 * M } else { 9.0 * M })], Some(9.0 * M), 45, false).0.why("a").is_empty());
        assert_eq!(sim(&[("a", "a", &r(0.3))], Some(9.0 * M), 200, false).1, 2);
    }
}
