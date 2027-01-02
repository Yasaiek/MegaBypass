# Changelog

## 2.6.1
- ⚡ **No more Christmas decorations.** The fairy lights, the snow and the two Christmas themes are gone, on the website too. If you used one of those themes, the normal MegaBypass theme comes back.

## 2.6.0
- ✨ **Every link has its own stop button.** Stop one link while the others keep downloading, and resume it later from the same place. It also remembers this after a restart.
- ✨ **Stop and delete files.** The bin button next to a link stops it and deletes everything it downloaded. The program asks first, and other files in the folder stay.
- 🔧 **Videos from websites show progress on their own link again.** The percentage and the bar were shown separately, below the list.

## 2.5.0
- ✨ **You choose what to download from a mega folder.** Before the download starts you see the folder with thumbnails, video length and file size, and tick what you want. Hold Shift to tick a whole range.
- ✨ **Videos, photos and other files are shown as separate folders.** You can sort them by length, size, date or name.
- ✨ **You can always choose files, also for links you paste.** Turn on “Choose files before downloading” in Settings, under file sorting. Without it the choice appears together with the question about the folder name.
- ✨ **You decide how much fits on the screen.** A slider changes the thumbnail size, and a button in the corner makes the window fill the whole program. The program remembers both.

## 2.4.0
- ✨ **You can collapse links.** Click the arrow on a link and only its name, progress bar and what is left stay visible. Each link collapses separately.
- ✨ **You can hide finished links.** Finished links now sit under one bar, and one click hides or shows them all. Failed ones always stay visible. The program remembers it after a restart.

## 2.3.1
- 🔧 **“Update now” always installs the newest version.** If an older update was already downloaded and waiting, the program installed that one, even when a newer version was out. Now it checks again first.

## 2.3.0
- ✨ **New download screen.** You paste links, click Start and see your links, with nothing else in the way. Each link has its own card, and the files being downloaded are shown inside it.
- ✨ **Counters for every link.** You see how many photos, videos and other files are done and how many are left, plus the size, speed and remaining time. The bar at the bottom shows the same for everything together.
- ✨ **You choose how many files download at once.** On Auto the program measures the speed and picks the number itself. You can also set it by hand, separately for mega and for videos from sites.
- ✨ **All options are now in Settings.** Folders, video format, file sorting and the rest are in sections that expand, and you can see what is selected without opening them.
- ✨ **All-time totals.** The “Downloaded” tab shows how many files, photos, videos and GB you have downloaded since this version. Only the numbers are saved, only on your computer.
- 🔧 **The window reaches the bottom again.** The Christmas lights took up a strip at the bottom edge.
- 🔧 **Two tabs no longer share a name.** In most languages both “Download” and “Downloaded” were called “Downloads”.

## 2.2.0
- ✨ **The program asks for a folder name.** When it catches a mega link on a site, from the extension or from the clipboard, it shows a window and starts only after you answer. You can enter a name, download without one or skip the link. Several links at once can share one name with a single click. Turn it on under the mega file sorting options: “Ask for a folder name”.
- ✨ **New “Downloaded” tab.** It lists downloaded links and their folders. You can open a link in your browser or in the program through a proxy, and rename its folder.
- ✨ **A name instead of a number, also after downloading.** When the program catches a mega link it has already saved to folder 1, 2 or 3, it does not download it again but asks for a new name for that folder.
- ✨ **The program can forget downloaded links.** Turning this option on in the “Downloaded” tab deletes the current history right away, and new links stay on the list only until the program closes.

## 2.1.9
- ✨ **New identity after every proxy change.** In the “Websites” tab the site gets a completely new browser: no cookies, the time zone of the proxy's country, English language, and different graphics, sound and graphics card details. You can turn this off in the same tab.
- ✨ **See which proxies are home connections.** The program recognises home, mobile and data center connections and takes the home ones first. It asks ip-api.com through the proxy itself, so the service doesn't see your address.
- 🔧 **The old page can no longer send anything through the new proxy.** Right after a change it could still connect for a moment from the new address with the old cookies.

## 2.1.8
- ⚡ **Much smaller updates.** The program now downloads only itself, a few MB instead of over a hundred. The video tools are downloaded only when they have changed. This works from the next version on: this one is still downloaded by the old program.
- ⚡ **The big file uses several connections at once.** GitHub can be very slow with a fresh release. When one connection crawls or drops, the others take over the rest.

## 2.1.7
- ✨ **Two separate proxy tests.** SmartProxy now has “For downloads” and “For websites”. Each test has its own link, results, save to file and a button that puts the working proxies where they belong. One button can also run both at once.
- ✨ **Check the website you choose.** Enter an address and the program opens it through every proxy, then shows whether it loads, asks for a bot check or fails, and with which error.
- ⚡ **Clean browser after a proxy change.** The site opens afresh, without cookies or saved data from the previous proxy, so you have to log in again. You can turn this off in the “Websites” tab.

