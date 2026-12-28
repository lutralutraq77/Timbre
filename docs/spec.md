# Spec of Timbre in Rust, the Android app

What the app has and does, one line each. Written from the approved screens (`rust/ui`) and the code on 28 December 2026. What is asked for but not built is marked **open**. Checked against the screens and the code the same day: [contradictions.md](contradictions.md) has what is still to be decided.

**Contract:** the data has one typed description, in Rust: `rust/library/src/lib.rs` (songs, playlists, choices, what is saved), `online.rs` (artists, albums, search results) and `queue.rs`. The made-up music of the screens (`rust/ui/src/data/sample.rs`) and the core use the same types. What passes between screens and core is in `rust/ui/src/data/core.rs`. This stands in for the workflow's `src/contract/`.

## 1. Frame

| ID | What | Does |
| --- | --- | --- |
| F1 | Brand | Logo and "Timbre", on the music tabs, Books and Files |
| F2 | Back | On every other page except Search. Goes to the page before, or to the page's parent if there is none |
| F3 | Title | Name of the page: Artist, Album, Audiobook, Track Information, Preferences, or the playlist's name |
| F4 | Search button | Opens Search and puts the cursor in the field |
| F5 | Main menu | Import Music Files…, Import Folder…, Import Audiobooks…, Export Library…, Save a Copy of the Library… (O3), Preferences, Quit Timbre. Import Folder makes audiobooks when pressed on Books |
| F6 | Music tabs | Home, Downloads, Playlists, Artists. An artist's page counts as Artists, an album or playlist as Playlists |
| F7 | Bottom tabs, upright | Music (the music tab used last), Books, Files, Search |
| F8 | Sidebar, wide | Music, Artists, Audiobooks, Local files, New playlist, and every playlist with its number of songs. The main menu is here |
| F9 | Job lines | Import, export and each download, with what it is doing. Export and downloads have Cancel |
| F10 | Message | A text over the page that goes away by itself, after 2 to 8 seconds depending on its length. If a song can't play it says why, and names "Reload song" if that can help |
| F11 | Phone's Back | Closes the song menu, then Now Playing and dialogs, then goes to Home. From Home, Downloads and Playlists it leaves the app, and music goes on |

## 2. Music

| ID | What | Does |
| --- | --- | --- |
| M1 | Home: greeting, Refresh | Morning until 12, afternoon until 18, then evening. Refresh asks for new recommendations |
| M2 | Home: moods | All, Chill, Focus, Workout, Jazz, Indie, Electronic. Loads recommendations for it |
| M3 | Home: Quick Picks, Play All | Six songs, from the queue, favourites, most played and recommendations. A tap plays them from there. "+" adds to the queue |
| M4 | Home: recommendations | "Made for Your Next Listen" or "… Picks", with "Because you listened to …". Twelve shown, thirty played |
| M5 | Home: Listen Again | Songs in the library that were played, most played first |
| M6 | Home: Albums, Artists | Twelve and ten, with See All |
| M7 | Home: states | Loading, "Recommendations are unavailable right now." with Try Again, and "Start Your Library" with Import Music… when there are no songs or favourites |
| M8 | Song card | Picture and title play, plus queue buttons and a heart |
| M9 | Downloads | Every song on the device with album, format and length, 400 at a time. Empty: Import Music… and Search Online |
| M10 | Playlists | New Playlist…, Favourites first, then the user's own. Albums below, sorted by Recent, Title or Artist, each with Play |
| M11 | Playlist page | Play, Delete Playlist… (not for Favourites), the songs. Empty states for both kinds |
| M12 | Artists | A photo, songs and albums counted. Missing photos are looked up when the app opens, five at a time and those in view first, and kept. They are found through a song of the artist, not only by the name. Until then, and without a photo, a person icon. Only an artist you just have files of is not looked up and gets a song's picture. "Queen • 2.1B views • 14M likes", as today's app saved the artist of songs from autoplay, counts as Queen. Empty: Search Music |
| M13 | Artist page | Play, Shuffle, In Your Library, Popular (five, See All), Albums, Singles & EPs, Similar Artists, About (More, Less). Loading and error with Retry. An artist of files only is not looked up |
| M14 | Own album | Artist, year, tracks and format, Play, Shuffle, the tracks |
| M15 | Online album | The same from YouTube Music, with loading and error with Retry |
| M16 | Track Information | Plays, length, format, size, path, album, artist, bitrate, channels |
| M17 | Song row menu | Move up, Move down, Favourite, Play next, Enqueue, Add to playlist…, Track information, Save original… or Download to library, Save as Opus 128, Save as MP3 320, Remove from playlist. Moving and removing only in the user's own playlists |
| M18 | Held song menu | After half a second: Delete download… (downloads only), Play now, Favourite, Play next, Enqueue, Add to playlist…, Download (online songs only) |

