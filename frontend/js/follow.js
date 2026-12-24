// Follow: the slides keep up with the singing.
//
// A listening engine (see src-tauri/src/follow.rs) says where in which song
// the singing is, as `follow-decision` events, and they are carried out here
// by the functions the keyboard and mouse use. The operator comes first:
//
//   - it is off until it is turned on, and is never turned on by itself, not
//     even if it was on when the app was last closed;
//   - anything the operator does to the slides, by key, click or remote,
//     pauses it until they resume it (followTakeOver, called where those
//     things are done). Blank and logo are not that: they hide the slide
//     without choosing another, so following goes on behind them, and never
//     takes them down;
//   - when the engine is not sure, the slide stays where it is;
//   - only the slide moves. An operator looking up the next reading is left
//     there, and finds the song again when they come back from it.
//
// Without an engine (see follow.rs) there is no sign of any of this in the
// window.
//
// One of several plain scripts that share a single global scope; index.html
// loads them in dependency order (see the <script> tags there).

const followState = {
    engine: null,           // the installed engine's name; null: there is none
    unavailable: null,      // why there is none, if this computer cannot run the one that is there
    microphones: [],        // [{id, name}]
    on: false,
    starting: false,        // on, but not listening yet
    paused: false,          // on, but the operator has taken over
    standing: 'listening',  // 'listening' (nothing recognised yet), 'following' or 'holding'
    title: '',              // the song followed
    silent: false,          // on, but the microphone gives nothing at all
    last: null,             // the latest decision: it stands until the next
    run: 0,                 // counts each turning on and off, to tell an old answer from a new
};

function followInvoke(command, args) {
    return window.__TAURI__.core.invoke(command, args);
}

// ---- Taking over ----------------------------------------------------------------

// The operator has done something to the slides: they are theirs until Resume.
// The engine goes on listening, so that it knows the place when they do.
function followTakeOver() {
    if (!followState.on || followState.paused) return;
    followState.paused = true;
    renderFollow();
}

// Straight to where the singing is now, if that is known.
async function resumeFollowing() {
    if (!followState.on || !followState.paused) return;
    followState.paused = false;
    renderFollow();
    if (followState.last) await followDecision(followState.last);
}

// ---- Decisions ------------------------------------------------------------------

function followHold() {
    // Nothing to hold on to until something has been followed.
    if (followState.standing === 'following') followState.standing = 'holding';
    renderFollow();
}

async function followDecision(raw) {
    let decision = raw;
    try { if (typeof decision === 'string') decision = JSON.parse(decision); } catch (e) { return; }
    if (!followState.on || !decision || typeof decision !== 'object') return;
    followState.last = decision;
    if (followState.paused) return;
    // How sure is sure enough is the engine's to say: unsure, it names no song.
    const { song_id: songId, verse_index: verse } = decision;
    if (!Number.isInteger(songId) || !Number.isInteger(verse)) {
        followHold();
        return;
    }
    // Reading a song takes a moment. By then the operator may have taken over,
    // or a later decision come; and the song must have such a verse.
    const wanted = (song) => followState.on && !followState.paused
        && followState.last === decision && !!song.verses[verse];
    if (state.currentSong?.id === songId) {
        if (!wanted(state.currentSong)) { followHold(); return; }
        followToVerse(verse);
    } else if (await loadSong(songId, { verse, wanted, following: true })) {
        followCollection();
    } else {
        // Deleted since the engine read the library, or no such verse. If it
        // was overtaken instead, what overtook it has said how things stand.
        if (followState.last === decision) followHold();
        return;
    }
    followState.standing = 'following';
    followState.title = state.currentSong.title;
    renderFollow();
}

// A chorus comes round more than once in the running order. The next time
// round is the one meant, so that Next, once the operator takes over, goes on
// from the verse just sung and not from the first.
function followToVerse(verse) {
    if (!state.liveSlide && state.currentVerseIndex === verse) return;
    let pos = state.navigationOrder.indexOf(verse, state.navPosition);
    if (pos === -1) pos = state.navigationOrder.indexOf(verse);
    navigateVerse(pos - state.navPosition, { following: true });
}

// The order of service moves on with the singing, for the same reason: the
// next item is the one after this song.
function followCollection() {
    if (!state.openCollection) return;
    const isIt = (entry) => entry.song_id === state.currentSong.id;
    let pos = state.openCollection.songs.findIndex((entry, i) => i >= state.collectionPosition && isIt(entry));
    if (pos === -1) pos = state.openCollection.songs.findIndex(isIt);
    if (pos === -1) return;
    state.collectionPosition = pos;
    state.collectionGap = null;
    renderCollectionDetail();
}

// Back from the Bible or the messages, by the Library or Collections tab: the
// song followed is shown again. Without this only a click on a song would
// bring it back, and that takes over.
function followShowSong() {
    if (!followState.on || followState.paused || !state.currentSong || state.liveSlide) return;
    renderSongDisplay();
}

// ---- On and off -----------------------------------------------------------------

function followIsOff() {
    followState.run++;
    followState.on = followState.starting = followState.paused = false;
    followState.last = null;
    followState.silent = false;
    renderFollow();
}

async function startFollowing({ paused = false } = {}) {
    if (!followState.engine || followState.on) return;
    const run = ++followState.run;
    Object.assign(followState, { on: true, starting: true, paused, standing: 'listening', title: '', silent: false, last: null });
    renderFollow();
    let error = null;
    try {
        const status = await followInvoke('follow_start', {
            microphone: state.settings?.follow?.microphone || null,
            // The songs planned, which makes them likelier, but never certain.
            collection: state.openCollection?.id ?? null,
        });
        if (!status?.listening) error = 'the engine is not listening';
    } catch (e) {
        error = String(e?.message || e);
    }
    if (run !== followState.run) {
        // Turned off meanwhile, which may have reached the back end first.
        if (!followState.on && !error) await followStopListening();
        return;
    }
    if (error) {
        followIsOff();
        updateStatus(`Follow could not be turned on: ${error}`);
        return;
    }
    followState.starting = false;
    renderFollow();
}

