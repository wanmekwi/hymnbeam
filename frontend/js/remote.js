// Remote control: the operator window's side of it.
//
// A tablet or phone on the same network can drive the service from a page the
// app serves while "Remote control" is on in Settings (see src-tauri/src/
// remote.rs, which never changes anything itself). What is on screen lives in
// this window, so the two halves meet here:
//
//   - what a paired device asks for arrives as a `remote-action` event, and
//     is carried out by the same functions the keyboard and mouse use, so
//     this window always shows the truth;
//   - what is on screen is described to the back end (remoteSnapshot), for
//     the device to show: sent after every action, and checked a few times a
//     second for changes made here.
//
// Nothing is sent, and no timer runs, while the remote is off.
//
// One of several plain scripts that share a single global scope; index.html
// loads them in dependency order (see the <script> tags there).

const REMOTE_PUBLISH_MS = 250;      // how often a change made here is looked for
const REMOTE_PANEL_MS = 2000;       // how often Settings looks again at the address and devices
const REMOTE_NOTICE_MS = 6000;      // how long the device shows a "could not" line

const remoteState = {
    status: null,       // what the back end last said: {running, url, unreachable, pin, qr_svg, devices}
    busy: false,        // turning on or off
    error: null,        // why it could not be turned on
    timer: null,
    panelTimer: null,
    qr: '',             // the code drawn in Settings
    lastSent: null,     // the snapshot last published, as JSON
    notice: null,       // {text, at}: something a device asked for could not be done
};

function remoteInvoke(command, args) {
    return window.__TAURI__.core.invoke(command, args);
}

function remoteRunning() {
    return !!remoteState.status?.running;
}

// ---- What is on screen, for the device ----------------------------------------

function remoteSlide() {
    const live = state.liveSlide;
    if (live?.kind === 'bible') {
        const p = live.payload;
        const at = /^(\d+):(\d+)$/.exec(p.label || '');
        const verse = at ? Number(at[2]) : null;
        const following = verse != null ? p.verses?.[verse] : null;
        return {
            slide: {
                kind: 'bible', title: p.title || '', text: bibleTextPlain(p.text || ''),
                hasPrev: verse != null && verse > 1, hasNext: following != null,
            },
            next: following != null ? { label: `${at[1]}:${verse + 1}`, text: bibleTextPlain(following) } : null,
        };
    }
    if (live?.kind === 'message' && messageState.live) {
        const m = messageState.live;
        return {
            slide: {
                kind: 'message', title: m.work.title || '', sub: messageMetaLine(m.work), code: m.work.code,
                paragraphs: m.paragraphs.slice(m.screen.first, m.screen.last + 1)
                    .map(p => ({ number: p.number ?? null, text: p.text })),
                // It rolls: there is always somewhere to go until an end is reached.
                hasPrev: true, hasNext: true,
            },
            next: null,
        };
    }
    const song = state.currentSong;
    if (!live && song) {
        const verse = song.verses[state.currentVerseIndex];
        const following = buildNextPreviewPayload();
        return {
            slide: {
                kind: 'song', title: song.title || '', label: verse?.label || '', text: verse?.text || '',
                hasPrev: state.navPosition > 0, hasNext: state.navPosition < state.navigationOrder.length - 1,
            },
            next: following ? { label: following.label, text: following.text } : null,
        };
    }
    return { slide: { kind: 'none' }, next: null };
}

function remoteCollection() {
    const open = state.openCollection;
    if (!open) return null;
    return {
        id: open.id,
        name: open.name,
        pos: state.collectionPosition,
        hasPrev: collectionStepTarget(-1) !== -1,
        hasNext: collectionStepTarget(1) !== -1,
        entries: open.songs.map(entry => {
            const type = entry.item_type || 'song';
            const quote = type === 'message' ? collectionMessageQuote(entry) : null;
            return {
                id: entry.id,
                type,
                title: quote ? quote.title : entry.title,
                sub: type === 'song' ? (entry.author || '')
                    : type === 'bible' ? 'Scripture'
                    : quote ? quote.subtitle
                    : 'Holding slide',
            };
        }),
    };
}

