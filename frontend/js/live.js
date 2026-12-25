// What goes out to the screen: projector payloads and previews, opening the
// projector, blank / logo states, the alert banner, and verse navigation.
//
// One of several plain scripts that share a single global scope; index.html
// loads them in dependency order (see the <script> tags there).

// The projector payload for one place in a song's sung order. The projector
// window and the in-operator preview iframes all consume this — same shape, so
// any future projector-side field shows up in the previews for free.
function songSlidePayload({ song, order, pos }) {
    const verse = song.verses[order[pos]];
    return {
        text: verse?.text || '',
        label: verse?.label || '',
        isBlank: false,
        title: song.title,
        author: song.author,
        musical_key: song.musical_key,
        songId: song.id,
        songNumber: song.song_number || null,
        verses: song.verses.map(v => v.text),
        // Nav-position rather than verse-index so the audience-facing arrow
        // reflects "operator can advance to another slide" (which includes
        // chorus repeats), not just "there's a later verse in the song body".
        hasPrev: order.length > 0 && pos > 0,
        hasNext: order.length > 0 && pos < order.length - 1
    };
}

function openSongPlace() {
    return state.currentSong
        ? { song: state.currentSong, order: state.navigationOrder, pos: state.navPosition } : null;
}

// The song on screen and where it is: the open one, or a pinned one that
// another has been opened in front of. Null while scripture or a message is up.
function songOnScreen() {
    if (!state.liveSlide) return openSongPlace();
    return state.liveSlide.kind === 'song' ? state.liveSlide : null;
}

function buildProjectorPayload() {
    const place = openSongPlace();
    if (!place) return null;
    const payload = songSlidePayload(place);
    return state.isBlank ? { ...payload, text: '', isBlank: true } : payload;
}

// Payload for the slide the *next* advance will project. Returns null at the
// end of the song (nothing queued) or when there is no song to advance.
// Blanking the live screen doesn't change what's queued, so isBlank is ignored.
function buildNextPreviewPayload() {
    const place = openSongWaiting() ? songOnScreen() : (songOnScreen() || openSongPlace());
    if (!place || place.pos + 1 >= place.order.length) return null;
    return songSlidePayload({ ...place, pos: place.pos + 1 });
}

const BLANK_PREVIEW_MSG = { type: 'update-lyrics', text: '', label: '', isBlank: true,
    verses: [], hasPrev: false, hasNext: false };

// Sync the "Next" preview iframe with what the next advance will show. Shows an
// "End of song" placeholder when nothing is queued, and nothing when no song is
// loaded.
function updateNextPreview() {
    const frame = elements.nextPreviewFrame;
    const empty = elements.nextPreviewEmpty;
    if (!frame || !frame.contentWindow) return;
    const payload = buildNextPreviewPayload();
    if (!payload) {
        const atEnd = openSongWaiting() ? !!songOnScreen() : !!state.currentSong;
        empty.textContent = atEnd ? 'End of song' : '';
        empty.classList.toggle('visible', atEnd);
        frame.contentWindow.postMessage(BLANK_PREVIEW_MSG, '*');
        return;
    }
    empty.classList.remove('visible');
    frame.contentWindow.postMessage({ type: 'update-lyrics', ...payload }, '*');
}

// Sync the preview iframe. Always safe to call — no-op if the iframe isn't
// loaded yet or there's no current song. `updatePreview()` accepts an
// optional text arg for callers that still pass one; the arg is ignored
// because the iframe pulls everything from buildProjectorPayload(). The single
// choke point for both preview panes, so the Next pane updates in lockstep.
function updatePreview(_text) {
    if (!previewsEnabled()) return;   // previews are off — don't feed them
    const frame = elements.previewFrame;
    if (frame && frame.contentWindow) {
        // "On screen now" is what is on screen, not a song waiting its turn.
        const payload = openSongWaiting() ? liveSlidePayload() : buildProjectorPayload();
        frame.contentWindow.postMessage(
            payload ? { type: 'update-lyrics', ...payload } : BLANK_PREVIEW_MSG, '*');
    }
    updateNextPreview();
}

// The song's current verse goes on screen, replacing whatever Bible verse or
// message paragraph was live.
async function sendToProjector() {
    // Something else was up, so this is the operator putting the open song in
    // its place: a pin has done its work.
    if (state.liveSlide) setPinned(false);
    state.liveSlide = null;
    if (state.songWaiting) {
        state.songWaiting = false;
        renderSongDisplay();
    }
    updatePreview();
    await postToProjector(buildProjectorPayload());
}