async function followStopListening() {
    try {
        await followInvoke('follow_stop');
    } catch (e) {
        console.error('follow stop:', e);
        updateStatus('Follow could not be stopped. Quit HymnBeam to be sure it is not listening.');
    }
}

async function stopFollowing() {
    if (!followState.on) return;
    followIsOff();
    await followStopListening();
}

const FOLLOW_SILENT_HELP = 'The microphone gives no sound at all, which even a quiet room does. Is it muted, or is HymnBeam '
    + 'not allowed to use it (the system’s privacy settings)? Then turn Follow off and on again.';

// Not one sound since it was turned on: muted, or not allowed. Said in the
// status bar only, where it goes away by itself if sound does come.
function followSound(payload) {
    if (!followState.on) return;
    followState.silent = payload?.sound === false;
    renderFollow();
}

// The microphone was unplugged, or the engine failed.
function followStoppedItself(payload) {
    if (!followState.on) return;
    followIsOff();
    updateStatus(`Follow stopped: ${payload?.reason || 'the engine gave no reason'}`);
}

// ---- What the operator sees -------------------------------------------------------

function followStatusText() {
    if (!followState.on) return 'Follow: off';
    if (followState.paused) return 'Follow: paused by you';
    if (followState.starting) return 'Follow: starting…';
    if (followState.silent) return 'Follow: no sound from the microphone';
    if (followState.standing === 'following') return `Following ${followState.title}`;
    if (followState.standing === 'holding') return 'Follow: holding, unsure';
    return 'Follow: listening';
}

function renderFollow() {
    const { engine, unavailable, on, paused, silent, last } = followState;
    const present = !!engine;
    elements.followControls.classList.toggle('hidden', !present);
    elements.followControls.closest('.header').classList.toggle('has-follow', present);
    elements.followStatus.hidden = !present;
    document.querySelector('.settings-tab[data-tab="follow"]').classList.toggle('hidden', !present && !unavailable);
    if (!present) return;
    elements.followControls.classList.toggle('is-paused', on && paused);
    elements.followBtn.classList.toggle('active', on && !paused);
    elements.followBtn.setAttribute('aria-pressed', String(on));
    elements.followBtn.title = on
        ? 'Stop following and stop listening' : 'Follow the singing: listen, and keep the slides with it';
    elements.followResumeBtn.classList.toggle('hidden', !(on && paused));
    elements.followStatus.textContent = followStatusText();
    elements.followStatus.classList.toggle('is-paused', on && paused);
    elements.followStatus.title = !on ? 'Not listening'
        : silent && !paused ? FOLLOW_SILENT_HELP
        : paused ? 'You have the slides. Still listening, but nothing changes until you press Resume'
        : last?.heard ? `Heard: ${last.heard}` : '';
}

// ---- Settings: the microphone -------------------------------------------------------

async function readFollowState() {
    const status = await followInvoke('follow_state');
    followState.engine = status?.engine || null;
    followState.unavailable = status?.unavailable || null;
    followState.microphones = status?.microphones || [];
    return status;
}

function renderFollowPanel() {
    elements.followUnavailable.textContent = followState.unavailable || '';
    elements.followUnavailable.hidden = !followState.unavailable;
    elements.followChoices.hidden = !followState.engine;
    const chosen = state.settings?.follow?.microphone || '';
    const choices = [{ id: '', name: 'The one this computer is set to use' }, ...followState.microphones];
    if (!choices.some(m => m.id === chosen)) choices.push({ id: chosen, name: 'The one you chose (not connected)' });
    elements.setFollowMicrophone.innerHTML = '';
    for (const { id, name } of choices) {
        const option = document.createElement('option');
        option.value = id;
        option.textContent = name;
        elements.setFollowMicrophone.appendChild(option);
    }
    elements.setFollowMicrophone.value = chosen;
}

// The Settings tab: a microphone may have been plugged in since.
async function refreshFollowPanel() {
    renderFollowPanel();
    try {
        await readFollowState();
    } catch (e) {
        console.error('follow state:', e);
    }
    renderFollowPanel();
}

async function chooseFollowMicrophone(id) {
    state.settings.follow.microphone = id || null;
    scheduleSaveSettings();
    if (!followState.on) return;
    // Taken over before is taken over still.
    const { paused } = followState;
    await stopFollowing();
    await startFollowing({ paused });
}

async function initFollow() {
    elements.followBtn.addEventListener('click', () => (followState.on ? stopFollowing() : startFollowing()));
    elements.followResumeBtn.addEventListener('click', resumeFollowing);
    elements.setFollowMicrophone.addEventListener('change', () => chooseFollowMicrophone(elements.setFollowMicrophone.value));
    renderFollow();
    if (!window.__TAURI__) return;
    window.__TAURI__.event.listen('follow-decision', (event) => followDecision(event.payload));
    window.__TAURI__.event.listen('follow-sound', (event) => followSound(event.payload));
    window.__TAURI__.event.listen('follow-stopped', (event) => followStoppedItself(event.payload));
    try {
        const status = await readFollowState();
        // This window has only just opened, and nobody has turned it on here.
        if (status?.listening) await followStopListening();
    } catch (e) {
        console.error('follow state:', e);
    }
    renderFollow();
}
