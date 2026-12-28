<p align="center"><img src="docs/img/icon.png" width="96" alt=""></p>
<h1 align="center">MegaBypass</h1>
<p align="center">Wklejasz linki, program pobiera resztę: pliki i foldery z <b>mega.nz</b>, <b>filmy ze stron</b> i linki schowane za <b>skracaczami i pastami</b>.<br>Darmowy, otwarty, bez konta i bez reklam. Na Windows 10 i 11.</p>
<p align="center"><a href="README.md">English</a> · <b>Polski</b></p>
<p align="center">
  <a href="https://github.com/Yasaiek/MegaBypass/releases/latest/download/MegaBypass-Setup.exe"><b>⬇ Pobierz MegaBypass-Setup.exe</b></a> &nbsp;·&nbsp;
  <a href="https://yasaiek.github.io/MegaBypass/?lang=pl"><b>🌐 Strona z działającym demo</b></a> &nbsp;·&nbsp;
  <a href="https://github.com/Yasaiek/MegaBypass/issues/new?labels=strona&title=Nowa%20strona%3A%20">Zaproponuj stronę</a> &nbsp;·&nbsp;
  <a href="https://github.com/Yasaiek/MegaBypass/issues/new">Zgłoś błąd</a>
</p>
<p align="center"><img src="docs/img/home_pl.png" alt="MegaBypass" width="860"></p>

<p align="center"><img src="docs/img/pick_pl.png" alt="MegaBypass" width="860"></p>

## Obsługiwane strony

Sprawdzone **23 grudnia 2026**. Strony często się zmieniają, więc gdy któraś przestanie działać, zgłoś to.

| Strona | Stan | Uwagi |
| --- | --- | --- |
| **Mega** | ✅ działa | pliki i całe foldery, sprawdzane po pobraniu |
| **YouTube** | ✅ działa | filmy, shorts i playlisty; bez tych, które wymagają logowania |
| **CDA** | ✅ działa | bez Premium i DRM |
| **VK** | ✅ działa | filmy publiczne |
| **Vidara** | ✅ działa | wystarczy link |
| **Streamcash** | ✅ działa | wystarczy link |
| **Yourupload** | ✅ działa | wystarczy link |
| **Mp4upload** | ✅ działa | wystarczy link |
| **Vidmoly** | ✅ działa | wystarczy link |
| **Dtube** | ✅ działa | wystarczy link |
| **Strony 18+** | ✅ działa | wystarczy link; tylko dla dorosłych |
| **Lulustream** | 🟡 z rozszerzeniem | przeglądarka z rozszerzeniem musi być włączona |
| **Byse (Filemoon)**, **Dood** | 🟡 z rozszerzeniem | puść film i wyślij go rozszerzeniem |

Skracacze i pasty (linkvertise, work.ink, rentry, pastebin i inne) idą przez bypass.city. Jeśli poprosi o captchę, klikasz ją sam. Filmy z innych stron możesz wysłać rozszerzeniem, o ile nie mają DRM.