## 2.1.6
- ✨ **Download summary.** When everything is finished, you see how many files, photos and videos there were, how long it took, which sites they came from and what could not be downloaded. The program doesn't pop up because of it: the summary waits until you open the window.
- ⚡ **Updates wait for the summary.** The program won't update until you close it. The numbers also survive a restart.

## 2.1.5
- 🔧 **Video previews are no longer black.** The preview used the first frame, and many videos start with a black screen. Now it looks for the first bright one.
- ⚡ **The preview moves along with the download.** It used to stay on one picture the whole time. Now every dozen seconds or so it shows a later part of the video.

## 2.1.4
- 🔧 **The proxy test always finishes.** With a huge list it could stop at the last few and run forever, because some proxies drip their answer one byte at a time. Now each one has a time limit for the whole conversation.
- ⚡ **New proxies replace the old ones.** After the test, working proxies take the place of the previous ones, in downloads and in “Websites”. If none work, the old ones stay.
- ⚡ **The button works during the test too.** No need to wait for the end: it replaces the lists with what has been found so far.
- 🔧 **No repeats in the results.** The same proxy showed up twice when lists had it once with a type and once without.

## 2.1.3
- ✨ **Checked proxies go to both places right away.** The SmartProxy tester adds every working proxy to downloads and to “Websites” while the test is still running. Ones too slow for downloading also go to websites, as long as they open pages.
- ⚡ **Huge proxy lists are checked much faster.** Hundreds at a time are first sifted for ones that don't respond at all, and only the rest is tested in detail. A list of 20,000 proxies now takes minutes instead of hours.
- ✨ **Expandable proxy list.** SmartProxy showed only a few entries. Now you can expand the whole list, both the pasted and the checked one.
- ✨ **The same link is not downloaded twice.** A repeat is recognised even when the link is written differently or hidden behind another page, and is cancelled right away.
- ⚡ **Safer updates.** Downloads stop before the installation, save their progress and afterwards continue by themselves from the same place. Proxies checked before the update are saved too and ready to use right after it.
- 🔧 **Paused stays paused.** Downloads you had paused by hand used to start by themselves after an update.

## 2.1.2
- 🔧 **No more white window at startup.** Until the panel loaded, the whole window was glowing white. Now it is dark from the start.
- ⚡ **Darker in “Websites” too.** A page no longer starts with a white background, and sites that have a dark version show it right away.

## 2.1.1
- 🔧 **The queue shows the newest on top.** New links used to land at the very bottom under the old ones, for example with series. Now what is running and what was added last is on top, and finished links are below, newest first.
- ✨ **The same proxies for websites as for downloading, or different ones.** You choose. The website tester checks them its own way and saves the working ones only on its list, and the download tester on its own.
- ✨ **List from a file.** The proxy list for websites can also be loaded from a file.

## 2.1.0
- ✨ **Websites through a proxy.** A new “Websites” tab under “Download”: type an address or click a tile and the site opens through the proxy you picked and sees its country instead of yours. The star adds a site to your tiles.
- ✨ **A separate list and tester for websites.** Independent of SmartProxy. Speed does not matter, and every proxy is marked as in use, already used, new or not working. When one stops responding, the program takes the next.
- 🔧 **SmartProxy no longer gets stuck on the mega quota.** The program used to rule out good proxies, for example when mega refused to give a file's address or that address had expired, and then waited for hours. Now it keeps trying, returns to a proxy after a moment and does not overload a single one with too many connections.
- ⚡ **Finds working proxies by itself.** If the whole list fails while you are over the quota and adding proxies automatically is on, the program tests your list again and adds the ones that work.
- ✨ **List from the internet.** The proxy list box also accepts the address of a list from the internet.