// A Bible verse or message paragraph goes on screen. `previewFrame` is the
// preview pane of the view it was projected from.
//
// It is remembered so that blank, logo and the projector opening re-send it
// rather than the song, which would otherwise come back over it.
//
// Choosing a slide over a blank screen shows it, as it always has for Bible
// verses; `keepBlank` is for stepping on with the arrow keys, which, as with
// a song's verses, leaves a blank screen blank.
function sendSlideToProjector(kind, payload, previewFrame, { keepBlank = false } = {}) {
    // Scrolling or stepping what is pinned keeps the pin; putting another kind
    // of thing on screen in its place ends it.
    if (state.pinned && state.liveSlide?.kind !== kind) setPinned(false);
    state.liveSlide = { kind, payload, previewFrame };
    // The Blank button must agree with the screen, or the next Space would
    // seem to do nothing.
    if (state.isBlank && !keepBlank) {
        state.isBlank = false;
        syncScreenStateButtons();
    }
    postLiveSlide();
}

function liveSlidePayload() {
    const { payload } = state.liveSlide;
    return state.isBlank ? { ...payload, text: '', isBlank: true } : payload;
}

function postLiveSlide() {
    const { previewFrame } = state.liveSlide;
    const shown = liveSlidePayload();
    renderPinNotice();
    if (openSongWaiting()) updatePreview();
    if (previewsEnabled() && previewFrame && previewFrame.contentWindow) {
        previewFrame.contentWindow.postMessage({ type: 'update-lyrics', ...shown }, '*');
        // In the song view's pane (a collection's Bible entry), the Next pane
        // would still show the song's next verse.
        if (previewFrame === elements.previewFrame && !openSongWaiting()) clearNextPreview();
    }
    postToProjector(shown);
}

// Put whatever is live back on screen, after blank, logo or the projector
// opening changed what the screen should show.
function resendLive() {
    if (state.liveSlide) postLiveSlide();
    else sendToProjector();
}

async function postToProjector(payload) {
    if (!state.projectorOpen || !payload) return;
    try {
        if (window.__TAURI__) {
            await window.__TAURI__.core.invoke('send_to_projector', {
                event: 'update-lyrics',
                payload: JSON.stringify(payload)
            });
        }
    } catch (error) {
        console.error('Error sending to projector:', error);
    }

    if (!window.__TAURI__ && window.projectorWindow) {
        window.projectorWindow.postMessage({ type: 'update-lyrics', ...payload }, '*');
    }
}


// ----- Pin: keep what is on screen while other songs are opened -----
//
// Opening a song from the library normally puts it on screen at once. While
// the screen is pinned it opens in this window only: the pinned song (or
// scripture, or message) stays up, and the arrows, the digits and the remote
// go on stepping it. Choosing a verse of the new song puts that song on screen
// and ends the pin, as does projecting anything else on purpose (an item of
// the order of service, scripture, the remote's Project).

// True while the open song is not the one on screen because it was opened
// behind a pin.
function openSongWaiting() {
    return state.songWaiting && !!state.liveSlide && !!state.currentSong;
}

function setPinned(on) {
    state.pinned = on;
    elements.pinBtn.classList.toggle('active', on);
    elements.pinBtn.setAttribute('aria-pressed', String(on));
    renderPinNotice();
}

// Unpinning changes nothing on screen: it only lets the next song opened go up.
function togglePin() {
    if (!state.pinned && !state.liveSlide && !state.currentSong) {
        updateStatus('Nothing on screen to pin');
        return;
    }
    setPinned(!state.pinned);
}

// Keep the open song on screen in its own right, so another can be opened.
function holdOpenSong() {
    if (state.liveSlide || !state.currentSong) return;
    const place = openSongPlace();
    state.liveSlide = { kind: 'song', ...place, payload: songSlidePayload(place), previewFrame: null };
}

// Open a song without changing what is on screen. If it is the very song on
// screen, it is opened at the place it has reached.
function openSongBehindPin(song) {
    const shown = songOnScreen();
    const same = shown?.song.id === song.id;
    const before = same ? JSON.stringify(songSlidePayload(shown)) : null;
    if (same) state.liveSlide = null;
    else holdOpenSong();
    state.songWaiting = !same;
    state.currentSong = song;
    buildNavigationOrder();
    state.navPosition = same ? Math.max(0, Math.min(shown.pos, state.navigationOrder.length - 1)) : 0;
    state.currentVerseIndex = state.navigationOrder[state.navPosition] ?? 0;
    renderSongDisplay();
    // Its words may have been edited since they went up.
    if (same && JSON.stringify(songSlidePayload(openSongPlace())) !== before) sendToProjector();
}

// Go to a place in the song on screen, when that is not the open one. False
// when it is (or no song is on screen).
function goToLiveSongPosition(pos) {
    const live = state.liveSlide;
    if (live?.kind !== 'song') return false;
    if (Number.isInteger(pos) && pos >= 0 && pos < live.order.length && pos !== live.pos) {
        live.pos = pos;
        live.payload = songSlidePayload(live);
        postLiveSlide();
    }
    return true;
}