**Brakuje Twojej strony?** [Zaproponuj ją](https://github.com/Yasaiek/MegaBypass/issues/new?labels=strona&title=Nowa%20strona%3A%20) i podaj przykładowy link.

## Co potrafi

- **Własny silnik mega** – kilka połączeń na plik, wznawianie po ponownym uruchomieniu, ponawianie po błędach i sprawdzanie każdego gotowego pliku.
- **Jakość i format** – film nawet w 4K jako mp4, mkv, webm, mov albo avi, albo sam dźwięk: mp3, m4a, opus, ogg, flac, wav. Czego strona nie ma, program zamieni sam na Twoim komputerze i pokaże procent, ile czasu zostało i ile zajmie gotowy plik.
- **Zatrzymujesz każdy link osobno** – reszta pobiera się dalej, a wznowiony rusza od tego samego miejsca. Drugi przycisk zatrzymuje link i usuwa jego pliki.
- **Wybierasz pliki przed pobraniem** – widzisz zawartość folderu mega z miniaturami i długością filmów, sortujesz ją i zaznaczasz, co chcesz.
- **Widać, ile zostało** – przy każdym linku jest, ile zdjęć, filmów i innych plików już masz, a ile zostało. Liczbę plików pobieranych naraz dobiera program albo Ty.
- **Pliki ułożone po Twojemu** – cztery osobne opcje: folder na każdy link, zdjęcia i filmy osobno, nazwy 1, 2, 3…, usuwanie reszty. Albo żadna. Dla linków, które program złapie sam, może też pytać o nazwę folderu.
- **Lista pobranych** – otwierasz z niej linki jeszcze raz, u siebie albo przez proxy, i zmieniasz nazwy folderów. Możesz też wyłączyć zapamiętywanie.
- **Tryb „Seria”** – numeruje odcinki, zauważa braki, a nieudany odcinek trzyma swój numer, aż się go naprawi.
- **Tester proxy** – wbudowany, do SmartProxy (niżej). Radzi sobie z wielkimi listami, nawet 20 tysięcy proxy.
- **Strony przez proxy** – otwierasz dowolną stronę przez wybrane proxy. Proxy sprawdzone w SmartProxy trafiają tu same, jest też osobny tester, a przy każdym proxy widać, czy jest włączone, już użyte, czy nowe.
- **12 języków i 12 motywów.**

## Instalacja

1. Pobierz [**MegaBypass-Setup.exe**](https://github.com/Yasaiek/MegaBypass/releases/latest/download/MegaBypass-Setup.exe) i uruchom go.
2. Windows może ostrzec o nieznanym wydawcy, bo plik nie jest podpisany: *Więcej informacji* → *Uruchom mimo to*. Każde wydanie buduje z tego kodu GitHub Actions, a suma kontrolna jest obok, w `SHA256.txt`.
3. Gotowe. yt-dlp i ffmpeg są w środku, niczego nie trzeba doinstalowywać, uprawnienia administratora też nie są potrzebne. yt-dlp sam się odświeża, bo strony często się zmieniają.

Program sam się aktualizuje z wydań na GitHubie: pobiera nową wersję w tle, sprawdza jej sumę kontrolną i instaluje, gdy nic się nie pobiera, a okno jest schowane (albo gdy klikniesz *Zaktualizuj*). Możesz to wyłączyć w ustawieniach.

## Rozszerzenia do przeglądarki

Gdy nie da się skopiować linku, rozszerzenie złapie go ze strony i jednym kliknięciem wyśle do programu. Są w folderze `extensions` obok programu (*Jak to działa* → *Otwórz folder z rozszerzeniami*) i [tutaj](extensions).

- **Chrome, Edge, Brave, Opera** – `chrome://extensions` → *Tryb dewelopera* → *Załaduj rozpakowane* → folder `extensions/chrome-edge-brave-opera`.
- **Zen** – w `about:config` przełącz `xpinstall.signatures.required` na `false` (Zen przyjmie wtedy każdy niepodpisany dodatek, więc uważaj, co instalujesz), potem `about:addons` → kółko zębate → *Zainstaluj dodatek z pliku* → `extensions/firefox-zen/MegaBypass.xpi`.
- **Firefox** – `about:debugging` → *Ten Firefox* → *Tymczasowo wczytaj dodatek* → ten sam plik. Znika po zamknięciu Firefoksa.

Stronę skanuje tylko po kliknięciu ikony i tylko wtedy, gdy program jest włączony. Jeśli film ruszy później, czeka na niego do 10 minut na tej jednej karcie. Gdy nic się nie pojawi, puść film i kliknij ikonę jeszcze raz, a jeśli już leciał, odśwież stronę.

Rozszerzenie łączy się tylko z programem na Twoim komputerze (`127.0.0.1`). W menu programu widać, czy je wykrył i w której przeglądarce.

**Od wersji 1.5.0 rozszerzenie aktualizuje się samo**: w Chrome, Edge, Brave i Operze razem z programem (wczytaj folder z zainstalowanego programu), a w Zen w ciągu doby. Program i okienko rozszerzenia pokazują, jaką masz wersję i jaka powinna być. W Zen zaktualizujesz je od razu przez `about:addons` → kółko zębate → *Sprawdź dostępność aktualizacji*. Starsze odśwież ostatni raz ręcznie: strzałką na `chrome://extensions`, a w Zen wgraj `MegaBypass.xpi` jeszcze raz.

## SmartProxy – na własne ryzyko

Mega daje każdemu ograniczony darmowy transfer. Gdy się skończy, SmartProxy może pobierać dalej przez proxy. **Domyślnie jest wyłączone i najpierw musisz zaakceptować ryzyko:**

- łamie regulamin mega i może łamać zasady innych stron; strona może zablokować Twój adres IP, link albo konto,
- darmowe proxy należą do obcych ludzi, którzy widzą Twój adres IP i to, że łączysz się z mega,
- treść plików pozostaje zaszyfrowana, a każdy plik jest sprawdzany, więc podmieniony zostanie odrzucony.

Bez SmartProxy nic nie tracisz: program sam poczeka, aż limit minie, i pobierze resztę.

## Strony przez proxy

Zakładka *Strony* pod *Pobieraniem*. Wybierasz, czy brać te same proxy co przy pobieraniu, czy inne (`ip:port`, adres listy albo plik), klikasz *testuj proxy* i wybierasz jedno z działających. Zapisują się tylko tutaj, lista do pobierania się nie zmienia. Strona widzi jego adres i kraj zamiast Twojego. Prędkość nie ma znaczenia, a gdy proxy przestanie odpowiadać, program weźmie następne.

- To nie jest VPN: właściciel proxy widzi Twój adres IP i nazwy stron, które otwierasz. Nie loguj się przez darmowe proxy i nie podawaj haseł ani danych karty.
- Strony otwierają się w trybie prywatnym i nigdy nie idą zwykłym połączeniem, gdy proxy padnie.
- Po każdej zmianie proxy strona dostaje nową tożsamość: czystą przeglądarkę, strefę czasu z kraju proxy, język angielski oraz inny obraz, dźwięk i kartę graficzną. To bardzo utrudnia rozpoznanie Cię, ale go nie wyklucza (zostają na przykład czcionki). Po zalogowaniu na to samo konto strona i tak wie, że to Ty.
- Rodzaju łącza nie da się podrobić, więc program go tylko rozpoznaje i najpierw bierze proxy z domowych łączy. Strefę i rodzaj łącza podaje ip-api.com, pytany przez samo proxy.
- Plików, które strona wysyła bez szyfrowania, program przez proxy nie pobiera, bo ktoś mógłby je podmienić.

## Zasady

- Pobieraj tylko to, do czego masz prawo. Za pobrane pliki odpowiadasz Ty.
- Program nie rozwiązuje captchy, nie łamie zabezpieczeń DRM i nie udaje człowieka.
- Nie ma konta, reklam ani śledzenia. Liczniki w zakładce *Pobrane* to same liczby i nigdzie nie są wysyłane. Linki, kolejka i ustawienia zostają w `%LOCALAPPDATA%\Sowka\MegaBypassSowka`.
- Program nie jest powiązany z mega ani z żadną ze stron, z których pobiera. Dostajesz go bez gwarancji.

## Licencja

[GNU GPL 3](LICENSE). Silnik mega jest wzorowany na [MegaBasterd](https://github.com/tonikelope/megabasterd) autorstwa tonikelope (GPL-3.0). Filmy pobiera [yt-dlp](https://github.com/yt-dlp/yt-dlp).
