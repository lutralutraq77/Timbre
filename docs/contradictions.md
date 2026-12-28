# Where spec, screens, code and brief disagree

Checked on 28 December 2026 by a separate agent that had only the files. Paths without a folder are in `rust/`.

## Decided by the user

On 28 December 2026 the user said yes to all nine recommendations, and to live streams first. All are built.

1. **Live streams.** Brief, must-have 3: "Songs and live streams from YouTube Music can be searched and played". Code (`core/src/load.rs`): "Live streams can't be played yet." Decided: build them, before the others.
2. **Shuffle can't be switched off with the phone upright.** "Shuffle" on an album or artist switches it on. The only button that switches it off is in the wide layout. Today's app has this too. Recommended: a shuffle and a repeat button in Now Playing.
3. **Files shows only the first folder upright.** The list of folders is only in the wide layout. Today's app has this too. Recommended: show the folders above the files.
4. **"Add Folder…" on Files opens a window for files, not folders.** The same in today's app. Recommended: let it choose a folder.
5. **"Files stay where they are."** on Files, but rule 4 says "Imported music is copied into the app". The same in today's app. Recommended: "Music is copied into Timbre. Your files stay as they are."
6. **Why a song doesn't play is not said.** The message is "This track could not play. Try Retry, or choose another song.", as in today's app, but no button is called Retry. Recommended: name the reason, and the button "Reload song".
7. **"Load Cover from File" on an audiobook always says there is none.** Importing already looks for the cover in the file, so the button can't find more. Recommended: remove it.
8. **"Save a Copy of the Library…"** is in the menu of today's app 1.0.2, not in the Rust app. Recommended: add it.
9. **"Press Enter to open the link" stays there after the link was opened.** The same in today's app. Recommended: hide it then.

On a phone, question 3 shows one folder, "audio": whatever is imported is copied into that one. More appear only in a library that has files elsewhere.

## Repaired, because the code did less than today's app and the brief says "as now"

- Messages of the player got lost, because the lock screen and Last.fm took them first.
- A finished audiobook showed as not started after a restart.
- A pasted link never showed its song. YouTube links and shared text can now also be opened with Timbre.
- Autoplay without a connection stayed on "Loading…" for ever. It gives up after three tries and says why.
- Not said at all: a library that can't be saved, a chosen sound output that is gone, no sound output, recommendations or a list of songs that failed to load.
- Searching waited for the suggestions first.
- Play did nothing with only audiobooks in the library.
- Songs that are only online were counted as saved on the device, and hid the real files on Files.
- Track Information showed 44100 Hz and two channels for every song.
- Pictures were allowed from any address. Now from YouTube's four hosts only.
- A folder with more than 2000 files was imported whole.
- Cancel did nothing while a song was being fetched for saving.
- A song that couldn't be deleted was taken out of the queue anyway.
- One strange detail, such as a track number "3/12", hid the whole song when a library was opened. It is now shown, and the log names what was strange.

## Corrected in the spec

- Rule 7: a song is put in the cache once all of it has arrived, not once it was heard to its end.
- Rule 11: the position counts, so skipping ahead counts too. As in today's app.
- Rule 12: the end of a chapter is remembered.
- Added: links and shared text (O4), using a library file by opening it (O1), the notification that goes after ten minutes of pause, the screen "Timbre could not start".

## Looked at and left

- Songs that Android looks after (`content://`), from the time before today's interface, don't play. Today's app only made such entries out of a library of N-Zik. The first version with the present key began with an empty library.
- A damaged file in the offline cache would not be fetched again until the cache is cleared. Files are only put there when complete, so this wasn't seen.