// Above the open song: that it is not what the room is looking at, and what is.
function renderPinNotice() {
    const waiting = openSongWaiting();
    elements.pinNotice.hidden = !waiting;
    if (!waiting) return;
    const { title, label } = state.liveSlide.payload;
    const what = state.liveSlide.kind === 'song' ? [title, label].filter(Boolean).join(' · ') : title;
    elements.pinNoticeText.textContent = `${state.pinned ? 'Pinned on screen' : 'Still on screen'}: ${what || ''}`;
}


// Single source of truth for the header button's label and icon, so the four
// places that can change projector state (open, close, the browser fallback,
// and the projector-closed event) can never disagree about what it says.
function setProjectorButton(open) {
    elements.projectorBtn.innerHTML = open
        ? `
            <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5">
                <path d="M5 5l10 10M15 5L5 15"/>
            </svg>
            Close Projector
        `
        : `
            <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5">
                <rect x="2" y="4" width="16" height="10" rx="1"/>
                <path d="M6 17h8"/>
                <path d="M10 14v3"/>
            </svg>
            Open Projector
        `;
}


async function toggleProjector() {
    try {
        if (window.__TAURI__) {
            if (state.projectorOpen) {
                await window.__TAURI__.core.invoke('close_projector_window');
                state.projectorOpen = false;
                setProjectorButton(false);
            } else {
                await window.__TAURI__.core.invoke('open_projector_window');
                state.projectorOpen = true;
                setProjectorButton(true);
                setTimeout(() => {
                    resendLive();
                    pushSettingsToProjector();
                    sendLogoState();
                    resendAlertState();
                }, 500);
            }
        } else if (state.projectorOpen && window.projectorWindow) {
            // Browser fallback (dev only — the shipped app always has Tauri).
            // This branch used to open unconditionally, so the toggle was
            // one-way outside Tauri.
            window.projectorWindow.close();
            window.projectorWindow = null;
            state.projectorOpen = false;
            setProjectorButton(false);
        } else {
            const projectorWindow = window.open('projector.html', 'projector',
                'width=1280,height=720,menubar=no,toolbar=no');
            if (projectorWindow) {
                state.projectorOpen = true;
                window.projectorWindow = projectorWindow;
                setProjectorButton(true);
            }
        }
    } catch (error) {
        console.error('Error toggling projector:', error);
    }
}


function toggleBlank() {
    state.isBlank = !state.isBlank;
    // Blank and logo are mutually exclusive projector states.
    if (state.isBlank && state.showLogo) state.showLogo = false;
    syncScreenStateButtons();
    updatePreview(state.currentSong?.verses[state.currentVerseIndex]?.text || '');
    resendLive();
    sendLogoState();
}

function toggleLogo() {
    state.showLogo = !state.showLogo;
    if (state.showLogo && state.isBlank) state.isBlank = false;
    syncScreenStateButtons();
    updatePreview();
    resendLive();
    sendLogoState();
}

function syncScreenStateButtons() {
    elements.blankBtn.classList.toggle('active', state.isBlank);
    elements.logoBtn.classList.toggle('active', state.showLogo);
    elements.blankBtn.setAttribute('aria-pressed', String(state.isBlank));
    elements.logoBtn.setAttribute('aria-pressed', String(state.showLogo));
}

// Logo is an independent overlay, sent on its own channel so it works with no
// song loaded (pre-service). Mirrors sendToProjector's live-preview + projector
// + browser-fallback fan-out, but only to the live preview (the Next pane keeps
// showing the queued verse).
function sendLogoState() {
    const image = state.settings?.logo?.image || null;
    const msg = { type: 'show-logo', show: state.showLogo, image };
    if (elements.previewFrame?.contentWindow) {
        elements.previewFrame.contentWindow.postMessage(msg, '*');
    }
    if (window.__TAURI__) {
        if (state.projectorOpen) {
            window.__TAURI__.core.invoke('send_to_projector', {
                event: 'show-logo',
                payload: JSON.stringify({ show: state.showLogo, image })
            }).catch(err => console.error('Failed to send logo state:', err));
        }
    } else if (window.projectorWindow) {
        window.projectorWindow.postMessage(msg, '*');
    }
}


// ----- Projector alert banner -----

const ALERT_RECENTS_KEY = 'hymnbeam.alertRecents';
let alertActive = false;
let alertTimer = null;
let currentAlertText = '';

// Re-assert the current alert to a freshly-opened projector / preview so it
// isn't lost when a window opens after the alert was raised.
function resendAlertState() {
    if (alertActive && currentAlertText) {
        sendAlert('show-alert', { text: currentAlertText });
    }
}