function remoteSnapshot() {
    const song = state.currentSong;
    const notice = remoteState.notice && Date.now() - remoteState.notice.at < REMOTE_NOTICE_MS
        ? remoteState.notice : null;
    return {
        projectorOpen: state.projectorOpen,
        blank: state.isBlank,
        logo: state.showLogo,
        ...remoteSlide(),
        // The song that is open, whether or not it is what is on screen.
        song: song ? {
            id: song.id,
            title: song.title,
            number: song.song_number ?? null,
            key: song.musical_key ?? null,
            author: song.author ?? null,
            verses: song.verses.map(v => ({ label: v.label, text: v.text })),
            order: state.navigationOrder,
            pos: state.navPosition,
            onScreen: !state.liveSlide,
        } : null,
        collection: remoteCollection(),
        // The message library's tab name, if one is installed.
        messages: messageState.status?.installed
            ? { label: messageState.status.tab_label || MESSAGE_TAB_FALLBACK } : null,
        notice,
    };
}

function publishRemoteState() {
    if (!remoteRunning() || !window.__TAURI__) return;
    const snapshot = remoteSnapshot();
    const text = JSON.stringify(snapshot);
    if (text === remoteState.lastSent) return;
    remoteState.lastSent = text;
    remoteInvoke('remote_publish_state', { state: snapshot })
        .catch(e => console.error('remote state:', e));
}

function remoteNotice(text) {
    remoteState.notice = { text, at: Date.now() };
    updateStatus(`Remote: ${text}`);
}

// ---- What a device asks for ---------------------------------------------------

// Putting a song, a verse or a paragraph on screen takes the holding slide
// down, as choosing the next item of the order of service does.
function remoteLowerLogo() {
    if (!state.showLogo) return;
    state.showLogo = false;
    syncScreenStateButtons();
    sendLogoState();
}

function remoteGoToNavPosition(pos) {
    if (!state.currentSong || !Number.isInteger(pos)) return;
    if (pos < 0 || pos >= state.navigationOrder.length) return;
    state.navPosition = pos;
    state.currentVerseIndex = state.navigationOrder[pos];
    renderSongDisplay();
    sendToProjector();
}

// A song, from its first verse or from `verse` (its place among the song's
// verses, as the device lists them).
async function remoteProjectSong(id, verse) {
    if (!Number.isInteger(id)) return;
    remoteLowerLogo();
    if (!await loadSong(id)) {
        remoteNotice('that song could not be opened');
        return;
    }
    if (Number.isInteger(verse) && verse > 0) jumpToVerse(verse);
}

// Scripture, by its book's code, chapter and verse (from the device's own
// browsing), or as typed ("John 3:16", "ps 23"): the reference parser is
// here, in bible.js, so the text comes as it was typed.
async function remoteProjectScripture(action) {
    try {
        await ensureBibleBooks();
    } catch (e) {
        remoteNotice('the Bible could not be read');
        return;
    }
    let ref = null;
    if (typeof action.book === 'string') {
        const book = bibleState.books.find(b => b.code === action.book);
        const chapter = Number(action.chapter);
        if (book && Number.isInteger(chapter) && chapter >= 1 && chapter <= book.chapters) {
            ref = { book, chapter, verse: Number.isInteger(action.verse) ? action.verse : null };
        }
    } else if (typeof action.ref === 'string') {
        ref = parseReference(action.ref);
    }
    if (!ref) {
        remoteNotice(`no such passage: ${String(action.ref ?? '').slice(0, 60) || 'that reference'}`);
        return;
    }
    remoteLowerLogo();
    await lookupAndProjectReference({ book: ref.book, chapter: ref.chapter, verse: ref.verse || 1 });
    const shown = state.liveSlide?.kind === 'bible'
        && state.liveSlide.payload.title === `${ref.book.name} ${ref.chapter}:${ref.verse || 1}`;
    if (!shown) remoteNotice(`${ref.book.name} ${ref.chapter} has no verse ${ref.verse || 1}`);
}

