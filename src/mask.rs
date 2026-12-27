//! Nowa tożsamość w zakładce „Strony”: osobna przeglądarka ze strefą czasu z kraju proxy, angielskim językiem i innym
//! „odciskiem” obrazu, dźwięku i karty graficznej. Rodzaj łącza (domowe, serwerownia) tylko rozpoznaję: tego nie da się podrobić.
use crate::{net::{self, Proxy}, util::*};

const WHO: &str = "http://ip-api.com/json/?fields=status,countryCode,timezone,mobile,hosting,proxy";
const GPUS: [(&str, &str); 8] = [
    ("Intel", "Intel(R) UHD Graphics 620 (0x00005917)"), ("Intel", "Intel(R) UHD Graphics 630 (0x00003E92)"), ("Intel", "Intel(R) Iris(R) Xe Graphics (0x00009A49)"), ("Intel", "Intel(R) UHD Graphics (0x00009B41)"),
    ("NVIDIA", "NVIDIA GeForce GTX 1650 (0x00001F82)"), ("NVIDIA", "NVIDIA GeForce GTX 1060 6GB (0x00001C03)"), ("NVIDIA", "NVIDIA GeForce RTX 3060 (0x00002504)"), ("AMD", "AMD Radeon(TM) Graphics (0x00001638)"),
];
// gdy nie da się zapytać o strefę: ta, w której mieszka najwięcej ludzi w danym kraju
const ZONES: &str = "AE Asia/Dubai|AL Europe/Tirane|AM Asia/Yerevan|AR America/Argentina/Buenos_Aires|AT Europe/Vienna|AU Australia/Sydney|AZ Asia/Baku|BA Europe/Sarajevo|BD Asia/Dhaka|BE Europe/Brussels|BG Europe/Sofia|BO America/La_Paz|BR America/Sao_Paulo|BY Europe/Minsk|CA America/Toronto|CH Europe/Zurich|CL America/Santiago|CN Asia/Shanghai|CO America/Bogota|CR America/Costa_Rica|CY Asia/Nicosia|CZ Europe/Prague|DE Europe/Berlin|DK Europe/Copenhagen|DO America/Santo_Domingo|EC America/Guayaquil|EE Europe/Tallinn|EG Africa/Cairo|ES Europe/Madrid|FI Europe/Helsinki|FR Europe/Paris|GB Europe/London|GE Asia/Tbilisi|GH Africa/Accra|GR Europe/Athens|GT America/Guatemala|HK Asia/Hong_Kong|HN America/Tegucigalpa|HR Europe/Zagreb|HU Europe/Budapest|ID Asia/Jakarta|IE Europe/Dublin|IL Asia/Jerusalem|IN Asia/Kolkata|IQ Asia/Baghdad|IR Asia/Tehran|IS Atlantic/Reykjavik|IT Europe/Rome|JP Asia/Tokyo|KE Africa/Nairobi|KH Asia/Phnom_Penh|KR Asia/Seoul|KZ Asia/Almaty|LT Europe/Vilnius|LU Europe/Luxembourg|LV Europe/Riga|MA Africa/Casablanca|MD Europe/Chisinau|MK Europe/Skopje|MM Asia/Yangon|MN Asia/Ulaanbaatar|MT Europe/Malta|MX America/Mexico_City|MY Asia/Kuala_Lumpur|NG Africa/Lagos|NL Europe/Amsterdam|NO Europe/Oslo|NP Asia/Kathmandu|NZ Pacific/Auckland|PA America/Panama|PE America/Lima|PH Asia/Manila|PK Asia/Karachi|PL Europe/Warsaw|PT Europe/Lisbon|PY America/Asuncion|RO Europe/Bucharest|RS Europe/Belgrade|RU Europe/Moscow|SA Asia/Riyadh|SE Europe/Stockholm|SG Asia/Singapore|SI Europe/Ljubljana|SK Europe/Bratislava|TH Asia/Bangkok|TN Africa/Tunis|TR Europe/Istanbul|TW Asia/Taipei|UA Europe/Kiev|US America/New_York|UY America/Montevideo|UZ Asia/Tashkent|VE America/Caracas|VN Asia/Ho_Chi_Minh|ZA Africa/Johannesburg";