## 3. Search

| ID | What | Does |
| --- | --- | --- |
| S1 | Field, Clear | Suggestions after 0.12 s, results from the second letter on. Enter searches at once and remembers the words |
| S2 | Empty field | Recent searches (six of up to twenty, each removable, Clear) and ten genres |
| S3 | Kinds | All, Songs, Artists, Albums, Playlists. Only kinds with results are shown |
| S4 | Results | Top Result with Play, then four songs, six artists, six albums and playlists, each with See All. The user's own come first. Matching words are marked |
| S5 | A link | "Press Enter to open the link" until it is opened, then the song it leads to |
| S6 | States | "Keep typing", "Searching…", an error with Retry, "No Results" |

## 4. Books and files

| ID | What | Does |
| --- | --- | --- |
| B1 | Audiobooks | Continue Listening with Resume or Start, then every book with its progress. Empty: Import Audiobooks… |
| B2 | Audiobook | Start listening, Resume or Play again, and the chapters. A tap plays a chapter |
| B4 | Files | Folders, files with format and size. A tap plays. Upright the folders are above the files |
| B5 | Add Folder… | Lets the user choose a folder and imports its music. Empty: "No Folders" |

## 5. Playing

| ID | What | Does |
| --- | --- | --- |
| P1 | Player bar | Picture and title open Now Playing. Heart, sleep timer, Previous, Play or Pause, Next, position. Wide: also shuffle, repeat, times, download, volume and queue |
| P2 | Play with nothing in the queue | Plays the first song of the library |
| P3 | Previous | To the start after 3 s, otherwise the song before |
| P4 | Now Playing | Reload song, position, times, Previous, Play, Next, sleep timer, Download song (online songs), queue, File Details |
| P5 | Queue | A tap plays, × removes. The song that plays can't be removed. Held: M18 |
| P6 | Sleep timer | Off, 15, 30, 45 minutes, 1 hour, end of this song or chapter, Custom (1 to 600 minutes) |
| P7 | Shuffle, repeat, autoplay | Repeat goes off, all, one. Shuffle and repeat have buttons in Now Playing, and in the player bar on a wide screen. Autoplay is in Preferences |
| P8 | Lock screen and notification | Title, artist or YouTube's line with views and likes, cover, position, Previous, Play or Pause, Next. Goes away after ten minutes of pause |

## 6. Dialogs

| ID | What | Does |
| --- | --- | --- |
| D1 | Add to Playlist | The user's playlists, New Playlist…, Cancel. A song is in a playlist once |
| D2 | New playlist | A name of 1 to 100 letters. Opens the new playlist |
| D3 | Delete Playlist? | Deletes the list, keeps the songs |
| D4 | Delete download? | Deletes the file and its entries in library, playlists and queue |
| D5 | Export Library | Everything or chosen albums and books, as Original, MP3 320 or Opus 128, into one ZIP. Shows how much is chosen |
| D6 | Connect Last.fm | API key and shared secret, then a yes in the browser |

## 7. Preferences

| ID | What | Does |
| --- | --- | --- |
| R1 | Style | Dark or Paper |
| R2 | Custom CSS | Apply and Reset |
| R3 | Autoplay | Adds similar music when the queue ends |
| R4 | Sound Output | System default or a device. Refresh |
| R5 | Last.fm | Connect, Finish connecting, Disconnect, and any error |
| R6 | Offline Cache | How much is held, Clear, a limit from 128 to 4096 MB |
| R7 | Saved Songs | Space and number, Refresh |
| R8 | Search History | Number, Clear |
| R9 | Automatic Updates | The version. Check for Updates opens the page with releases |

## 8. Outside the screens

| ID | What | Does |
| --- | --- | --- |
| O1 | Open library copy | Long press on the icon, or opening the file with Timbre. Asks, then replaces this app's lists and settings with those in the file |
| O2 | (gone) | "Share what happened", the log for the tests, was taken out on 28 December 2026 |
| O3 | Save a Copy of the Library… | In the main menu: a ZIP file with the songs, playlists and choices, without the music. It can be opened with "Open library copy" |
| O4 | Links and shared text | A YouTube link opened with Timbre, or text shared to it, is searched for |
| O5 | Start fails | "Timbre could not start." and why |

