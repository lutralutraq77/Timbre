import React from 'react';
const DCLogic = React.Component;

export class Reference extends DCLogic {
  constructor(p) {
    super(p);
    this.state = {
      view: p.startView || 'music', albumId: null, q: '', searchOpen: false,
      playingId: null, playing: false, elapsed: 0, volume: 78,
      shuffle: false, repeat: 'off', fav: {},
      sort: 'Recent', w: 1280, toastMsg: '', toastOn: false,
      theme: null, cacheMb: 512, lastfmOn: false, trackId: null,
      trackWindow: 400, localPath: '/Users/you/Music',
      exportOpen: false, exportMode: 'all', exportFmt: 'Original', exportSel: {},
      pls: [
        { id: 1, name: 'Favourites', virtual: true, ids: [1, 14, 27] },
        { id: 2, name: 'Late shift', virtual: false, ids: [3, 8, 19, 22, 41] },
        { id: 3, name: 'Kitchen', virtual: false, ids: [5, 12, 33] }
      ], plId: 1, plPick: null
    };
    this.searchRef = React.createRef();
  }

  componentDidMount() {
    // Measure the shell, not the window: inside a scaled or late-sized host frame
    // window.innerWidth at mount time is not yet the width we are laid out at.
    // Measure the shell, not the window: inside a scaled or late-sized host frame
    // window.innerWidth at mount time is not the width we are laid out at.
    // Read clientWidth on every callback rather than trusting the observer's first
    // rect — that one can arrive at 0 before layout, and if the element never
    // resizes afterwards no further callback ever corrects it.
    const measure = (w) => { if (w > 0 && w !== this.state.w) this.setState({ w }); };
    const read = () => {
      const el = document.getElementById('shell');
      measure(el && el.clientWidth ? el.clientWidth : window.innerWidth);
    };
    const shell = document.getElementById('shell');
    if (shell && window.ResizeObserver) {
      this._ro = new ResizeObserver(read);
      this._ro.observe(shell);
    }
    window.addEventListener('resize', read);
    this._onResize = read;
    read();
    requestAnimationFrame(read);
    this._settle = setTimeout(read, 80);
    this._tick = setInterval(() => {
      if (!this.state.playing) return;
      const t = this.now();
      if (!t) return;
      if (this.state.sleepLeft > 0) {
        if (this.state.sleepLeft <= 1) { this.setState({ playing: false, sleepLeft: 0, sleepMins: 0 }); this.say('Sleep timer — paused'); return; }
        this.setState(s => ({ sleepLeft: s.sleepLeft - 1 }));
      }
      if (this.state.elapsed + 1 >= t.dur) {
        if (this.state.sleepChapter) { this.setState({ playing: false, sleepChapter: false }); this.say(t.bi != null ? 'End of chapter — paused' : 'End of song — paused'); return; }
        if (this.state.autoplayOn === false) { this.setState({ playing: false, elapsed: t.dur }); return; }
        this.next();
      } else this.setState(s => ({ elapsed: s.elapsed + 1 }));
    }, 1000);
    this._onKey = (e) => {
      const typing = e.target && /input|textarea/i.test(e.target.tagName || '');
      if (e.key === '/' && !typing) { e.preventDefault(); const n = this.searchRef.current; if (n) n.focus(); }
      else if (e.key === 'Escape') this.setState({ exportOpen: false, searchOpen: false, npOpen: false, queueOpen: false, settingsOpen: false, sortOpen: false, rowMenu: null });
      else if (e.key === ' ' && !typing) { e.preventDefault(); this.toggle(); }
      else if (typing) return;
      else if (e.key === 'ArrowRight') { e.preventDefault(); this.next(); }
      else if (e.key === 'ArrowLeft') { e.preventDefault(); this.prev(); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); this.setState(s => ({ volume: Math.min(100, s.volume + 5) })); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); this.setState(s => ({ volume: Math.max(0, s.volume - 5) })); }
      else if (e.key === 's' || e.key === 'S') this.setState(s => ({ shuffle: !s.shuffle }));
      else if (e.key === 'r' || e.key === 'R') this.cycleRepeat();
      else if (e.key === 'f' || e.key === 'F') { const t = this.now(); if (t) this.setState(s => ({ fav: { ...s.fav, [t.id]: !s.fav[t.id] } })); }
      else if (e.key === 'q' || e.key === 'Q') this.setState(s => ({ queueOpen: !s.queueOpen }));
      else if (e.key === 'n' || e.key === 'N') this.setState(s => ({ npOpen: !s.npOpen }));
    };
    document.addEventListener('keydown', this._onKey);
    this._onDocClick = (e) => {
      if (e.target && e.target.closest && e.target.closest('[data-menu]')) return;
      const s = this.state;
      if (s.sleepOpen || s.volOpen || s.queueOpen || s.settingsOpen || s.sortOpen || s.rowMenu != null)
        this.setState({ sleepOpen: false, volOpen: false, queueOpen: false, settingsOpen: false, sortOpen: false, rowMenu: null, sleepCustom: false });
    };
    document.addEventListener('click', this._onDocClick);
    if (this.props.autoplay !== false) this.play(this.D.tracks[0].id);
  }

  componentWillUnmount() {
    clearInterval(this._tick);
    clearTimeout(this._settle);
    if (this._ro) this._ro.disconnect();
    if (this._onResize) window.removeEventListener('resize', this._onResize);
    document.removeEventListener('keydown', this._onKey);
    document.removeEventListener('click', this._onDocClick);
  }

  /* ---------- data ---------- */
  get D() {
    if (this._D) return this._D;
    const defs = [
      ['Halide', 'Vaunt', 2019, 9, 'FLAC'], ['Slow Radio', 'Ansel Prieto', 2021, 11, 'FLAC'],
      ['North Gate Sessions', 'Ivy Coker', 2017, 8, 'MP3 320'], ['Marginalia', 'Terrace Hymn', 2023, 12, 'FLAC'],
      ['Blue Ledger', 'Nils Ottman', 2015, 10, 'ALAC'], ['Tape Weather', 'Kestrel Lane', 2020, 7, 'FLAC'],
      ['Under Sodium', 'Petra Vance', 2022, 9, 'OPUS'], ['Quiet Machines', 'The Fennel Club', 2018, 10, 'MP3 256'],
      ['Hollow Bell', 'Wren & Ash', 2024, 6, 'FLAC'], ['Second Weather', 'Odile Marsh', 2016, 11, 'FLAC'],
      ['Longwave', 'Cadence Fell', 2013, 9, 'MP3 320'], ['Nightbus', 'Sable Moor', 2025, 8, 'FLAC']
    ];
    const pool = ['Ferrous', 'Low Tide Signal', 'Cold Open', 'Paper Anchor', 'Sodium Lamp', 'Half Measure',
      'Winter Ferry', 'The Long Corridor', 'Static Garden', 'Nine Volt', 'Brittle Star', 'Grey Market',
      'Sleeper Service', 'Nettle', 'Third Rail', 'Undertow', 'Blue Hour', 'Coastline Drift',
      'Every Other Sunday', 'Salt Flats', 'Reception', 'Northbound', 'Ash Wednesday', 'Quiet Machines'];
    let id = 0; const tracks = [];
    const albums = defs.map((d, ai) => {
      const [title, artist, year, n, fmt] = d;
      const list = [];
      for (let i = 0; i < n; i++) {
        const dur = 148 + ((ai * 37 + i * 53) % 172);
        const t = { id: ++id, n: i + 1, title: pool[(ai * 3 + i) % pool.length], artist, album: title, dur, fmt, ai, plays: (ai * 17 + i * 29) % 94 };
        list.push(t); tracks.push(t);
      }
      return { id: ai, title, artist, year, fmt, n, tracks: list, addedDays: (ai * 11 + 2) % 96};
    });
    const bios = {
      'Vaunt': 'A four-piece from the north coast who record onto tape in a converted lifeboat station. Halide was cut live over nine days and mixed by the band themselves.',
      'Ansel Prieto': 'Guitarist and field recordist. His records are built from long single takes with the room left in — traffic, rain on the window, the chair creaking.',
      'Ivy Coker': 'Songwriter working in a small register: one voice, one instrument, no chorus repeated twice. The North Gate Sessions were recorded in an afternoon.',
      'Terrace Hymn': 'A studio project rather than a band — a rotating cast of players assembled around organ drones and close-mic\'d percussion.',
      'Nils Ottman': 'Pianist and arranger. Blue Ledger is his most spacious record, written after a year spent transcribing other people\'s demos.',
      'Kestrel Lane': 'Two siblings and a drum machine. Tape Weather is deliberately lo-fi: everything bounced through a broken four-track before mixdown.',
      'Petra Vance': 'Producer whose work sits between club music and something quieter. Under Sodium was written on night buses and finished at home before dawn.',
      'The Fennel Club': 'A loose collective of session players who release one record every few years, always in the same sleeve design.',
      'Wren & Ash': 'A duo of voice and cello. Hollow Bell is six songs long by design — they stop when the idea does.',
      'Odile Marsh': 'Composer for small ensembles. Second Weather was scored for strings and reel-to-reel and performed once before it was recorded.',
      'Cadence Fell': 'A short-lived band with one record and a reputation built on live tapes traded between listeners.',
      'Sable Moor': 'Nocturnal, patient electronic music. Nightbus is her first release since moving out of the city.'
    };
    const artists = albums.map((a, i) => ({
      id: i, name: a.artist, 
      bio: bios[a.artist] || '', albums: [a], tracks: a.tracks,
      plays: 4200 - i * 313, since: a.year
    }));
    const bookDefs = [
      ['The Salt Road', 'Marianne Cleve', 'Tom Ferris', 14, 32, 'A trader walks the old salt route from the coast to the interior, and finds the road has been keeping records of its own.'],
      ['The Cartographer’s Wife', 'Ines Bardem', 'Lucy Ng', 18, 61, 'Two surveyors, one disputed border, and a marriage measured in the distance between their maps.'],
      ['Every Quiet Thing', 'Rosa Whit', 'Rosa Whit', 11, 85, 'Essays on silence, written over a winter spent recording an empty house.'],
      ['Cold Harbour', 'J. R. Malin', 'Sam Doyle', 16, 12, 'A wreck comes up in the estuary sixty years late, with the wrong cargo aboard.'],
      ['Nightwatch on the Fens', 'Peter Oduya', 'Ade Kane', 12, 0, 'Twelve nights on a flood watch, and the slow discovery that the water is not the problem.'],
      ['A Short History of Rope', 'Helen Vance', 'the author', 9, 100, 'Knots, cables and hawsers — how three twisted fibres carried the industrial age.']
    ];
    let bid = 10000;
    const books = bookDefs.map((b, i) => {
      const [title, author, narrator, n, pct, blurb] = b;
      const chapters = [];
      for (let c = 0; c < n; c++) {
        chapters.push({
          id: ++bid, n: c + 1, title: 'Chapter ' + (c + 1), artist: author, album: title,
          dur: 1980 + ((i * 91 + c * 137) % 900), fmt: 'M4B', bi: i
        });
      }
      const total = chapters.reduce((a, c) => a + c.dur, 0);
      const done = Math.round(total * pct / 100);
      return {
        id: i, title, author, narrator, blurb, pct, chapters,
        
        lengthLabel: Math.floor(total / 3600) + 'h ' + String(Math.round(total % 3600 / 60)).padStart(2, '0') + 'm',
        leftLabel: pct >= 100 ? 'Finished' : Math.floor((total - done) / 3600) + 'h ' + String(Math.round((total - done) % 3600 / 60)).padStart(2, '0') + 'm left',
        atChapter: Math.max(0, Math.min(n - 1, Math.floor(n * pct / 100)))
      };
    });
    /* The folders on disk are generated from the library itself, so "on disk" in
       search and what the Local files browser shows can never drift apart. The
       first five albums have their files present; the rest are library entries
       whose files live elsewhere. Sizes come from real bitrate maths, not guesses. */
    const MB_PER_SEC = { FLAC: 0.121, ALAC: 0.121, WAV: 0.176, OPUS: 0.016, MP3: 0.040 };
    const local = {};
    const localTrackIds = new Set();
    const ROOT = '/Users/you/Music';
    const fmtExt = (fmt) => fmt.split(' ')[0].toLowerCase();
    const rate = (fmt) => {
      const base = fmt.split(' ')[0].toUpperCase();
      const kbps = parseInt(fmt.split(' ')[1], 10);
      return base === 'MP3' && kbps ? kbps / 8 / 1024 : (MB_PER_SEC[base] || 0.04);
    };
    const mb = (n) => n >= 1024 ? (n / 1024).toFixed(1) + ' GB' : Math.round(n) + ' MB';
    const present = albums.slice(0, 5);
    present.forEach(a => {
      const ext = fmtExt(a.fmt);
      const folder = a.title + ' (' + a.year + ')';
      const dir = ROOT + '/' + a.artist + '/' + folder;
      local[dir] = a.tracks.map(t => {
        localTrackIds.add(t.id);
        return [String(t.n).padStart(2, '0') + ' ' + t.title + '.' + ext, ext, mb(t.dur * rate(a.fmt))];
      }).concat([['cover.jpg', 'img', '412 KB']]);
      const folderMb = a.tracks.reduce((n, t) => n + t.dur * rate(a.fmt), 0);
      local[ROOT + '/' + a.artist] = [[folder, 'dir', mb(folderMb)]];
    });
    local[ROOT + '/Field recordings'] = [
      ['harbour 06-14.wav', 'wav', '184 MB'], ['nightbus.wav', 'wav', '96 MB'], ['notes.txt', 'file', '2 KB']
    ];
    local[ROOT + '/Unsorted'] = [
      ['track 01.mp3', 'mp3', '9.2 MB'], ['track 02.mp3', 'mp3', '8.8 MB'], ['ripped-2026-08-04.zip', 'file', '1.1 GB']
    ];
    local[ROOT] = present.map(a => [a.artist, 'dir', local[ROOT + '/' + a.artist][0][2]])
      .concat([['Field recordings', 'dir', '280 MB'], ['Unsorted', 'dir', '1.1 GB'], ['playlist backup.m3u', 'file', '4 KB']]);
    const bookTracks = books.flatMap(b => b.chapters);
    this._D = { albums, tracks, artists, books, bookTracks, local, localTrackIds };
    return this._D;
  }

  /* ---------- helpers ---------- */
  styleEl() {
    if (!this._css) {
      this._css = document.getElementById('timbre-custom-css');
      if (!this._css) {
        this._css = document.createElement('style');
        this._css.id = 'timbre-custom-css';
        document.head.appendChild(this._css);
      }
    }
    return this._css;
  }
  fmtTime(s) { s = Math.max(0, Math.round(s)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); }
  now() { const id = this.state.playingId; return this.D.tracks.find(t => t.id === id) || this.D.bookTracks.find(t => t.id === id) || null; }
  say(msg) { this.setState({ toastMsg: msg, toastOn: true }); clearTimeout(this._t); this._t = setTimeout(() => this.setState({ toastOn: false }), 2200); }
  go(view) { this.setState({ view, searchOpen: false, npOpen: false, settingsOpen: false }); }
  play(id) { this.setState({ playingId: id, playing: true, elapsed: 0 }); }
  toggle() { if (!this.state.playingId) return this.play(this.D.tracks[0].id); this.setState(s => ({ playing: !s.playing })); }
  step(d) {
    const t = this.now(); if (!t) return;
    const list = t.bi != null ? this.D.books[t.bi].chapters : this.D.albums[t.ai].tracks;
    const i = list.findIndex(x => x.id === t.id);
    const j = this.state.shuffle ? Math.floor(Math.random() * list.length) : (i + d + list.length) % list.length;
    this.play(list[j].id);
  }
  next() { if (this.state.repeat === 'one') return this.setState({ elapsed: 0 }); this.step(1); }
  prev() { if (this.state.elapsed > 3) return this.setState({ elapsed: 0 }); this.step(-1); }






  cycleRepeat() {
    const order = ['off', 'all', 'one'];
    this.setState(s => {
      const next = order[(order.indexOf(s.repeat) + 1) % 3];
      this.say('Repeat ' + next);
      return { repeat: next };
    });
  }

  /* A scan is a job like any other: it reports the folder it is walking, and
     a restart that catches it mid-flight leaves it interrupted with a Retry
     rather than vanishing. */






  navFor(id, active) {
    return active
      ? { bg: 'var(--color-accent-900)', fg: 'var(--color-accent-200)', mark: 'none', ico: 'currentColor' }
      : { bg: 'transparent', fg: 'var(--color-neutral-400)', mark: 'none', ico: 'var(--color-accent)' };
  }

  renderVals() {
    const s = this.state, D = this.D;
    const narrow = s.w < 780;
    const model = (s.navModel || this.props.navModel || 'Sidebar');
    const sideNav = !narrow && model === 'Sidebar';
    const topNav = !narrow && model === 'Top bar';
    const t = this.now();
    const chapterMode = ['books', 'book'].includes(s.view) || (t && t.bi != null);
    const album = D.albums.find(a => a.id === s.albumId) || this.emptyAlbum;

    const browse = [
      { id: 'music', label: 'Music', icon: 'bi bi-music-note-beamed', hint: D.albums.length },
      { id: 'books', label: 'Audiobooks', icon: 'bi bi-headphones', hint: D.books.length },
      { id: 'local', label: 'Local files', icon: 'bi bi-folder2-open', hint: '' }
    ].map(b => {
      const on = s.view === b.id || (b.id === 'music' && ['album', 'artists', 'artist'].includes(s.view)) || (b.id === 'books' && s.view === 'book');
      const brand = b.id === 'music' || b.id === 'books';
      return {
        ...b, ...this.navFor(b.id, on), brand, plain: !brand,
        brandChar: b.label.slice(0, 1), brandRest: b.label.slice(1),
        go: () => this.go(b.id)
      };
    });

    const settingsItems = [
      { id: 'settings', label: 'Settings', icon: 'bi bi-gear', hint: '' }
    ].map(m => ({ ...m, ...this.navFor(m.id, s.view === m.id), go: () => this.go(m.id) }));

    const phoneTabs = [
      { id: 'music', label: 'Music', icon: 'bi bi-music-note-beamed' },
      { id: 'books', label: 'Books', icon: 'bi bi-book' },
      { id: 'artists', label: 'Artists', icon: 'bi bi-mic' },
      { id: 'local', label: 'Files', icon: 'bi bi-folder2-open' },
      { id: 'search', label: 'Search', icon: 'bi bi-search' }
    ].map(p => {
      const on = p.id === 'search' ? s.searchOpen
        : (s.view === p.id
          || (p.id === 'music' && ['album', 'playlist', 'track'].includes(s.view))
          || (p.id === 'books' && s.view === 'book')
          || (p.id === 'artists' && s.view === 'artist'));
      return {
        ...p, fg: on ? 'var(--color-accent)' : 'var(--color-neutral-500)',
        go: p.id === 'search' ? () => { const n = this.searchRef.current; if (n) n.focus(); } : () => this.go(p.id)
      };
    });

    const albums = D.albums
      .slice()
      .sort((a, b) => s.sort === 'Title' ? a.title.localeCompare(b.title) : s.sort === 'Artist' ? a.artist.localeCompare(b.artist) : b.year - a.year)
      .map(a => ({
        ...a,
        ring: t && t.ai === a.id ? '0 0 0 1px var(--color-accent-600)' : '0 0 0 1px var(--color-neutral-800)',
        titleFg: t && t.ai === a.id ? 'var(--color-accent-300)' : 'var(--color-text)',
        open: () => this.setState({ view: 'album', albumId: a.id, searchOpen: false }),
        play: (e) => { e.stopPropagation(); this.play(a.tracks[0].id); }
      }));

    const tagStyle = (fmt) => fmt.startsWith('MP3') || fmt === 'OPUS'
      ? { tagBd: 'var(--color-neutral-700)', tagFg: 'var(--color-neutral-400)' }
      : { tagBd: 'var(--color-accent-700)', tagFg: 'var(--color-accent-300)' };

    const mkRows = (list) => list.map(x => {
      const on = t && t.id === x.id;
      return {
        num: on ? '▸' : x.n, title: x.title, fmt: x.fmt, dur: this.fmtTime(x.dur),
        artist: x.artist, album: x.album, 
        bg: on ? 'var(--color-accent-800)' : 'transparent',
        fg: on ? 'var(--color-accent-300)' : 'var(--color-text)',
        numFg: on ? 'var(--color-accent-300)' : 'var(--color-neutral-500)',
        ...tagStyle(x.fmt), play: () => this.play(x.id),
        menuOpen: s.rowMenu === x.id,
        menuBg: s.rowMenu === x.id ? 'var(--color-neutral-800)' : 'transparent',
        toggleMenu: (e) => { e.stopPropagation(); this.setState(st => ({ rowMenu: st.rowMenu === x.id ? null : x.id })); },
        context: (e) => { e.preventDefault(); e.stopPropagation(); this.setState({ rowMenu: x.id }); },
        actions: [
          {
            label: s.fav[x.id] ? 'Remove favourite' : 'Favourite',
            icon: s.fav[x.id] ? 'bi bi-heart-fill' : 'bi bi-heart', sep: false,
            fg: s.fav[x.id] ? 'var(--color-accent-300)' : 'var(--color-text)',
            run: (e) => { e.stopPropagation(); this.setState(st => ({ fav: { ...st.fav, [x.id]: !st.fav[x.id] }, rowMenu: null })); this.say(s.fav[x.id] ? 'Removed from favourites' : 'Added to favourites'); }
          },
          { label: 'Add to queue', icon: 'bi bi-plus-square', fg: 'var(--color-text)', sep: false, run: (e) => { e.stopPropagation(); this.setState({ rowMenu: null }); this.say('“' + x.title + '” added to the queue'); } },
          { label: 'Add to playlist…', icon: 'bi bi-music-note-list', fg: 'var(--color-text)', sep: false, run: (e) => { e.stopPropagation(); this.setState({ rowMenu: null, plPick: x.id }); } },
          { label: 'Track info', icon: 'bi bi-info-circle', fg: 'var(--color-text)', sep: true, run: (e) => { e.stopPropagation(); this.setState({ rowMenu: null, npOpen: false, view: 'track', trackId: x.id }); } },
          { label: 'Download ' + x.fmt.split(' ')[0].toLowerCase(), icon: 'bi bi-download', fg: 'var(--color-text)', sep: true, run: (e) => { e.stopPropagation(); this.setState({ rowMenu: null }); this.say('Downloading the original ' + x.fmt); } },
          { label: 'Download as Opus 128k', icon: 'bi bi-arrow-clockwise', fg: 'var(--color-neutral-400)', sep: false, run: (e) => { e.stopPropagation(); this.setState({ rowMenu: null }); this.say('Transcoding to Opus 128k — watch Status'); } }
        ]
      };
    });
    const albumRows = mkRows(album.tracks);
    const artist = D.artists.find(a => a.id === s.artistId) || this.emptyArtist;

    const q = s.q.trim().toLowerCase();
    const BADGE = {
      disk:   { label: 'On disk',    icon: 'bi bi-folder-fill', fg: 'var(--color-accent-300)' },
      lib:    { label: 'Library',    icon: 'bi bi-music-note-list', fg: 'var(--color-neutral-500)' },
    };
    let topResult = null, searchGroups = [];
    if (q) {
      const am = D.albums.filter(a => (a.title + ' ' + a.artist).toLowerCase().includes(q)).slice(0, 6);
      const tm = D.tracks.filter(x => x.title.toLowerCase().includes(q)).slice(0, 8);
      const onDisk = (x) => D.localTrackIds.has(x.id);
      if (am[0]) topResult = { kind: 'Album', title: am[0].title, sub: am[0].artist + ' · ' + am[0].year + ' · ' + am[0].fmt, open: () => this.setState({ view: 'album', albumId: am[0].id, searchOpen: false, q: '' }) };
      else if (tm[0]) topResult = { track: tm[0], kind: 'Track', title: tm[0].title, sub: tm[0].artist + ' · ' + tm[0].album, open: () => { this.play(tm[0].id); this.setState({ searchOpen: false }); } };
      const libRows = tm.map(x => ({
        title: x.title, sub: x.artist + ' · ' + x.album, meta: this.fmtTime(x.dur),
        icon: 'bi bi-music-note', badge: onDisk(x) ? BADGE.disk : BADGE.lib, track: x, enqueue: () => this.enqueue(x), playNext: () => this.playNext(x),
        open: () => { this.play(x.id); this.setState({ searchOpen: false }); }
      })).concat(am.map(a => ({
        title: a.title, sub: a.artist + ' · ' + a.year, meta: a.n + ' tracks',
        icon: 'bi bi-music-note-beamed',
        badge: a.tracks.every(onDisk) ? BADGE.disk : BADGE.lib,
        open: () => this.setState({ view: 'album', albumId: a.id, searchOpen: false, q: '' })
      })));
      if (libRows.length) searchGroups.push({ label: 'In your library', rows: libRows });
    }

    const dur = t ? t.dur : 1;

    return {
      theme: s.theme || (this.props.theme === 'Paper' ? 'Paper' : 'Dark'),
      narrow, wide: !narrow, narrowFlag: narrow ? '1' : '0', sideNav, topNav,
      isMusic: s.view === 'music', isAlbum: s.view === 'album',
      isArtist: s.view === 'artist', isSettings: s.view === 'settings',
      isArtists: s.view === 'artists',
      artistCards: D.artists.map(a => ({
        name: a.name,  meta: a.albums.length + (a.albums.length === 1 ? ' album · ' : ' albums · ') + a.tracks.length + ' tracks',
        ring: t && t.artist === a.name ? '0 0 0 2px var(--color-accent-600)' : '0 0 0 1px var(--color-neutral-800)',
        open: () => this.setState({ view: 'artist', artistId: a.id, searchOpen: false })
      })),
      artist: {
        name: artist.name, artwork:artist.artwork, bio: artist.bio,
        meta: artist.plays.toLocaleString() + ' plays · ' + artist.tracks.length + ' tracks',
        play: () => this.play(artist.tracks[0].id),
        shuffle: () => { this.setState({ shuffle: true }); this.play(artist.tracks[Math.floor(Math.random() * artist.tracks.length)].id); },
        albums: artist.albums.map(a => ({
          title: a.title, artwork:a.artwork, year: a.year,  meta: a.n + ' tracks · ' + a.fmt,
          open: () => this.setState({ view: 'album', albumId: a.id })
        }))
      },
      artistRows: mkRows(artist.tracks.slice(0, 5)),
      isBooks: s.view === 'books', isBook: s.view === 'book',
      goBooks: () => this.go('books'),
      bookCards: D.books.map(b => ({
        title: b.title, author: b.author, artwork:b.artwork, pct: b.pct,
        meta: b.pct >= 100 ? 'Finished' : b.pct > 0 ? b.leftLabel : b.lengthLabel,
        barFg: b.pct >= 100 ? 'var(--color-neutral-600)' : 'var(--color-accent)',
        open: () => this.setState({ view: 'book', bookId: b.id, searchOpen: false })
      })),
      current: (() => {
        const b = D.books.find(x => x.pct > 0 && x.pct < 100) || this.emptyBook;
        const ch = b.chapters[b.atChapter];
        return {
          title: b.title, author: b.author, artwork:b.artwork, narrator: b.narrator,
          pct: b.pct, left: b.leftLabel, chapter: 'Chapter ' + ch.n + ' of ' + b.chapters.length,
          resume: () => this.play(ch.id),
          open: () => this.setState({ view: 'book', bookId: b.id })
        };
      })(),
      book: (() => {
        const b = D.books.find(x => x.id === s.bookId) || this.emptyBook;
        const t2 = this.now();
        return {
          title: b.title, author: b.author, artwork:b.artwork, narrator: b.narrator, blurb: b.blurb,
           pct: b.pct, left: b.leftLabel,
          meta: b.lengthLabel + ' · ' + b.chapters.length + ' chapters · M4B 64k',
          resumeLabel: b.pct >= 100 ? 'Play again' : b.pct > 0 ? 'Resume' : 'Start listening',
          resume: () => this.play(b.chapters[b.atChapter].id),
          chapters: b.chapters.map(c => {
            const on = t2 && t2.id === c.id;
            const past = c.n - 1 < b.atChapter;
            return {
              n: c.n, title: c.title, dur: this.fmtTime(c.dur),
              bg: on ? 'var(--color-accent-900)' : 'transparent',
              fg: on ? 'var(--color-accent-200)' : past ? 'var(--color-neutral-500)' : 'var(--color-text)',
              icon: on ? 'bi bi-volume-up-fill' : past ? 'bi bi-check' : 'bi bi-play-fill',
              play: () => this.play(c.id)
            };
          })
        };
      })(),
      isPlaylist: s.view === 'playlist',
      playlistItems: s.pls.map(p => ({
        name: p.name, n: p.ids.length,
        icon: p.virtual ? 'bi bi-heart-fill' : 'bi bi-music-note-list',
        ...this.navFor('pl' + p.id, s.view === 'playlist' && s.plId === p.id),
        go: () => this.setState({ view: 'playlist', plId: p.id, searchOpen: false })
      })),
      newPlaylist: () => {
        const id = Math.max(0, ...s.pls.map(p => p.id)) + 1;
        this.setState({ pls: s.pls.concat([{ id, name: 'Playlist ' + id, virtual: false, ids: [] }]), view: 'playlist', plId: id });
        this.say('Playlist created');
      },
      playlist: (() => {
        const p = s.pls.find(x => x.id === s.plId) || s.pls[0];
        const list = p.ids.map(id => D.tracks.find(x => x.id === id)).filter(Boolean);
        return {
          name: p.name, virtual: p.virtual,
          meta: list.length + (list.length === 1 ? ' track' : ' tracks') + (p.virtual ? ' · maintained automatically' : ''),
          empty: list.length === 0, notVirtual: !p.virtual,
          rows: mkRows(list).map((r, i) => ({ ...r, num: r.num === '▸' ? '▸' : i + 1 })),
          play: () => list[0] && this.play(list[0].id),
          remove: () => { this.setState({ pls: s.pls.filter(x => x.id !== p.id), view: 'music' }); this.say('Playlist deleted — files untouched'); }
        };
      })(),
      plPickOpen: s.plPick != null,
      plPickRows: s.pls.filter(p => !p.virtual).map(p => ({
        name: p.name, n: p.ids.length,
        go: () => {
          const tid = s.plPick;
          this.setState({ pls: s.pls.map(x => x.id === p.id && !x.ids.includes(tid) ? { ...x, ids: x.ids.concat([tid]) } : x), plPick: null });
          this.say('Added to ' + p.name);
        }
      })),
      createPlPick: (e) => { e.stopPropagation(); this.setState({ dialog: { kind: 'playlist', title: 'New playlist', trackId: s.plPick }, plPick: null }); },
      closePlPick: () => this.setState({ plPick: null }),
      goArtists: () => this.go('artists'),
      openArtistOfAlbum: () => { const a = D.artists.find(x => x.name === album.artist); this.setState({ view: 'artist', artistId: a ? a.id : 0 }); },
      cssDraft: s.cssDraft == null ? '/* Injected into this page only, and kept on this device. Try:\n\n#shell[data-theme] { --color-accent: #7cc6a6; }\n*/\n' : s.cssDraft,
      cssApplied: !!s.cssOn, cssDirty: (s.cssDraft || '') !== (s.cssLive || ''),
      onCss: (e) => this.setState({ cssDraft: e.target.value }),
      applyCss: () => {
        const css = this.state.cssDraft == null ? '' : this.state.cssDraft;
        this.styleEl().textContent = css;
        this.setState({ cssOn: !!css.trim(), cssLive: css });
        this.say('Custom CSS applied — this session only');
      },
      resetCss: () => { this.styleEl().textContent = ''; this.setState({ cssOn: false, cssDraft: '', cssLive: '' }); this.say('Custom CSS cleared'); },
      outputs: ['System default', 'Built-in speakers', 'Living room (Chromecast)', 'USB DAC — Topping E30', 'Bluetooth — WH-1000XM4'].map(o => {
        const on = (s.output || 'System default') === o;
        return {
          label: o, icon: on ? 'bi bi-check' : 'bi bi-volume-up',
          bg: on ? 'var(--color-accent-800)' : 'transparent',
          fg: on ? 'var(--color-accent-300)' : 'var(--color-text)',
          go: () => { this.setState({ output: o }); this.say('Output: ' + o); }
        };
      }),
      autoplayKnob: (s.autoplayOn == null ? true : s.autoplayOn) ? 'flex-end' : 'flex-start',
      autoplayTrack: (s.autoplayOn == null ? true : s.autoplayOn) ? 'var(--color-accent)' : 'var(--color-neutral-700)',
      autoplayLabel: (s.autoplayOn == null ? true : s.autoplayOn) ? 'On — keeps playing through the album or book' : 'Off — stops at the end of each track',
      toggleAutoplay: () => this.setState(st => ({ autoplayOn: !(st.autoplayOn == null ? true : st.autoplayOn) })),
      discordKnob: s.discordOn ? 'flex-end' : 'flex-start',
      discordTrack: s.discordOn ? 'var(--color-accent)' : 'var(--color-neutral-700)',
      discordState: s.discordOn ? 'connected as lutra#0771' : 'not connected',
      discordStateFg: s.discordOn ? 'var(--color-accent-300)' : 'var(--color-neutral-500)',
      discordPreview: s.discordOn ? (t ? 'Listening to ' + t.title + ' — ' + t.artist : 'Listening to Timbre') : 'Nothing is shared',
      toggleDiscord: () => { this.setState(st => ({ discordOn: !st.discordOn })); this.say(s.discordOn ? 'Discord disconnected' : 'Discord rich presence connected'); },
      discordHideKnob: s.discordHideBooks ? 'flex-end' : 'flex-start',
      discordHideTrack: s.discordHideBooks ? 'var(--color-accent)' : 'var(--color-neutral-700)',
      toggleDiscordHide: () => this.setState(st => ({ discordHideBooks: !st.discordHideBooks })),
      shortcuts: [
        { k: '/', v: 'Focus the search field' },
        { k: 'Space', v: 'Play or pause' },
        { k: '← →', v: 'Previous / next track' },
        { k: '↑ ↓', v: 'Volume by 5' },
        { k: 'S', v: 'Shuffle' },
        { k: 'R', v: 'Repeat' },
        { k: 'F', v: 'Favourite what is playing' },
        { k: 'Q', v: 'Queue' },
        { k: 'N', v: 'Now playing' },
        { k: 'Esc', v: 'Close menus and overlays' }
      ],
      browseItems: browse, browseTabs: browse, phoneTabs, showPhonePlaylists: narrow && (s.musicTab || 'Albums') === 'Albums',
      settingsItems, settingsOpen: !!s.settingsOpen,
      toggleSettings: () => this.setState(st => ({ settingsOpen: !st.settingsOpen })),
      settingsBg: s.view === 'settings' ? 'var(--color-accent-900)' : 'transparent',
      settingsFg: s.view === 'settings' || s.settingsOpen ? 'var(--color-accent-200)' : 'var(--color-neutral-500)',
      manageOpen: s.manageOpen, toggleManage: () => this.setState(st => ({ manageOpen: !st.manageOpen })),
      goMusic: (e) => { if (e && e.preventDefault) e.preventDefault(); this.go('music'); },

      albums, albumCount: D.albums.length, trackCount: D.tracks.length,
      sort: s.sort, sortOpen: !!s.sortOpen,
      toggleSort: () => this.setState(st => ({ sortOpen: !st.sortOpen })),
      sorts: ['Recent', 'Title', 'Artist'].map(k => ({
        label: k, check: s.sort === k ? 'bi bi-check2' : '',
        go: () => this.setState({ sort: k, sortOpen: false })
      })),
      album: {
        title: album.title, artist: album.artist, artwork:album.artwork,
        meta: album.year + ' · ' + album.n + ' tracks · ' + album.fmt,
        play: () => this.play(album.tracks[0].id),
        shuffle: () => { this.setState({ shuffle: true }); this.play(album.tracks[Math.floor(Math.random() * album.n)].id); }
      },
      albumRows, tableOverflow: s.rowMenu ? 'visible' : 'auto',
      musicTabs: ['Albums', 'Tracks', 'Artists'].map(k => {
        const on = k === 'Artists' ? s.view === 'artists' : s.view === 'music' && (s.musicTab || 'Albums') === k;
        return {
          label: k,
          bg: on ? 'var(--bezel)' : 'transparent',
          fg: on ? 'var(--color-text)' : 'var(--color-neutral-500)',
          ring: on ? 'var(--bezel-shadow)' : 'none',
          go: () => k === 'Artists' ? this.setState({ view: 'artists' }) : this.setState({ view: 'music', musicTab: k })
        };
      }),
      showAlbums: (s.musicTab || 'Albums') === 'Albums',
      showTracks: (s.musicTab || 'Albums') === 'Tracks',
      allTrackRows: this.renderAllTrackRows ? this.renderAllTrackRows() : mkRows(D.tracks.slice().sort((a, b) =>
        s.sort === 'Title' ? a.title.localeCompare(b.title)
          : s.sort === 'Artist' ? a.artist.localeCompare(b.artist) || a.n - b.n
            : (D.albums[b.ai].year - D.albums[a.ai].year) || a.n - b.n
      )).map((r, i) => ({ ...r, num: r.num === '▸' ? '▸' : i + 1 })).slice(0, s.trackWindow),


      shelves: [
        {
          title: 'Recently added',
          items: D.albums.slice().sort((a, b) => a.addedDays - b.addedDays).slice(0, 6).map(a => ({
            title: a.title, 
            meta: a.artist,
            open: () => this.setState({ view: 'album', albumId: a.id })
          }))
        },
        {
          title: 'Most played',
          items: D.albums.slice().sort((a, b) =>
            b.tracks.reduce((n, t) => n + t.plays, 0) - a.tracks.reduce((n, t) => n + t.plays, 0)
          ).slice(0, 6).map(a => ({
            title: a.title, 
            meta: a.artist,
            open: () => this.setState({ view: 'album', albumId: a.id })
          }))
        }
      ],

      /* Upstream draws a 400-row window and puts the rest behind one button —
         a full table per repaint was seconds of frozen page on a real
         library. At this fixture's size the button simply never appears. */
      tracksMore: D.tracks.length > s.trackWindow,
      tracksMoreLabel: 'Show ' + Math.min(400, D.tracks.length - s.trackWindow) + ' more of ' + (D.tracks.length - s.trackWindow) + ' remaining',
      showMoreTracks: () => this.setState(st => ({ trackWindow: st.trackWindow + 400 })),


      ...(() => {
        const hm = (sec) => {
          const h = Math.floor(sec / 3600), m = Math.round((sec % 3600) / 60);
          return h ? h + 'h ' + m + 'm' : m + 'm';
        };
        const pick = (s.exportMode || 'all') === 'pick';
        const albumRows = D.albums.map(a => ({
          kind: 'album', key: 'a:' + a.id, title: a.title, sub: a.artist + ' · ' + a.year,
          meta: a.n + ' tracks', items: a.n, secs: a.tracks.reduce((n, t) => n + t.dur, 0)
        }));
        const bookRows = D.books.map(b => ({
          kind: 'book', key: 'b:' + b.id, title: b.title, sub: b.author + ' · read by ' + b.narrator,
          meta: b.chapters.length + ' chapters', items: b.chapters.length,
          secs: b.chapters.reduce((n, c) => n + c.dur, 0)
        }));
        const every = albumRows.concat(bookRows);
        const chosen = pick ? every.filter(r => s.exportSel[r.key]) : every;
        const nAlb = chosen.filter(r => r.kind === 'album').length;
        const nBk = chosen.length - nAlb;
        const items = chosen.reduce((n, r) => n + r.items, 0);
        const secs = chosen.reduce((n, r) => n + r.secs, 0);
        const parts = [];
        if (nAlb) parts.push(nAlb + (nAlb === 1 ? ' album' : ' albums'));
        if (nBk) parts.push(nBk + (nBk === 1 ? ' audiobook' : ' audiobooks'));
        const seg = (labels, cur, key) => labels.map(label => {
          const on = cur === label;
          return {
            label,
            bg: on ? 'var(--bezel)' : 'transparent',
            fg: on ? 'var(--color-text)' : 'var(--color-neutral-500)',
            ring: on ? 'var(--bezel-shadow)' : 'none',
            go: () => this.setState({ [key]: label === 'Everything' ? 'all' : label === 'Choose items' ? 'pick' : label })
          };
        });
        const row = (r) => {
          const on = !pick || !!s.exportSel[r.key];
          return {
            ...r, checked: on,
            boxBg: on ? 'var(--color-accent)' : 'var(--bezel)',
            boxRing: on ? '0 .5px 1px rgba(0,0,0,.3)' : 'var(--bezel-shadow)',
            checkFg: on ? '#fff' : 'transparent',
            // unchecking while on "Everything" means "all but this one"
            toggle: () => {
              if (!pick) {
                const n = {};
                every.forEach(x => { if (x.key !== r.key) n[x.key] = true; });
                return this.setState({ exportMode: 'pick', exportSel: n });
              }
              this.setState(st => ({ exportSel: { ...st.exportSel, [r.key]: !st.exportSel[r.key] } }));
            }
          };
        };
        const setAll = (list, v) => () => this.setState(st => {
          const n = pick ? { ...st.exportSel } : {};
          if (!pick) every.forEach(x => { n[x.key] = true; });
          list.forEach(r => { if (v) n[r.key] = true; else delete n[r.key]; });
          return { exportMode: 'pick', exportSel: n };
        });
        return {
          exportOpen: !!s.exportOpen,
          openExport: () => this.setState({ exportOpen: true, settingsOpen: false }),
          closeExport: () => this.setState({ exportOpen: false }),
          exportModes: seg(['Everything', 'Choose items'], pick ? 'Choose items' : 'Everything', 'exportMode'),
          exportFmts: seg(['Original', 'MP3 320', 'Opus 128'], s.exportFmt || 'Original', 'exportFmt'),
          exportAlbumRows: albumRows.map(row),
          exportBookRows: bookRows.map(row),
          exportAllAlbums: setAll(albumRows, true), exportNoAlbums: setAll(albumRows, false),
          exportAllBooks: setAll(bookRows, true), exportNoBooks: setAll(bookRows, false),
          exportSummary: chosen.length
            ? parts.join(' · ') + ' · ' + items + ' files · ' + hm(secs)
            : 'Nothing chosen yet',
          exportNote: (s.exportFmt || 'Original') === 'Original'
            ? 'Files are copied exactly as they sit on disk — no re-encoding, so lossless stays lossless.'
            : 'Re-encoded to ' + s.exportFmt + ' before packing, which takes longer and is lossy.',
          exportBtnBg: chosen.length ? 'var(--color-accent)' : 'var(--bezel)',
          exportBtnFg: chosen.length ? '#fff' : 'var(--color-neutral-500)',
          createExport: () => {
            if (!chosen.length) return this.say('Choose at least one album or audiobook');
            const fmt = s.exportFmt || 'Original';
            const stem = !pick ? 'Library' : chosen.length === 1 ? chosen[0].title : chosen.length + ' items';
            const name = stem + ' (' + fmt + ').zip';
            this.setState({ exportOpen: false });
            this.say('Packing ' + name + ' — your browser takes it from there');
          }
        };
      })(),



      isLocal: s.view === 'local',
      ...(() => {
        const path = s.localPath || '/Users/you/Music';
        const root = '/Users/you/Music';
        const audio = { flac: 1, wav: 1, mp3: 1, m4a: 1, opus: 1, aac: 1 };
        const icon = (k) => k === 'dir' ? 'bi bi-folder-fill' : k === 'img' ? 'bi bi-image'
          : audio[k] ? 'bi bi-music-note' : 'bi bi-file-earmark';
        const rows = (D.local[path] || []).map(([name, kind, size]) => {
          const child = path + '/' + name;
          const isDir = kind === 'dir';
          const playable = !!audio[kind];
          return {
            name, size,
            kind: isDir ? 'Folder' : (name.includes('.') ? name.split('.').pop() : kind).toUpperCase(),
            icon: icon(kind),
            ico: isDir ? 'var(--color-accent)' : playable ? 'var(--color-neutral-400)' : 'var(--color-neutral-500)',
            fg: isDir || playable ? 'var(--color-text)' : 'var(--color-neutral-500)',
            chev: isDir ? 'bi bi-chevron-right' : '',
            open: () => {
              if (isDir) return this.setState({ localPath: D.local[child] ? child : path });
              if (playable) return this.say('Playing ' + name + ' from disk');
              this.say(name + ' is not audio Timbre can play');
            }
          };
        });
        const parts = path.replace(root, '').split('/').filter(Boolean);
        const crumbs = [{ label: 'Music', p: root }]
          .concat(parts.map((seg, i) => ({ label: seg, p: root + '/' + parts.slice(0, i + 1).join('/') })))
          .map((c, i, arr) => ({
            label: c.label,
            fg: i === arr.length - 1 ? 'var(--color-text)' : 'var(--color-neutral-500)',
            sep: i < arr.length - 1,
            go: () => this.setState({ localPath: c.p })
          }));
        const folders = Object.keys(D.local).sort().map(p => ({
          label: p === root ? 'Music' : p.split('/').pop(),
          n: (D.local[p] || []).length,
          indent: (p.replace(root, '').split('/').filter(Boolean).length * 12 + 7) + 'px',
          ...this.navFor('local' + p, path === p),
          icoFg: path === p ? 'var(--color-accent-200)' : 'var(--color-neutral-500)',
          nFg: path === p ? 'var(--color-accent-200)' : 'var(--color-neutral-500)',
          go: () => this.setState({ localPath: p })
        }));
        const audioHere = (D.local[path] || []).filter(r => audio[r[1]]).length;
        return {
          localRows: rows, localCrumbs: crumbs, localFolders: folders,
          localCols: narrow ? '1fr' : '212px 1fr',
          localPathLabel: path,
          localCount: (D.local[path] || []).length + ' items'
            + (audioHere ? ' · ' + audioHere + ' playable' : ''),
          localEmpty: (D.local[path] || []).length === 0,
          chooseFolder: () => this.say('A folder picker opens here — Timbre only reads what you point it at'),
          addFolder: () => this.say(audioHere
            ? 'Adding ' + audioHere + (audioHere === 1 ? ' file' : ' files') + ' from this folder to the library'
            : 'Nothing playable in this folder')
        };
      })(),
      isTrack: s.view === 'track',
      trackBack: () => this.setState({ view: 'music' }),
      trackBackLabel: 'Music',
      tp: (() => {
        const t = D.tracks.find(x => x.id === s.trackId) || this.emptyTrack;
        const al = D.albums[t.ai] || {};
        const lossy = /^(MP3|OPUS|AAC)/i.test(t.fmt);
        const flac = /^(FLAC|ALAC)/i.test(t.fmt);
        return {
          title: t.title,
          sub: t.artist + ' · ' + (al.title || '') + (al.year ? ' · ' + al.year : ''),
          cards: [
            { k: 'Plays', v: String(t.plays != null ? t.plays : 0), sub: 'since it was added' },
            { k: 'Length', v: this.fmtTime(t.dur), sub: t.fmt.split(' ')[0].toLowerCase() },
            { k: 'Format', v: t.fmt.split(' ')[0], sub: t.fmt.split(' ').slice(1).join(' ') || '—' },
            { k: 'Lossless', v: flac ? 'yes' : 'no', sub: flac ? 'from what arrived' : 'lossy encoder' }
          ],
          fields: [
            { k: 'Path', v: '/media/library/' + t.artist + '/' + (al.title || '') + '/' + String(t.n).padStart(2, '0') + ' - ' + t.title + '.' + t.fmt.split(' ')[0].toLowerCase() },
            { k: 'Format', v: t.fmt },
            { k: 'Duration', v: this.fmtTime(t.dur) },
            { k: 'Track', v: String(t.n) + ' of ' + (al.tracks ? al.tracks.length : '—') },
            { k: 'Album', v: (al.title || '—') + (al.year ? ' (' + al.year + ')' : '') },
            { k: 'Artist', v: t.artist }
          ]
        };
      })(),

      settingsJumps: ['Appearance', 'Sound output', 'Last.fm', 'Discord', 'Storage', 'Keyboard'].map(label => ({
        label,
        go: () => {
          const key = label.toLowerCase().split(' ')[0].replace('last.fm', 'connections');
          const el = document.getElementById('settings-' + key);
          if (!el) return;
          const sc = el.closest('main');
          if (sc) sc.scrollTop += el.getBoundingClientRect().top - sc.getBoundingClientRect().top - 14;
          el.focus({ preventScroll: true });
        }
      })),
      themeChoices: ['Dark', 'Paper'].map(k => {
        const on = (s.theme || (this.props.theme === 'Paper' ? 'Paper' : 'Dark')) === k;
        return {
          label: k, bg: on ? 'var(--bezel)' : 'transparent',
          fg: on ? 'var(--color-text)' : 'var(--color-neutral-500)',
          ring: on ? 'var(--bezel-shadow)' : 'none',
          go: () => {
            this.setState({ theme: k });
            try { localStorage.setItem('muscal_theme', k); } catch (e) { /* private mode */ }
          }
        };
      }),

      lastfmState: s.lastfmOn ? 'Connected — scrobbling as lutralutra' : 'Not connected.',
      lastfmIconFg: s.lastfmOn ? 'var(--color-accent-400)' : 'var(--color-neutral-500)',
      lastfmBtn: s.lastfmOn ? 'Disconnect' : 'Connect',
      lastfmBtnBg: s.lastfmOn ? 'var(--bezel)' : 'var(--color-accent)',
      lastfmBtnFg: s.lastfmOn ? 'var(--color-text)' : '#fff',
      lastfmBtnRing: s.lastfmOn ? 'var(--bezel-shadow)' : '0 .5px 1px rgba(0,0,0,.3)',
      toggleLastfm: () => {
        this.setState(st => ({ lastfmOn: !st.lastfmOn }));
        this.say(s.lastfmOn ? 'Last.fm disconnected' : 'Last.fm connected');
      },

      bootstrapVal: s.bootstrapVal,

      cacheMb: s.cacheMb,
      cacheHeld: '218 MB held · 34 tracks',
      cachePct: Math.min(100, Math.round(218 / s.cacheMb * 100)),
      setCacheMb: (e) => {
        const v = +e.target.value || 512;
        this.setState({ cacheMb: v });
        try { localStorage.setItem('muscal_cache_mb', String(v)); } catch (err) { /* private mode */ }
      },








      q: s.q, searchOpen: s.searchOpen && !!q, searchRef: this.searchRef,
      onSearch: (e) => this.setState({ q: e.target.value, searchOpen: !!e.target.value.trim() }),
      onSearchFocus: () => this.setState({ searchOpen: !!s.q.trim() }),
      closeSearch: () => this.setState({ searchOpen: false, q: '' }),
      topResult: topResult || { kind: '', title: '', sub: '',  open: () => { } },
      hasTop: !!topResult, searchGroups, noResults: !!q && !topResult && searchGroups.length === 0,

      playerH: narrow ? '60px' : '70px', trackW: narrow ? 'auto' : '260px', trackFlex: narrow ? '1 1 28%' : '0 0 auto',
      nowTitle: t ? t.title : 'Nothing playing', nowArtist: t ? t.artist + ' — ' + t.album : '',
       nowFmt: t ? t.fmt : '—',
      elapsedLabel: this.fmtTime(s.elapsed), totalLabel: this.fmtTime(dur),
      remainingLabel: this.fmtTime(Math.max(0, dur - s.elapsed)),
      fileInfoOpen: !!s.fileInfoOpen,
      fileInfoIcon: s.fileInfoOpen ? 'bi bi-chevron-down' : 'bi bi-chevron-right',
      toggleFileInfo: () => this.setState(st => ({ fileInfoOpen: !st.fileInfoOpen })),
      progress: Math.min(100, s.elapsed / dur * 100),
      playIcon: s.playing ? 'bi bi-pause-fill' : 'bi bi-play-fill',
      toggle: () => this.toggle(), next: () => this.next(), prev: () => this.prev(),
      seek: (e) => { const r = e.currentTarget.getBoundingClientRect(); this.setState({ elapsed: Math.round((e.clientX - r.left) / r.width * dur) }); },
      volume: s.volume, setVol: (e) => this.setState({ volume: +e.target.value }),
      sleepOpen: !!s.sleepOpen, sleepCustomOn: !!s.sleepCustom,
      sleepCustomVal: s.sleepCustomVal == null ? 20 : s.sleepCustomVal,
      onSleepCustom: (e) => this.setState({ sleepCustomVal: e.target.value }),
      setSleepCustom: (e) => {
        if (e && e.preventDefault) e.preventDefault();
        const m = Math.max(1, Math.min(600, Math.round(Number(s.sleepCustomVal == null ? 20 : s.sleepCustomVal) || 0)));
        this.setState({ sleepChapter: false, sleepMins: m, sleepLeft: m * 60, sleepOpen: false, sleepCustom: false });
        this.say('Sleeping in ' + m + ' minutes');
      },
      toggleSleep: () => this.setState(st => ({ sleepOpen: !st.sleepOpen, volOpen: false, queueOpen: false })),
      sleepLabel: s.sleepLeft ? this.fmtTime(s.sleepLeft) : s.sleepChapter ? (chapterMode ? 'chapter' : 'song') : '',
      sleepFg: s.sleepLeft || s.sleepChapter ? 'var(--color-accent)' : 'var(--color-neutral-500)',
      sleepBd: s.sleepLeft || s.sleepChapter ? 'var(--color-accent)' : 'var(--color-neutral-700)',
      sleepOptions: [
        { label: 'Off', mins: 0 }, { label: '15 minutes', mins: 15 }, { label: '30 minutes', mins: 30 },
        { label: '45 minutes', mins: 45 }, { label: '1 hour', mins: 60 },
        { label: chapterMode ? 'Stop at the end of this chapter' : 'Stop at the end of this song', mins: -1 },
        { label: 'Custom…', mins: -2 }
      ].map(o => {
        const on = o.mins === -2 ? !!s.sleepCustom : o.mins === -1 ? !!s.sleepChapter : o.mins === 0 ? (!s.sleepLeft && !s.sleepChapter) : s.sleepMins === o.mins;
        return {
          label: o.label, icon: on ? 'bi bi-check' : o.mins === -2 ? 'bi bi-pencil' : o.mins === -1 ? 'bi bi-book' : 'bi bi-moon',
          bg: on ? 'var(--color-accent-800)' : 'transparent',
          fg: on ? 'var(--color-accent-300)' : 'var(--color-text)',
          go: () => {
            if (o.mins === -2) return this.setState(st => ({ sleepCustom: !st.sleepCustom }));
            if (o.mins === -1) this.setState({ sleepChapter: true, sleepLeft: 0, sleepMins: 0, sleepOpen: false, sleepCustom: false });
            else if (o.mins === 0) this.setState({ sleepChapter: false, sleepLeft: 0, sleepMins: 0, sleepOpen: false, sleepCustom: false });
            else this.setState({ sleepChapter: false, sleepMins: o.mins, sleepLeft: o.mins * 60, sleepOpen: false, sleepCustom: false });
            this.say(o.mins === 0 ? 'Sleep timer off' : o.mins === -1 ? (chapterMode ? 'Stopping at the end of this chapter' : 'Stopping at the end of this song') : 'Sleeping in ' + o.mins + ' minutes');
          }
        };
      }),
      volOpen: !!s.volOpen, toggleVol: () => this.setState(st => ({ volOpen: !st.volOpen, queueOpen: false, sleepOpen: false })),
      volBg: s.volOpen ? 'var(--color-neutral-800)' : 'transparent',
      volFg: s.volOpen ? 'var(--color-text)' : 'var(--color-neutral-400)',
      volIcon: s.volume === 0 ? 'bi bi-volume-mute' : s.volume < 45 ? 'bi bi-volume-down' : 'bi bi-volume-up',
      shuffleFg: s.shuffle ? 'var(--color-accent)' : 'var(--color-neutral-500)',
      repeatFg: s.repeat === 'off' ? 'var(--color-neutral-500)' : 'var(--color-accent)',
      repeatIcon: s.repeat === 'one' ? 'bi bi-repeat-1' : 'bi bi-repeat',
      repeatTitle: 'Repeat — ' + s.repeat,
      toggleShuffle: () => this.setState(st => ({ shuffle: !st.shuffle })),
      toggleRepeat: () => this.cycleRepeat(),
      favIcon: t && s.fav[t.id] ? 'bi bi-heart-fill' : 'bi bi-heart',
      favFg: t && s.fav[t.id] ? 'var(--color-accent)' : 'var(--color-neutral-500)',
      toggleFav: () => { if (t) this.setState(st => ({ fav: { ...st.fav, [t.id]: !st.fav[t.id] } })); },
      queueOpen: s.queueOpen, toggleQueue: () => this.setState(st => ({ queueOpen: !st.queueOpen, volOpen: false })),
      queueBg: s.queueOpen ? 'var(--color-neutral-800)' : 'transparent',
      queueFg: s.queueOpen ? 'var(--color-text)' : 'var(--color-neutral-400)',
      queueRows: (t ? (t.bi != null ? D.books[t.bi].chapters : (D.albums[t.ai] || this.emptyAlbum).tracks) : (D.albums[0] || this.emptyAlbum).tracks).map(x => ({
        title: x.title, artist: x.artist, dur: this.fmtTime(x.dur),
        fg: t && x.id === t.id ? 'var(--color-accent-300)' : 'var(--color-text)',
        play: () => this.play(x.id)
      })),
      npOpen: s.npOpen, openNp: () => this.setState({ npOpen: true, queueOpen: false }), closeNp: () => this.setState({ npOpen: false }),
      npCols: narrow ? '1fr' : 'minmax(300px,40%) 1fr',
      nowKv: t && t.bi != null ? [
        { k: 'Format', v: 'M4B 64k · 44.1 kHz mono' },
        { k: 'Bitrate', v: '64 kbps' },
        { k: 'Chapter', v: t.title + ' of ' + D.books[t.bi].chapters.length },
        { k: 'Size', v: (Math.round(t.dur * 0.008 * 10) / 10) + ' MB of chapter' },
        { k: 'Narrator', v: D.books[t.bi].narrator }
      ] : t ? [
        { k: 'Format', v: t.fmt + ' · 44.1 kHz / 16-bit' }, { k: 'Bitrate', v: '968 kbps' },
        { k: 'Size', v: (Math.round(t.dur * 0.121 * 10) / 10) + ' MB' },
        { k: 'Delivery', v: 'direct stream' }, { k: 'Added', v: '2026-08-04' }
      ] : [],
      toastOn: s.toastOn, toastMsg: s.toastMsg, toast: () => this.say('Queued — this is a demo')
    };
  }
}
