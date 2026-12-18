// The status bar along the foot of the window: what the projector is showing,
// the app's version and, when there is one, an update to install.
//
// One of several plain scripts that share a single global scope; index.html
// loads them in dependency order (see the <script> tags there). It reads the
// same state the remote describes (remoteSlide in remote.js), so it is loaded
// after that.

const STATUS_BAR_MS = 400;
const statusBar = { version: '', timer: null, lastShowing: null, lastUpdate: null };

// What the audience sees, in a few words.
function statusBarShowing() {
    if (!state.projectorOpen) return 'Projector closed';
    if (state.isBlank) return 'Screen blanked';
    if (state.showLogo) return 'Holding slide';
    const { slide } = remoteSlide();
    if (slide.kind === 'song') {
        return [slide.title, slide.label].filter(Boolean).join(' · ');
    }
    if (slide.kind === 'bible') return slide.title;
    if (slide.kind === 'message') {
        const numbers = slide.paragraphs.map(p => p.number).filter(n => n != null);
        const where = numbers.length > 1 ? `¶${numbers[0]}–${numbers[numbers.length - 1]}`
            : numbers.length ? `¶${numbers[0]}` : '';
        return [slide.title, slide.code, where].filter(Boolean).join(' · ');
    }
    return 'Nothing on screen';
}

// The update, if any: only stages the operator could act on or wait for.
function statusBarUpdate() {
    const { stage, update } = updateFlow;
    const version = update?.version
        || (/Version (\S+) is available/.exec(updateFlow.message) || [])[1] || '';
    switch (stage) {
        case 'available':
        case 'manual': return version ? `Update available: ${version}` : 'Update available';
        case 'downloading': return 'Downloading update…';
        case 'installing': return 'Installing update…';
        case 'ready': return 'Update ready — restart to finish';
        default: return '';
    }
}

function renderStatusBar() {
    const showing = statusBarShowing();
    if (showing !== statusBar.lastShowing) {
        statusBar.lastShowing = showing;
        elements.statusBarShowing.textContent = showing;
        elements.statusBarShowing.title = showing;
        elements.statusBar.classList.toggle('is-live',
            state.projectorOpen && !state.isBlank && !state.showLogo && showing !== 'Nothing on screen');
    }
    const update = statusBarUpdate();
    if (update !== statusBar.lastUpdate) {
        statusBar.lastUpdate = update;
        elements.statusBarUpdate.textContent = update;
        elements.statusBarUpdate.hidden = !update;
    }
}

async function initStatusBar() {
    elements.statusBarUpdate.addEventListener('click', openAboutModal);
    statusBar.version = await getCurrentVersion();
    elements.statusBarVersion.textContent = statusBar.version ? `v${statusBar.version}` : '';
    renderStatusBar();
    // What is on screen changes from many places (keys, clicks, the remote);
    // reading it a few times a second is cheaper than hooking every one.
    clearInterval(statusBar.timer);
    statusBar.timer = setInterval(renderStatusBar, STATUS_BAR_MS);
}