## Shared rules

**Data**

1. The library stays in today's files, in the app's own folder. What the app doesn't know in them it keeps.
2. Before it writes to today's library for the first time, it puts a copy into `files/desktop/before-rust`.
3. Changes are saved without asking: queue, choices, positions, plays, favourites, playlists, searches, style, CSS and limits. A file is never half written.
4. Imported music is copied into the app. The original is not changed or deleted.
5. Only files that Timbre downloaded itself can be deleted, and only after a question.
6. A song's identity is its number in the library, or its YouTube id. The same song online and downloaded counts as owned.

**Playing**

7. A song is looked for in downloads, then in the offline cache, then online. A song is put in the cache once all of it has arrived.
8. The next song is made ready ahead, so that it starts without a wait.
9. A song that breaks off is asked for again where it stopped. Songs that YouTube refuses are not.
10. A song that came by itself and doesn't play is skipped, at most three in a row. One that the user chose stops with a message.
11. A play counts once the position passes half the song or 30 seconds, whichever is less.
12. A book's chapter goes on where it stopped. A chapter heard to its end counts as finished, and starts afresh when played again.
13. When the queue runs out with autoplay on, similar songs follow. Without a connection, music on the device does.
14. Another app that takes the sound pauses Timbre. So does unplugging headphones.
15. Live streams from YouTube Music play. They have no length and nowhere to jump to: Previous goes to the song before, and after a pause of more than half a minute they go on with what is on the air by then. They can't be downloaded or saved.

**Access**

16. One user, no account of Timbre's own. The only sign-in is Last.fm, whose key and secret are encrypted with a key that never leaves the phone.
17. The app talks to YouTube, YouTube Music and their picture hosts, and to Last.fm once connected. Nothing else learns what is played.
18. The screens can only load Timbre's own files and pictures from those hosts.
19. Test versions have their own name, place and key. Only the release has Timbre's.

**Limits**

20. Import: mp3, m4a, m4b, mp4, flac, ogg, opus, wav, aac and webm, at most 2000 files at once, covers up to 4 MB.
21. A search has at most 300 letters. Two downloads run at once, and one export.
22. No more memory or space than today's app, measured on the user's phone.

**Errors**

23. Every failure of something the user asked for is said in a sentence, on the page with Retry where the page is missing something, otherwise as a message (F10).

## Features in building order

Each is finished when its checks pass, in the emulator and on the user's phone.

1. Own music plays: library opened (O1, rules 1 to 3), M9, P1 to P5, P8
2. YouTube: search, play, artists and albums (S1 to S6, M13, M15), rules 7 to 10 and 15
3. Queue, shuffle, repeat, autoplay, sleep timer, recommendations (P6, P7, M1 to M8)
4. Favourites, playlists, row menus (M10, M11, M17, M18, D1 to D3)
5. Audiobooks and files (B1 to B5)
6. Import (F5), downloads and the offline cache (D4, R6)
7. Export (D5) and saving one song (M17)
8. Last.fm (D6, R5), sound output (R4), other preferences
9. The release: installs over today's app and keeps its library, with the name Timbre and version 1.0.0

## The Linux app

It does what today's Linux app does, with the same words and the same screens as above, laid out for a computer. Where nothing is said here, today's app is the reference. Only this is different on a computer:

- L1. The window opens at 1320 × 860 and is never smaller than 480 × 520. Closing it leaves the music on; the tray icon or starting Timbre again brings it back. Ctrl+Q and Quit Timbre end it.
- L2. The first start copies today's library, settings, Last.fm and Discord into the app's own folder. The old ones are only read. If it fails it says so, and tries again at the next start while the new library is empty.
- L3. Imported files are not copied. A song whose file is gone is reported, never removed by itself.
- L4. A file is only replaced by a finished one that was read back, and never without the user having chosen that name. What is half written goes away when Timbre ends.
- L5. A folder of music can hold a folder of audiobooks: the nearest one counts.
- L6. Long work runs one at a time, shows how far it is, and can be cancelled.
- L7. The desktop's media panel plays, pauses, goes on and back, jumps, and changes shuffle, repeat and volume. Whatever is pressed is heard within about a tenth of a second.
- L8. An update is fetched from the release marked latest, checked against its sum, and put in place on Quit.
- L9. Without FFmpeg, only what needs it says so. Without WebKitGTK the app says what to install.