// A paragraph of a message, by the paragraph's id (as the device's search and
// reading give it), or the message's first.
async function remoteProjectMessage(code, paragraphId) {
    if (typeof code !== 'string' || !messageState.status?.installed) {
        remoteNotice('no message library is installed');
        return;
    }
    try {
        await ensureMessageCatalogue();
    } catch (e) {
        remoteNotice('the message library could not be read');
        return;
    }
    if (!await openMessage(code, { paragraphId: paragraphId ?? null })) return;
    const paragraphs = messageState.message?.paragraphs || [];
    if (!paragraphs.length) return;
    remoteLowerLogo();
    projectFromReader(Math.max(0, paragraphs.findIndex(p => p.id === paragraphId)));
}

async function remoteActivateEntry(collectionId, pos) {
    if (!Number.isInteger(collectionId) || !Number.isInteger(pos)) return;
    if (!sameCollectionId(state.openCollection?.id, collectionId)) {
        await openCollectionDetail(collectionId);
    }
    if (!sameCollectionId(state.openCollection?.id, collectionId)) {
        remoteNotice('that collection could not be opened');
        return;
    }
    await activateCollectionEntry(pos);
}

// Carry out what a paired device asked for. The back end has already checked
// the device and that the action is one of these; the values are checked here.
async function runRemoteAction(raw) {
    let action = raw;
    try { if (typeof action === 'string') action = JSON.parse(action); } catch (e) { return; }
    if (!action || typeof action !== 'object') return;
    const direction = action.dir === -1 ? -1 : 1;
    // As at the computer, all but blank and logo take over from Follow, and at
    // once: a passage or a sermon can take a moment to be read.
    if (action.action !== 'blank' && action.action !== 'logo') followTakeOver();
    try {
        switch (action.action) {
            // On or back, whatever is on screen: as the arrow keys.
            case 'step': stepLive(direction); break;
            // A message: a screenful.
            case 'screen': stepLive(direction, { screen: true }); break;
            // Set, not toggled: two taps that cross on the way must not undo each other.
            case 'blank': if (state.isBlank !== !!action.on) toggleBlank(); break;
            case 'logo': if (state.showLogo !== !!action.on) toggleLogo(); break;
            // A place in the open song's running order (verse, chorus, verse…).
            case 'nav': remoteGoToNavPosition(action.pos); break;
            case 'song': await remoteProjectSong(action.id, action.verse); break;
            case 'bible': await remoteProjectScripture(action); break;
            case 'message': await remoteProjectMessage(action.code, action.paragraph); break;
            // An item of a collection, or the next or previous of the open one.
            case 'entry': await remoteActivateEntry(action.collection, action.pos); break;
            case 'item': await navigateCollection(direction); break;
        }
    } catch (e) {
        console.error('remote action:', e);
    }
    publishRemoteState();
}

// One at a time, in the order they came: "project this song" and a Next
// tapped straight after it must not cross, or the Next would step the song
// that was on screen before. One that never finishes is given up on, so it
// cannot hold up the rest.
const REMOTE_ACTION_WAIT_MS = 5000;
let remoteQueue = Promise.resolve();
function queueRemoteAction(raw) {
    remoteQueue = remoteQueue.then(() => Promise.race([
        runRemoteAction(raw),
        new Promise(resolve => setTimeout(resolve, REMOTE_ACTION_WAIT_MS)),
    ]));
    return remoteQueue;
}

// ---- On and off ---------------------------------------------------------------

function remoteWatch(on) {
    clearInterval(remoteState.timer);
    remoteState.timer = on ? setInterval(publishRemoteState, REMOTE_PUBLISH_MS) : null;
    remoteState.lastSent = null;
    // The address changes with the Wi-Fi, so while the tab is looked at the
    // code is kept to the network the computer is on now.
    clearInterval(remoteState.panelTimer);
    remoteState.panelTimer = on ? setInterval(() => { if (remotePanelShown()) refreshRemotePanel(); }, REMOTE_PANEL_MS) : null;
    if (on) publishRemoteState();
}

