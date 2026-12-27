// Znaki zapytania przy ustawieniach: najedź, kliknij albo wejdź klawiszem Tab, a pokaże się wyjaśnienie.
// Selektor wskazuje pole albo jego nazwę; przycisk staje obok nazwy.
(() => {
  const PANEL = [
    ["label[for=folder]", "Tu trafią pliki z mega. Puste pole oznacza folder Pobrane w Windows."],
    ["label[for=cdaFolder]", "Tu trafią filmy z YouTube, CDA, VK i innych stron. Puste pole oznacza osobny podfolder dla każdej strony w folderze na mega."],
    ["#animeBtn", "Dla seriali i anime: wszystko trafia do jednego folderu, a odcinki dostają nazwy „Nazwa odc. 1”, „Nazwa odc. 2”. Układanie plików niżej jest wtedy wyłączone."],
    ["#modeBypass + span b", "Skracacze i pasty program otwiera przez bypass.city i sam wyciąga z nich właściwy link. Jeśli strona poprosi o captchę, klikasz ją Ty."],
    ["#modeMega + span b", "Pobiera tylko linki prowadzące prosto do mega albo filmu. Skracacze czekają w kolejce, aż wrócisz do trybu z bypass.city."],
    ["#filmFormat", "Nie wiesz? Zostaw mp4, działa wszędzie. mp3, m4a, opus, ogg, flac i wav to sam dźwięk. Gdy strona nie ma wybranego formatu, program zamieni plik sam, a to chwilę trwa."],
    ["#filmQuality", "Wyższa jakość to większy plik. Gdy film nie ma wybranej, program weźmie najbliższą niższą."],
    ["#optFolders + span b", "Przykład: masz już foldery 1, 2 i 3, więc następny link trafi do folderu 4. Wyłączone: wszystko leży razem."],
    ["#optAskName + span b", "Linki wklejone ręcznie ruszają od razu, bez pytania. Nazwany folder zastępuje numer. Gdy taki już jest, nowe pliki do niego dojdą i nic się nie nadpisze."],
    ["#optSplit + span b", "Wyłączone: zdjęcia i filmy leżą razem. Inne pliki, np. txt, zostają obok, o ile ich nie usuniesz."],
    ["#optRename + span b", "Wyłączone: pliki zachowują nazwy z mega. Gdy dwa nazywają się tak samo, drugi dostanie dopisek (2), nic się nie nadpisze."],
    ["#optClean + span b", "Usuniętych plików nie ma w Koszu, więc nie da się ich przywrócić. Zdjęcia i filmy zostają, chyba że sam wybierzesz ich format."],
    ["#optClip", "Program patrzy tylko na skopiowany tekst, w którym jest link. Nigdzie go nie wysyła, a hasła i zwykły tekst pomija."],
    ["#optAuto", "Okno samo nie wyskakuje. Otworzysz je, klikając ikonę przy zegarze, a przerwane pobieranie ruszy dalej."],
    ["#optTray", "Włączone: krzyżyk tylko chowa okno. Wyłączone: krzyżyk zamyka program i przerywa pobieranie, które ruszy dalej po ponownym włączeniu."],
    ["#optThumbs", "Wyłącz, gdy nie chcesz, żeby ktoś obok widział, co pobierasz, albo gdy komputer zwalnia."],
    ["#optUpdate", "Program nie aktualizuje się w trakcie pobierania ani gry na pełnym ekranie. Wyłączone: tylko pokaże, że jest nowa wersja, a zainstalujesz ją sam."],
    ["#cardManual h2", "Działa tylko w folderze, który wskażesz. Paczek bez zdjęć i filmów oraz takich, które wyglądają na program albo grę, nie rusza."],
    ["#optSmart + span", "Proxy to cudzy komputer, przez który idzie połączenie. Mega widzi wtedy jego adres, a nie Twój, więc limit liczy się osobno."],
    ["label[for=pxList]", "Adresy proxy, po jednym w linii, np. 1.2.3.4:8080. Znajdziesz je na stronach z listami proxy."],
    ["label[for=pxLink]", "Na tym pliku program mierzy prędkość każdego proxy. Pasuje dowolny publiczny link do mega, najlepiej do pliku większego niż 10 MB."],
    ["label[for=pxMin]", "Wolniejsze proxy odpadają jako za wolne. 1000 KB/s to około 1 MB/s."],
    ["#pxAuto + span", "Włączone: działające proxy trafiają od razu do pobierania, a po teście zastępują stare. Gdy w trakcie limitu odpadnie cała lista, program sam sprawdzi ją od nowa. Wyłączone: wrzucasz je sam przyciskiem."],
    ["label[for=pgPage]", "Program otwiera tę stronę przez każde proxy i pokazuje, czy się ładuje, czy wyskakuje błąd i jaki. Puste pole: sprawdza tylko, czy przez proxy da się wejść na jakąkolwiek stronę."],
    ["#pgAuto + span", "Włączone: działające proxy trafiają od razu do zakładki „Strony”, a po teście zastępują stare. Wyłączone: wrzucasz je sam przyciskiem."],
    ["#webAuto + span", "Najpierw bierze proxy, których jeszcze nie było. Wyłączone: zostaje przy wybranym, a gdy padnie, sam wybierasz inne z listy."],
    ["#webMask + span", "Strona dostaje nową przeglądarkę: bez ciasteczek, ze strefą czasu z kraju proxy, po angielsku i z innym obrazem, dźwiękiem i kartą graficzną. Najpierw idą proxy z domowych łączy. Strefę i rodzaj łącza podaje ip-api.com, a pytanie idzie przez samo proxy. Wyłącz, jeśli jakaś strona źle działa."],
    ["#webFresh + span", "Ciasteczka i zapisane dane stron znikają, a strona otwiera się od nowa. Przez to po zmianie proxy trzeba się na niej zalogować jeszcze raz. Wyłączone: zostajesz zalogowany."],
  ];
  const TESTER = [
    ["label[for=link]", "Na tym pliku program mierzy prędkość każdego proxy. Pasuje dowolny publiczny link do mega, najlepiej do pliku większego niż 10 MB."],
    ["#kind", "Nie wiesz? Zostaw Auto, program sam sprawdzi, czy to HTTP, czy SOCKS."],
    ["#fast + span", "Program sam dobiera liczbę testów naraz i czas pomiaru. Z wielkiej listy najpierw odsiewa proxy, które w ogóle nie odpowiadają, a dokładnie testuje tylko resztę."],
    ["#threads", "Ile proxy sprawdza naraz. Więcej to szybszy test, ale mocniej obciążone łącze."],
    ["#timeout", "Ile sekund czeka na odpowiedź proxy. Gdy się nie doczeka, uznaje je za martwe."],
    ["#seconds", "Jak długo mierzy prędkość jednego proxy. Dłużej to dokładniejszy wynik."],
    ["#max_mb", "Po tylu pobranych MB kończy pomiar, nawet gdy czas jeszcze nie minął."],
    ["#speed_slots", "Ile pomiarów prędkości idzie w tym samym czasie. Za dużo zaniża wyniki, bo dzielą Twoje łącze."],
    ["#min_kbs", "Wolniejsze proxy odpadają jako za wolne. 1000 KB/s to około 1 MB/s."],
    ["#api + span", "Sprawdza też, czy przez proxy da się zapytać mega o plik, a nie tylko go pobierać."],
    ["#baseline + span", "Najpierw mierzy Twoje zwykłe łącze, żeby było z czym porównać wyniki."],
    ["#ssl + span", "Połączenie z mega jest wtedy dodatkowo szyfrowane, ale część darmowych proxy tego nie obsługuje."],
    ["#alsoSlow + span", "Do kopiowania i zapisu dołącza także te, które działają, ale są za wolne."],
    ["#fmt", "W jakiej postaci skopiować albo zapisać adresy. ip:port pasuje prawie wszędzie, a „MegaBasterd” do programu o tej nazwie."],
  ];
  const tip = document.createElement('div');
  tip.id = 'qTip'; tip.setAttribute('role', 'tooltip'); tip.hidden = true;
  document.body.append(tip);
  let on = null, pinned = false;
  const hide = () => { if (on) on.removeAttribute('aria-describedby'); on = null; pinned = false; tip.hidden = true; };
  function show(q, text) {
    if (on && on !== q) hide();
    on = q; tip.textContent = T(text); tip.hidden = false; q.setAttribute('aria-describedby', 'qTip');
    const r = q.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight;
    tip.style.left = Math.max(10, Math.min(innerWidth - w - 10, r.left + r.width / 2 - w / 2)) + 'px';
    tip.style.top = (r.bottom + 8 + h > innerHeight - 8 ? Math.max(8, r.top - h - 8) : r.bottom + 8) + 'px';
  }
  for (const [sel, text] of document.getElementById('speed_slots') ? TESTER : PANEL) {
    let e = document.querySelector(sel);
    if (!e) { console.error('brak pola do wyjaśnienia: ' + sel); continue; }
    if (/^(INPUT|SELECT)$/.test(e.tagName)) { const l = e.closest('label'); e = l.querySelector('b') || l.querySelector('span'); }
    const q = document.createElement('button'), box = document.createElement('q-h');
    q.type = 'button'; q.className = 'q'; q.textContent = '?'; q.dataset.ta = ''; q.setAttribute('aria-label', 'Wyjaśnienie');
    e.replaceWith(box); box.append(e, q);
    q.addEventListener('mouseenter', () => { if (!pinned) show(q, text); });
    q.addEventListener('mouseleave', () => { if (!pinned && document.activeElement !== q) hide(); });
    q.addEventListener('focus', () => { if (q.matches(':focus-visible')) show(q, text); });
    q.addEventListener('blur', hide);
    q.addEventListener('click', (ev) => { ev.preventDefault(); ev.stopPropagation(); if (on === q && pinned) return hide(); show(q, text); pinned = true; });
  }
  document.addEventListener('click', hide);
  document.addEventListener('keydown', (ev) => { if (ev.key === 'Escape') hide(); });
  document.addEventListener('scroll', hide, true);
})();
