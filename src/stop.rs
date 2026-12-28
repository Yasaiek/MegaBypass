//! Jeden link mega: zatrzymanie, wznowienie oraz zatrzymanie z usunięciem jego plików.
//! Usuwam tylko to, co ten link sam zapisał (Job.out i jego folder roboczy). Plików, które leżały tam wcześniej, nie ruszam.
use super::*;

impl Job {
    pub(super) fn held(&self) -> bool { self.held.load(SeqCst) }
    /// Zapamiętuje gotowy plik razem z rozmiarem: po nim poznam, że to dalej ten sam plik.
    pub(super) fn made(&self, path: &str) { lock(&self.out).push((path.into(), file_size(path))) }
}
impl Engine {
    fn chosen(&self, ids: &str) -> Vec<Arc<Job>> { let ids: HashSet<&str> = ids.lines().map(str::trim).collect(); self.jobs().into_iter().filter(|j| ids.contains(j.id.as_str())).collect() }
    /// on: link staje, a pobrane kawałki czekają na wznowienie.
    pub(super) fn hold_link(&self, ids: &str, on: bool) -> J {
        let list = self.chosen(ids);
        for j in &list {
            j.held.store(on, SeqCst);
            if on { for f in j.files() { let _m = lock(&f.m); f.hold.store(true, SeqCst) } }
        }
        self.save();
        json!({"ok": !list.is_empty(), "error": "tego linku nie ma już w kolejce"})
    }
    pub(super) fn drop_link(&self, ids: &str) -> J {
        let list = self.chosen(ids);
        for j in &list {
            let mut m = lock(&j.m);
            if m.state == "run" { m.state = "reset".into() }
            for f in &m.files { f.cancel.store(true, SeqCst) }
        }
        lock(&self.s).jobs.retain(|j| !list.iter().any(|x| Arc::ptr_eq(x, j)));
        self.save();
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end && list.iter().any(|j| lock(&j.m).busy || j.files().iter().any(|f| f.live.load(SeqCst))) { nap(0.05) }
        let (mut gone, mut left, mut old) = (HashSet::new(), 0, false);
        for j in &list { let (n, l) = wipe(j); gone.extend(n); left += l; old |= j.old.load(SeqCst) }
        so::forget_gone();
        lock(&self.s).recent.retain(|r| !gone.contains(&path_key(js(r, "file"))));
        json!({"ok": !list.is_empty(), "error": "tego linku nie ma już w kolejce", "removed": gone.len(), "left": left, "old": old})
    }
}
/// Pliki jednego linku -> (usunięte, ile się nie dało). Foldery znikają tylko puste i tylko wewnątrz miejsca zapisu.
fn wipe(j: &Job) -> (Vec<String>, usize) {
    let (mut gone, mut left, mut dirs) = (vec![], 0, vec![]);
    for (p, size) in std::mem::take(&mut *lock(&j.out)) {
        if !is_file(&p) || file_size(&p) != size { continue }
        if so::remove(&p).is_ok() { gone.push(path_key(&p)); dirs.push(dir_name(&p).to_string()) } else { left += 1 }
    }
    if j.staging.is_empty() {
        for f in j.files() {
            let part = format!("{}.mctemp", f.path);
            let was = is_file(&part);
            for x in [part, format!("{}.mctemp.chunk", f.path), format!("{}.mctemp.chunk.tmp", f.path)] { if is_file(&x) && so::remove(&x).is_err() { left += 1 } }
            if was { dirs.push(dir_name(&f.path).to_string()) }
        }
    } else {
        gone.extend(so::collect(&j.staging, false).iter().map(|p| path_key(p)));
        let _ = so::patient(|| if is_dir(&j.staging) { std::fs::remove_dir_all(&j.staging) } else { Ok(()) });
        if is_dir(&j.staging) { let stay = so::collect(&j.staging, true); left += stay.len(); let stay: HashSet<String> = stay.iter().map(|p| path_key(p)).collect(); gone.retain(|g| !stay.contains(g)) }
        so::rmdir(dir_name(&j.staging));
    }
    let base = format!("{}\\", path_key(&j.base).trim_end_matches('\\'));
    for d in dirs {
        let mut d = norm(&d);
        while format!("{}\\", path_key(&d)).starts_with(&base) && path_key(&d).len() >= base.len() {
            if exists(&d) && std::fs::remove_dir(&d).is_err() { break }
            d = dir_name(&d).to_string();
        }
    }
    (gone, left)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wiping() {
        let d = norm(&std::env::temp_dir().join(format!("mbwipe{:x}", random())).to_string_lossy());
        let put = |p: &str| { let f = join(&d, p); std::fs::create_dir_all(dir_name(&f)).unwrap(); std::fs::write(&f, p).unwrap(); f };
        let new = |sort: Vec<String>, id: &str| Job::new(id.into(), "x".into(), join(&d, "baza"), NewJob { only: HashSet::new(), sort, folder: String::new(), series: String::new(), ep: 0, skip: vec![], names: so::names_for("pl"), formats: HashSet::new(), start: 0 });
        let (mine, keep, changed) = (put("baza\\Mix\\pod\\a.jpg"), put("baza\\Mix\\moje.jpg"), put("baza\\Mix\\b.jpg"));
        let j = new(vec![], "1");
        for f in [&mine, &changed] { j.made(f) }
        std::fs::write(&changed, "ktoś to przerobił").unwrap();
        lock(&j.m).files.push(File::new(1, "c".into(), 9, vec![0; 32], String::new(), join(&d, "baza\\Mix\\pod\\c.mp4"), St::Wait));
        put("baza\\Mix\\pod\\c.mp4.mctemp"); put("baza\\Mix\\pod\\c.mp4.mctemp.chunk");
        let (gone, left) = wipe(&j);
        assert_eq!((gone.len(), left), (1, 0));
        assert!(!exists(&join(&d, "baza\\Mix\\pod")) && is_file(&keep) && is_file(&changed));
        let k = new(vec!["folders".into()], "2");
        let (done, other) = (put("baza\\1\\1.jpg"), put("baza\\_pobieranie\\3\\inny.mp4"));
        put("baza\\_pobieranie\\2\\x\\film.mp4"); put("baza\\_pobieranie\\2\\x\\reszta.mp4.mctemp");
        k.made(&done);
        assert_eq!(wipe(&k).0.len(), 2);
        assert!(!exists(&join(&d, "baza\\1")) && !exists(&join(&d, "baza\\_pobieranie\\2")) && is_file(&other) && is_dir(&join(&d, "baza")));
        so::delete_tree(&d);
    }
}