// Fan an alert event out to the live preview + real projector + browser
// fallback (same channels as the lyrics/logo transports).
function sendAlert(event, payload) {
    const msg = { type: event, ...payload };
    if (elements.previewFrame?.contentWindow) {
        elements.previewFrame.contentWindow.postMessage(msg, '*');
    }
    if (window.__TAURI__) {
        if (state.projectorOpen) {
            window.__TAURI__.core.invoke('send_to_projector', {
                event, payload: JSON.stringify(payload)
            }).catch(err => console.error('Failed to send alert:', err));
        }
    } else if (window.projectorWindow) {
        window.projectorWindow.postMessage(msg, '*');
    }
}

function updateAlertIndicator() {
    elements.alertBtn.classList.toggle('active', alertActive);
    elements.alertLiveDot.classList.toggle('visible', alertActive);
}

function showAlert() {
    const text = elements.alertInput.value.trim();
    if (!text) {
        elements.alertInput.focus();
        return;
    }
    clearTimeout(alertTimer);
    alertActive = true;
    currentAlertText = text;
    updateAlertIndicator();
    sendAlert('show-alert', { text });
    saveAlertRecent(text);

    // The operator owns the auto-clear timer so its "live" indicator stays
    // authoritative; when it fires it sends clear-alert to the projector.
    const seconds = parseInt(elements.alertAutoClear.value, 10) || 0;
    if (seconds > 0) {
        alertTimer = setTimeout(() => clearAlert(), seconds * 1000);
    }
    closeAlertPopover();
}

function clearAlert() {
    clearTimeout(alertTimer);
    alertTimer = null;
    if (!alertActive) return;
    alertActive = false;
    currentAlertText = '';
    updateAlertIndicator();
    sendAlert('clear-alert', {});
}

function toggleAlertPopover() {
    const open = elements.alertPopover.classList.toggle('open');
    if (open) {
        renderAlertRecents();
        elements.alertInput.focus();
    }
}

function closeAlertPopover() {
    elements.alertPopover.classList.remove('open');
}

function loadAlertRecents() {
    try {
        const raw = localStorage.getItem(ALERT_RECENTS_KEY);
        const arr = raw ? JSON.parse(raw) : [];
        return Array.isArray(arr) ? arr.filter(s => typeof s === 'string') : [];
    } catch (e) {
        return [];
    }
}

function saveAlertRecent(text) {
    // Most-recent-first, de-duplicated, capped at 6. Nursery alerts repeat.
    const recents = [text, ...loadAlertRecents().filter(t => t !== text)].slice(0, 6);
    try { localStorage.setItem(ALERT_RECENTS_KEY, JSON.stringify(recents)); }
    catch (e) { /* storage full/blocked — non-fatal */ }
    renderAlertRecents();
}

function renderAlertRecents() {
    const recents = loadAlertRecents();
    elements.alertRecents.innerHTML = recents
        .map(t => `<option value="${t.replace(/"/g, '&quot;')}"></option>`).join('');
}


// Step whatever is on screen on (1) or back (-1): a message rolls a few lines
// (`screen`: a screenful; `repeat`: the key is held), scripture goes to the
// next or previous verse of its chapter, and otherwise the song goes to its
// next or previous verse. The arrow keys and the remote control both come here.
function stepLive(direction, { screen = false, repeat = false } = {}) {
    if (stepLiveMessage(direction, { screen, repeat })) return;
    if (stepLiveBible(direction)) return;
    if (goToLiveSongPosition((state.liveSlide?.pos ?? 0) + direction)) return;
    navigateVerse(direction);
}


// 1–9 and 0: go to a verse by its number (`index` counts from 0), of whatever
// is on screen. Scripture goes to that verse of its chapter, and otherwise the
// song to that verse. A message has no verses to go to, and stays as it is: a
// stray digit must not take it off the screen for the song open behind it.
function jumpLive(index) {
    if (state.liveSlide?.kind === 'message') return;
    if (goToLiveBibleVerse(index + 1)) return;
    if (state.liveSlide?.kind === 'song') {
        goToLiveSongPosition(state.liveSlide.order.indexOf(index));
        return;
    }
    jumpToVerse(index);
}


function navigateVerse(direction) {
    if (!state.currentSong) return;

    const newNavPos = state.navPosition + direction;
    if (newNavPos >= 0 && newNavPos < state.navigationOrder.length) {
        state.navPosition = newNavPos;
        state.currentVerseIndex = state.navigationOrder[newNavPos];
        renderSongDisplay();
        sendToProjector();
    }
}


function jumpToVerse(index) {
    if (!state.currentSong) return;

    if (index >= 0 && index < state.currentSong.verses.length) {
        state.currentVerseIndex = index;
        const navPos = state.navigationOrder.indexOf(index);
        if (navPos !== -1) {
            state.navPosition = navPos;
        }
        renderSongDisplay();
        sendToProjector();
    }
}
