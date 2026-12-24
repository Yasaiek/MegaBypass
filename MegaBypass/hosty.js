// MegaBypass by Yasaiek – strony z filmami, które aplikacja pobiera sama (wspólna lista: panel, aplikacja i rozszerzenie do Zen).
// Aplikacja czyta z tego pliku samą tablicę, więc między [ a ] musi zostać poprawny JSON.
// "re": co stoi zaraz po https://www. ; pierwszy nawias () łapie kod filmu.
// "play": true – strona oddaje film dopiero odtwarzaczowi w przeglądarce, więc sam link nie wystarczy (łapie go rozszerzenie).
// "own": true – tę stronę zna sam yt-dlp, więc dostaje zwykły link.
// "via": true – serwer wpuszcza tylko przeglądarkę, więc film pobiera Zen przez rozszerzenie, a aplikacja go składa.
// "quiet": true – nazwy strony nie pokazuję ani w programie, ani na stronie projektu (film trafia do „Inne”).
globalThis.MB_HOSTS = [
  {"key": "yt", "name": "YouTube", "own": true, "re": "(?:(?:m|music)\\.)?(?:youtube(?:-nocookie)?\\.com/(?:watch/?\\?(?:[^#\\s]*&)?v=|shorts/|live/|embed/(?!videoseries)|v/)|youtu\\.be/)([0-9a-z_-]{11})(?![0-9a-z_-])"},
  {"key": "film", "name": "Inne", "own": true, "quiet": true, "re": "(?:[a-z]{1,3}\\.)?pornhub\\.(?:com|org|net)/(?:view_video\\.php\\?(?:[^#\\s]*&)?viewkey=|embed/)([0-9a-z]{6,30})(?![0-9a-z])"},
  {"key": "film2", "name": "Inne", "own": true, "quiet": true, "re": "(?:[a-z]{2,3}\\.)?(?:xvideos2?\\.com|xvideos\\.es)/(?:video\\.?|embedframe/)([0-9a-z]{5,20})(?![0-9a-z])"},
  {"key": "film3", "name": "Inne", "own": true, "quiet": true, "re": "(?:video\\.)?xnxx3?\\.com/video-?([0-9a-z]+)(?=/)"},
  {"key": "film4", "name": "Inne", "own": true, "quiet": true, "re": "(?:[a-z]{2,3}\\.)?youporn\\.com/(?:watch|embed)/([0-9]{4,12})(?![0-9a-z])"},
  {"key": "film5", "name": "Inne", "own": true, "quiet": true, "re": "eporner\\.com/(?:hd-porn/|embed/|video-)([0-9a-z]{6,20})(?![0-9a-z])"},
  {"key": "film6", "name": "Inne", "own": true, "quiet": true, "re": "tnaflix\\.com/[^/?#\\s]+/[^/?#\\s]+/video([0-9]{3,12})(?![0-9a-z])"},
  {"key": "vidara", "name": "Vidara", "re": "(?:vidaraa?|vid[wv]ara|streamix|stmix)\\.[a-z]{2,6}/[ev]/([0-9a-z]{8,20})(?![0-9a-z])"},
  {"key": "lulu", "name": "Lulustream", "via": true, "re": "(?:lulu(?:stream|st|vdoo?|vido?)?|luplaylu)\\.[a-z]{2,6}/(?:[ed]/)?([0-9a-z]{12})(?![0-9a-z])"},
  {"key": "streamcash", "name": "Streamcash", "re": "streamcash\\.[a-z]{2,6}/(?:embed|watch)/([0-9a-z_-]{6,20})(?![0-9a-z_-])"},
  {"key": "byse", "name": "Byse", "play": true, "re": "(?:byse[a-z]*|filemoon)\\.[a-z]{2,6}/(?:e|d|download)/([0-9a-z]{8,20})(?![0-9a-z])"},
  {"key": "yourupload", "name": "Yourupload", "re": "yourupload\\.com/(?:watch|embed)/([0-9a-z]{8,20})(?![0-9a-z])"},
  {"key": "mp4upload", "name": "Mp4upload", "re": "mp4upload\\.com/(?:embed-)?([0-9a-z]{12})(?![0-9a-z])"},
  {"key": "vidmoly", "name": "Vidmoly", "re": "vidmoly\\.[a-z]{2,6}/(?:embed-|w/|v/|dl/)?([0-9a-z]{12})(?![0-9a-z])"},
  {"key": "dood", "name": "Dood", "re": "(?:d[o0]{2,6}d(?:s|stream|ster|cdn)?|ds2(?:play|video)|d-s|do7go|doply|all3do|vv?ide0|vidply|myvidplay|dsvplay|playmogo|my3cloud)\\.[a-z]{2,7}/[ed]/([0-9a-z]{10,40})(?![0-9a-z])"},
  {"key": "dtube", "name": "Dtube", "re": "(?:play\\.)?d\\.tube/(?:watch/|embed/|v/|\\?v=)([0-9a-z_-]{8,60})(?![0-9a-z_-])"}
];