## 2.0.6
- ✨ **Is the extension up to date?** The program compares the version running in your browser with the one that should be there, and shows both. If they differ, it says how to refresh the extension.
- ✨ **Version in the extension window.** Browser extension 1.7.0 shows its own version and the right one at the bottom. In Chrome, Edge and similar browsers one button refreshes it, in Zen and Firefox you get a short instruction.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 2.0.5
- ⚡ **The extension scans only when you click it.** Browser extension 1.6.0 no longer goes through every page you open. Click its icon and a small window shows the scan and what it found. If the video starts later, it keeps waiting for it on that one tab for 10 minutes.
- ✨ **No program, no scanning.** When MegaBypass is off, the extension scans nothing. Start the program and the scan in the open window begins by itself.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 2.0.4
- ⚡ **Clearer sorting preview.** Folders and files now have icons, colours show which link a file comes from, and next to a new name you see the old one.
- 🔧 The program now closes completely even if you close it right after starting it.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 2.0.3
- 🔧 **Update check without a limit.** GitHub allows only 60 of the old checks per hour for a whole internet connection, so "Could not check for updates" could appear. The program now asks in a way that has no such limit.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 2.0.2
- ✨ **The browser extension updates itself.** From extension 1.5.0 on, Chrome, Edge, Brave and Opera get it together with the program and Zen within a day. Refresh your current one by hand one last time.
- 🔧 **Readable extension tip.** In the "What's new" window the steps for refreshing the browser extension were squeezed into one word per line.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 2.0.1
- ✨ **See what's new before you update.** When a new version is out, a window shows its changelog, the download progress and the "Update now" button.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 2.0.0
- ⚡ **Rewritten from scratch in Rust.** It takes up less than half the disk space. Settings, the queue and unfinished downloads carry over by themselves.
- ✨ **Clearer file sorting.** Every option now says what it does, and next to it you see right away which folders and names you will get.
- ✨ **Question marks next to settings.** Hover or click one and the program explains what the option does.
- ✨ **New proxy tester window.** It looks like the rest of the program and works in every language.
- 🔧 **Dood through the extension.** The site now checks the browser, so play the video there and send it with the MegaBypass extension.
- 🔧 **Tidier disk.** After the update the program removes leftovers of the old version by itself.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.1.2
- ✨ **18+ sites.** The program now also downloads videos from adult sites. Paste the link as usual and pick the quality and format.
- ✨ **Why is it slow?** When a download crawls, its card says whether your internet or the site is to blame. To find out, the program downloads a few MB from a test server.
- ✨ **Update now.** A button in Settings → Updates checks, downloads and installs the new version at once, without waiting for the automatic update.
- ✨ **Christmas themes.** Two new themes, Christmas and Christmas tree, with fairy lights and snow. In December the decorations appear in every theme; you can turn them off in Settings.
- ⚡ **Smoother window.** Animations and progress bars take much less work, and file previews no longer freeze the window.
- 🔧 **Clearer errors.** When a video from another site fails, the program says why: removed, paid, private or a server problem.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.1.1
- ✨ **Conversion progress.** While a file is being converted, its card shows the percentage, the time left and how much space the finished file will take.
- ✨ **Size before you download.** Under the format and quality you see how much an hour of video or sound usually takes.
- ✨ **What's new.** After an update this window lists the changes. Open it any time from Settings → Updates.
- ✨ **Extension status.** The menu shows whether the program sees the browser extension, in which browser, and whether it needs refreshing.
- ⚡ **More explained.** "How it works" now covers converting videos, disk space and videos that need signing in.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.1.0
- ✨ **YouTube.** Videos, shorts and whole playlists.
- ✨ **Quality and format of videos.** Quality up to 4K, and mp4, mkv, webm, mov, avi, or only the sound as mp3, m4a, opus, ogg, flac or wav.
- ✨ **Conversion.** If the site does not offer the format you picked, the program converts the file itself.
- ⚡ **One video, many formats.** The same video can be added again in another format or quality.
- 🔧 **Start number in a series.** It now also works for videos from sites, not only for mega.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.0.3
- ✨ **Series: pick the first episode number.** Instead of a list of watched episodes, you say where to start counting. Leave it empty to continue after the last one in the folder.
- 🔧 **Smooth animals.** A change of speed no longer makes them jump, their feet stay on the ground and nothing is cut off at the edges.
- 🔧 **One animal at a time.** Short speed spikes or gaps between files no longer make it leave and run in again.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.0.2
- ✨ **You choose what gets deleted.** After a mega download: everything except photos and videos, or only the formats you pick (txt, url, zip, your own…). Such files are not downloaded at all, so they do not use up the transfer quota.
- 🔧 **Folder names in your language.** Photos and Videos, Fotos and Videos, Фото and Видео… Folders you already have stay as they are.
- ⚡ **New rabbit and cheetah.** Redrawn, and they run with proper legs.

Windows may warn about an unknown publisher, because the file is not code-signed. The checksum is in `SHA256.txt`.

## 1.0.1
- ✨ **The program updates itself.** A new version downloads in the background, its checksum is verified and it installs when nothing is downloading and the window is hidden, or when you click the button. It waits while a full-screen game is running. Can be turned off in the settings. Version 1.0.0 has no updater, so install this one by hand.
- ✨ **Speed animals.** Snail, turtle, rabbit, cheetah and finally a rocket: the faster the download, the faster it runs. Turning animations off in the settings stops it.
- ⚡ **Clearer SmartProxy warning.** You use it at your own risk: it breaks mega's terms and may break the rules of other sites.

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