pub struct Mask { pub seed: u64, zone: String }
impl Mask {
    pub fn new(cc: &str, tz: &str) -> Mask { Mask { seed: random(), zone: if zone_ok(tz) { tz.into() } else { zone_of(cc).into() } } }
    /// Język całej przeglądarki, więc obejmuje też ramki i wątki poboczne strony.
    pub fn args(&self) -> &'static str { " --lang=en-US --accept-lang=en-US,en" }
    /// Strefa czasu: polecenie DevTools (Emulation.setTimezoneOverride), bo Edge nie ma do tego przełącznika.
    pub fn zone(&self) -> String { serde_json::json!({"timezoneId": self.zone}).to_string() }
    pub fn script(&self) -> String {
        let g = GPUS[(self.seed >> 32) as usize % GPUS.len()];
        include_str!("maska.js").replacen("SEED,", &format!("{},", self.seed as u32), 1).replacen("GPU,", &format!("['Google Inc. ({0})', 'ANGLE ({0}, {1} Direct3D11 vs_5_0 ps_5_0, D3D11)'],", g.0, g.1), 1)
    }
    /// Rozmiar okna co do punktu też zdradza, że to ten sam komputer.
    pub fn trim(&self) -> (i32, i32) { ((self.seed % 24) as i32, (self.seed / 24 % 24) as i32) }
}
/// Trafia do ustawień przeglądarki, a odpowiedź idzie przez obce proxy: przepuszczam tylko zwykłą nazwę strefy.
fn zone_ok(z: &str) -> bool { z.len() < 40 && hit(r"^[A-Z][A-Za-z_]+(/[A-Z][A-Za-z_-]+){1,2}$", z) }
fn zone_of(cc: &str) -> &'static str { ZONES.split('|').find_map(|z| z.split_once(' ').filter(|z| z.0 == cc)).map_or("Etc/UTC", |z| z.1) }

/// Pytanie idzie przez samo proxy, więc serwis widzi jego adres, a nie użytkownika. (strefa, rodzaj łącza)
pub fn who(p: &Proxy) -> Option<(String, &'static str)> {
    let url = if cfg!(debug_assertions) { std::env::var("MEGABYPASS_WHO").ok() } else { None }.unwrap_or(WHO.into());
    let v: J = net::limited(6.0, || { let mut r = net::ask(Some(p), "GET", &url, &[], None, secs(5.0))?; Ok(serde_json::from_slice(&r.read_all(4096)?).unwrap_or(J::Null)) }).ok()?;
    read(&v)
}
fn read(v: &J) -> Option<(String, &'static str)> {
    let z = js(v, "timezone");
    if js(v, "status") != "success" || !zone_ok(z) { return None }
    Some((z.into(), if jb(v, "hosting") { "host" } else if jb(v, "mobile") { "mobile" } else if jb(v, "proxy") { "known" } else { "home" }))
}
/// Kolejność przy wyborze: najpierw domowe, na końcu serwerownie.
pub fn rank(link: &str) -> u8 { match link { "home" => 0, "mobile" => 1, "known" => 2, "host" => 4, _ => 3 } }
/// Adres bez znaczników, po których strona poznaje, skąd i kto przyszedł.
pub fn clean(url: &str) -> String {
    let (rest, tail) = url.split_once('#').map_or((url, ""), |x| x);
    let Some((base, q)) = rest.split_once('?') else { return url.into() };
    let q: Vec<&str> = q.split('&').filter(|x| !hit(r"(?i)^(utm_\w+|fbclid|gclid|gclsrc|dclid|msclkid|yclid|twclid|ttclid|igshid|igsh|mc_eid|mc_cid|_ga|_gl|si|sid|sessionid|session_id|phpsessid|jsessionid)=", x)).collect();
    format!("{base}{}{}{}{}", if q.is_empty() { "" } else { "?" }, q.join("&"), if tail.is_empty() { "" } else { "#" }, tail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn zones() {
        assert_eq!(Mask::new("DE", "").zone, "Europe/Berlin");
        assert_eq!(Mask::new("US", "America/Los_Angeles").zone, "America/Los_Angeles");
        assert_eq!(Mask::new("US", "America/Argentina/Buenos_Aires").zone, "America/Argentina/Buenos_Aires");
        for z in ["X --proxy-server=evil", "Europe/Berlin --x", "Europe/Berlin\" --x", "", "x"] { assert_eq!(Mask::new("??", z).zone, "Etc/UTC", "{z}") }
        assert!(ZONES.split('|').all(|z| z.len() > 4 && zone_ok(&z[3..])));
    }
    #[test]
    fn links() {
        let r = |h, m, p| read(&json!({"status": "success", "timezone": "Europe/Rome", "hosting": h, "mobile": m, "proxy": p})).unwrap().1;
        assert_eq!([r(false, false, false), r(true, false, true), r(false, true, false), r(false, false, true)], ["home", "host", "mobile", "known"]);
        assert!(read(&json!({"status": "fail"})).is_none() && read(&json!({"status": "success", "timezone": "a b"})).is_none());
    }
    #[test]
    fn script_is_filled() {
        let (a, b) = (Mask { seed: 5, zone: String::new() }.script(), Mask { seed: 6, zone: String::new() }.script());
        assert!(a != b && a.contains("const seed = 5, gpu = ['Google Inc."), "{}", &a[..500]);
    }
    #[test]
    fn addresses() {
        assert_eq!(clean("https://a.b/x?v=1&utm_source=q&fbclid=2#t"), "https://a.b/x?v=1#t");
        assert_eq!(clean("https://a.b/x?sid=2"), "https://a.b/x");
        assert_eq!(clean("https://a.b/#x?sid=2"), "https://a.b/#x?sid=2");
    }
}
