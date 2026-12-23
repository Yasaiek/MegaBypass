# Changelog

## 1.1.0
- YouTube: videos, shorts and whole playlists.
- For videos from sites you choose the quality (up to 4K) and the format: mp4, mkv, webm, mov, avi, or only the sound as mp3, m4a, opus, ogg, flac or wav. If the site does not offer that format, the program converts the file itself.
- The same video can be added again in another format or quality.
- Series: the start number now also works for videos from sites, not only for mega.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.0.3
- The speed animals now move smoothly. A change of speed no longer makes them jump to another frame, their feet stay on the ground, and nothing is cut off at the edges.
- Only one animal is on the track at a time, and short speed spikes or gaps between files no longer make it leave and run in again.
- Series: instead of a list of watched episodes, you simply say which episode to start counting from. Leave it empty to continue after the last one in the folder.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.0.2
- You choose what gets deleted after a mega download: everything except photos and videos, or only the formats you pick (txt, url, zip, your own…). Such files are not downloaded at all, so they do not use up the transfer quota.
- The photo and video folders are named in the language of the program (Photos and Videos, Fotos and Videos, Фото and Видео…). Folders you already have stay as they are.
- The rabbit and the cheetah are redrawn and run with proper legs.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.0.1
- The program updates itself: a new version downloads in the background, its checksum is verified and it installs when nothing is downloading and the window is hidden, or when you click the button. It waits while a full-screen game is running. Can be turned off in the settings. Version 1.0.0 has no updater, so install this one by hand.
- The download speed is now shown by an animal at the bottom of the menu: snail, turtle, rabbit, cheetah and finally a rocket. The faster the download, the faster it runs. Turning animations off in the settings stops it.
- The SmartProxy tab says more clearly that you use it at your own risk: it breaks mega's terms and may break the rules of other sites.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.0.0
- First public release.
- Own mega engine: several connections per file, resume, retries, every finished file is verified.
- Videos from CDA, VK, Vidara, Streamcash, Yourupload, Mp4upload, Vidmoly, Dood and Dtube; Lulustream and Byse with the browser extension.
- Extensions for Chrome, Edge, Brave, Opera, Zen and Firefox (folder `extensions` next to the program).
- Four separate sorting options, series mode with episode numbers, 12 languages, 12 themes.
- SmartProxy is off by default and used at your own risk: it breaks mega's terms of service.
- The installer contains everything: Python, yt-dlp and ffmpeg. yt-dlp keeps itself up to date.

Windows may warn about an unknown publisher, because the file is not code-signed. Every release is built from this source by GitHub Actions; the checksum is in `SHA256.txt`.