function remotePanelShown() {
    return elements.settingsModal.classList.contains('active')
        && document.querySelector('.settings-panel[data-panel="remote"]').classList.contains('active');
}

async function setRemoteEnabled(on, { save = true } = {}) {
    if (!window.__TAURI__ || remoteState.busy) return;
    remoteState.busy = true;
    remoteState.error = null;
    renderRemotePanel();
    try {
        remoteState.status = await remoteInvoke(on ? 'remote_start' : 'remote_stop');
    } catch (e) {
        remoteState.status = { running: false };
        remoteState.error = String(e?.message || e || 'It could not be turned on');
    }
    remoteState.busy = false;
    remoteWatch(remoteRunning());
    if (save && state.settings) {
        state.settings.remote.enabled = remoteRunning();
        scheduleSaveSettings();
    }
    renderRemotePanel();
}

// The Settings tab: how many devices are paired may have changed since.
async function refreshRemotePanel() {
    renderRemotePanel();
    if (!window.__TAURI__ || remoteState.busy) return;
    const was = remoteRunning();
    try {
        remoteState.status = await remoteInvoke('remote_status');
    } catch (e) {
        console.error('remote status:', e);
    }
    if (remoteRunning() !== was) remoteWatch(remoteRunning());
    renderRemotePanel();
}

function renderRemotePanel() {
    const toggle = document.getElementById('setRemoteEnabled');
    const details = document.getElementById('remoteDetails');
    const hint = document.getElementById('remoteHint');
    if (!toggle || !details || !hint) return;
    const status = remoteState.status;
    const on = remoteRunning();
    // A port is open while it is on: the Settings button says so, wherever
    // the operator is.
    elements.settingsBtn.classList.toggle('remote-on', on);
    elements.settingsBtn.title = on ? 'Settings (\u2318,). Remote control is on' : 'Display settings (\u2318,)';
    toggle.checked = on;
    toggle.disabled = remoteState.busy || !window.__TAURI__;
    details.hidden = !on;
    if (remoteState.error) {
        hint.textContent = `Remote control could not be turned on: ${remoteState.error}`;
    } else if (!on) {
        hint.textContent = 'Off. Nothing on the network can reach HymnBeam.';
    } else if (!status.url) {
        hint.textContent = status.unreachable
            ? 'On, but no tablet or phone can reach this computer on the network it is on, as with some phone hotspots. Join another Wi-Fi, with the tablet on it too, and the code will appear here.'
            : 'On, but this computer is not on a network. Join the Wi-Fi the tablet is on, and the code will appear here.';
    } else {
        hint.textContent = 'On. Scan the code with the tablet’s camera, or open the address in its browser and type the PIN.';
    }
    if (!on) return;
    // Drawn again only when it is another code, not at every look.
    const qr = status.qr_svg || '';
    if (remoteState.qr !== qr) document.getElementById('remoteQr').innerHTML = remoteState.qr = qr;
    document.getElementById('remoteUrl').textContent = status.url || (status.unreachable ? 'None a tablet can reach' : 'No network');
    document.getElementById('remotePin').textContent = status.pin
        ? `${status.pin.slice(0, 3)} ${status.pin.slice(3)}` : '';
    const devices = status.devices || 0;
    document.getElementById('remoteDevices').textContent =
        devices === 0 ? 'No device paired yet' : devices === 1 ? '1 device paired' : `${devices} devices paired`;
}

function initRemote() {
    const toggle = document.getElementById('setRemoteEnabled');
    if (toggle) toggle.addEventListener('change', () => setRemoteEnabled(toggle.checked));
    renderRemotePanel();
    if (!window.__TAURI__) return;
    window.__TAURI__.event.listen('remote-action', (event) => queueRemoteAction(event.payload));
}

// Once the settings are read at start-up: on again if it was left on.
function resumeRemote() {
    if (state.settings?.remote?.enabled) setRemoteEnabled(true, { save: false });
}
