//! Ile dużych plików z mega pobierać naraz. Automat próbuje o jeden plik więcej i zostawia go tylko wtedy, gdy całość
//! naprawdę przyspieszyła; co jakiś czas sprawdza też, czy nie wystarczy mniej (wtedy każdy plik kończy się szybciej).
pub const MIN: usize = 2;
pub const MAX: usize = 8;
const START: usize = 4;
const WARM: f64 = 4.0; // sekundy na rozpędzenie się po zmianie
const LOOK: f64 = 8.0; // tyle trwa pomiar
const REST: f64 = 90.0; // przerwa między próbami, gdy już jest dobrze
const GAIN: f64 = 1.07; // o tyle musi przyspieszyć, żeby dodatkowy plik miał sens
const SAME: f64 = 0.97;

#[derive(PartialEq, Clone, Copy, Debug)]
enum Mode { Look, Up, Down }
pub struct Pace { level: usize, best: f64, mode: Mode, down: bool, rest: f64, from: Option<(f64, Option<(f64, u64)>)> }
impl Default for Pace { fn default() -> Pace { Pace { level: START, best: 0.0, mode: Mode::Look, down: false, rest: 0.0, from: None } } }
impl Pace {
    pub fn level(&self) -> usize { self.level }
    /// Pauza, limit albo proxy: pomiar z tej chwili nic nie mówi o łączu.
    pub fn stop(&mut self) { self.from = None }
    /// now: sekundy, live i waiting: duże pliki w toku i czekające, bytes: licznik wszystkiego, co przyszło.
    pub fn feed(&mut self, now: f64, live: usize, waiting: usize, bytes: u64) {
        if live == 0 || live > self.level || waiting == 0 && live < self.level || now < self.rest { return self.stop() }
        let (t, mark) = *self.from.get_or_insert((now, None));
        let Some((t0, b0)) = mark else { if now - t >= WARM { self.from = Some((t, Some((now, bytes)))) } return };
        if now - t0 < LOOK { return }
        self.from = None;
        self.judge(bytes.saturating_sub(b0) as f64 / (now - t0), now);
    }
    fn judge(&mut self, speed: f64, now: f64) {
        match self.mode {
            Mode::Look => {
                self.best = speed;
                if self.down && self.level > MIN { self.go(Mode::Down) } else if self.level < MAX { self.go(Mode::Up) } else { self.settle(now) }
            }
            Mode::Up if speed > self.best * GAIN => { self.best = speed; if self.level < MAX { self.go(Mode::Up) } else { self.settle(now) } }
            Mode::Up => { self.level -= 1; self.settle(now) }
            Mode::Down if speed >= self.best * SAME => { self.best = self.best.max(speed); if self.level > MIN { self.go(Mode::Down) } else { self.settle(now) } }
            Mode::Down => { self.level += 1; self.settle(now) }
        }
    }
    fn go(&mut self, m: Mode) { self.mode = m; if m == Mode::Up { self.level += 1 } else { self.level -= 1 } }
    /// Dobrze jest; następna próba za chwilę, na zmianę w górę i w dół.
    fn settle(&mut self, now: f64) { (self.mode, self.down, self.rest) = (Mode::Look, !self.down, now + REST) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Łącze o danej przepustowości, jeden plik najwyżej each; zwraca poziomy z ostatnich minut.
    fn line(cap: f64, each: f64, waiting: usize) -> Vec<usize> {
        let (mut p, mut bytes, mut seen) = (Pace::default(), 0.0, vec![]);
        for i in 0..6000 {
            let live = p.level().min(if waiting > 0 { 99 } else { 1 });
            bytes += (live as f64 * each).min(cap) * 0.3 * (1.0 + 0.02 * (i as f64 * 0.7).sin());
            p.feed(i as f64 * 0.3, live, waiting, bytes as u64);
            if i > 3000 { seen.push(p.level()) }
        }
        seen
    }
    #[test]
    fn finds_level() {
        assert!(line(80e6, 10e6, 50).iter().all(|l| *l >= 7), "szybkie łącze: dużo plików");
        assert!(line(3e6, 3e6, 50).iter().all(|l| *l <= 3), "wolne łącze: mało plików");
        let mid = line(50e6, 10e6, 50);
        assert!(mid.iter().filter(|l| **l == 5).count() * 10 > mid.len() * 7, "pięć plików wypełnia łącze: {mid:?}");
        assert!(line(80e6, 10e6, 0).iter().all(|l| *l == START), "jeden plik: nie ma czego mierzyć");
    }
}
