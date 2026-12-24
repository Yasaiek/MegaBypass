//! Tylko w wersji testowej: te same dane idą przez kod w Ruście i w Pythonie, a testy porównują wyniki.
use crate::{convert as kw, films, hosts, mega, net, sort as so, util::*};
use serde_json::json;

fn one(q: &J) -> J {
    let a = |i: usize| q[i].as_str().unwrap_or("");
    let nums = |i: usize| q[i].as_array().map_or(vec![], |v| v.iter().filter_map(J::as_i64).collect::<Vec<_>>());
    match a(0) {
        "link" => match mega::parse_link(a(1)) { Ok(l) => json!([l.folder, l.id, l.key, l.sub, l.node]), Err(e) => json!(e) },
        "clean" => json!(mega::clean(a(1))),
        "proxy" => net::parse_proxy(a(1), a(2)).map_or(J::Null, |p| json!([p.kind, p.host, p.port, p.user, p.password, p.as_megabasterd(), p.as_plain(), p.as_url()])),
        "kind" => json!(so::kind_of(a(1)).name()),
        "formats" => { let mut v: Vec<_> = so::formats_of(a(1)).into_iter().collect(); v.sort(); json!(v) }
        "episode" => json!(films::episode_of(a(1), a(2))),
        "hint" => json!(films::episode_hint(a(1), a(2), &nums(3))),
        "film" => films::parse(a(1)).map_or(J::Null, |p| json!([p.0, p.1, films::site(&p.0)])),
        "other" => json!(hosts::other_id(a(1), a(2))),
        "stream" => hosts::clean_stream(&q[1]).map_or(J::Null, |f| f.json()),
        "title" => json!(hosts::title(a(1))),
        "why" => json!(films::why(a(1), a(2), q[3] == true, q[4] == true)),
        "choice" => json!(kw::clean(a(1), a(2))),
        "request" => json!(kw::request(a(1), a(2))),
        "plan" => kw::plan(a(1), a(2), a(3), &kw::Info { video: a(4).into(), audio: a(5).into(), rate: q[6].as_i64().unwrap_or(0), length: 1.0 }).map_or_else(|e| json!(e.text()), |p| json!(p)),
        "counter" => { let c = so::Counter::new(nums(1), q[2].as_i64().unwrap_or(0)); json!([c.first, nums(3).iter().map(|n| c.over(*n)).collect::<Vec<_>>()]) }
        "join" => json!(net::url_join(a(1), a(2))),
        "norm" => json!(norm(a(1))),
        "ext" => json!([split_ext(a(1)).0, split_ext(a(1)).1, base_name(a(1)), dir_name(a(1))]),
        "size" => json!(fmt(q[1].as_f64().unwrap_or(0.0), "/s")),
        "gaps" => films::Episodes::default().gaps(a(1), a(2), q[3].as_i64().unwrap_or(0), &nums(4)),
        "sort" => so::manual_sort(a(1), q[2] == true, &[], &|_| vec![], so::names_for(a(3)), so::formats_of(a(4))).unwrap_or_else(|e| json!(e.text())),
        "mac" => {
            let key = b64_dec(a(2)).unwrap();
            let (k, n, m) = mega::split_key(&key);
            mega::file_mac(a(1), file_size(a(1)), &k, &n, &|| Ok(())).map_or_else(|e| json!(e.text()), |x| json!([hex(&k), hex(&n), hex(&m), hex(&x)]))
        }
        x => panic!("{x}"),
    }
}
/// --compare pytania.json odpowiedzi.json
pub fn main(from: &str, to: &str) {
    let q = load_json(from.as_ref()).unwrap();
    let r: Vec<J> = q.as_array().unwrap().iter().map(one).collect();
    std::fs::write(to, J::Array(r).to_string()).unwrap();
}
