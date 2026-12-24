// Follow, the operator window's side: what a listening engine decides is
// carried out here, by the same functions the keyboard uses, and gives way to
// the operator. (Listening itself, and turning it off, is tested in
// src-tauri/src/follow.rs. The engine here is a stand-in.)
const { test, afterEach } = require('node:test');
const assert = require('node:assert/strict');
const { bootApp } = require('./helpers/boot');
const { songs, bible, amazingGrace, holyHolyHoly, sundayService, messageLibrary } = require('./helpers/fixtures');

let app;
afterEach(() => { app?.close(); listening = false; });

const DESK = { id: 'desk', name: 'Sound desk' };
let listening = false;
const engine = () => ({ engine: 'Stand-in', listening, microphones: [DESK] });
const commands = {
    follow_state: engine,
    follow_start: () => { listening = true; return engine(); },
    follow_stop: () => { listening = false; return null; },
};
const called = (cmd) => app.invokes.filter(i => i.cmd === cmd);
const status = () => app.$('#followStatus').textContent;
const hidden = (selector) => app.$(selector).classList.contains('hidden');
const sentCount = () => called('send_to_projector').filter(i => i.args.event === 'update-lyrics').length;
/** The engine decides, as the back end passes it on. */
const hear = async (song, verse, confidence = 0.95) => {
    await app.emit('follow-decision', { song_id: song?.id ?? null, verse_index: verse ?? null, confidence, heard: 'some words' });
    await app.settle(20);
};
/** The same, for a Bible verse: book code, chapter, verse. */
const read = async (book, chapter, verse) => {
    await app.emit('follow-decision', { song_id: null, verse_index: null, bible: { book, chapter, verse }, confidence: 1, heard: 'some words' });
    await app.settle(20);
};
const ask = async (action) => { await app.emit('remote-action', JSON.stringify(action)); await app.settle(20); };

async function boot(options = {}) {
    app = await bootApp({ songs, bible, collections: [sundayService], ...options, commands: { ...commands, ...options.commands } });
    await app.settle(20);
    await app.openProjector();
}

async function bootFollowing(options) {
    await boot(options);
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(status(), 'Follow: listening');
}

test('with no engine installed there is no sign of it, and it cannot be turned on', async () => {
    app = await bootApp({ songs, commands: { follow_state: () => ({ engine: null, listening: false, microphones: [] }) } });
    await app.settle(20);
    assert.equal(hidden('#followControls'), true);
    assert.equal(app.$('#followStatus').hidden, true);
    assert.equal(hidden('.settings-tab[data-tab="follow"]'), true);
    await app.eval('startFollowing()');
    assert.equal(called('follow_start').length, 0);
    await app.openProjector();
    await hear(amazingGrace, 0);
    assert.equal(app.state('currentSong'), null);
});

test('it is off until turned on, and a decision before that does nothing', async () => {
    await boot();
    assert.equal(hidden('#followControls'), false);
    assert.equal(status(), 'Follow: off');
    assert.equal(app.$('#followBtn').getAttribute('aria-pressed'), 'false');
    assert.equal(called('follow_start').length, 0);
    await hear(amazingGrace, 0);
    assert.equal(app.state('currentSong'), null);
});

test('left listening by a window that was reloaded, it is stopped, not taken up', async () => {
    listening = true;
    await boot();
    assert.equal(called('follow_stop').length, 1);
    assert.equal(status(), 'Follow: off');
});

test('the song and the verse go on screen together, and then keep up', async () => {
    await bootFollowing();
    const before = sentCount();
    await hear(holyHolyHoly, 1);
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(app.onScreen().label, 'Verse 2');
    assert.equal(sentCount(), before + 1, 'its first verse was not flashed up on the way');
    assert.equal(status(), 'Following Holy, Holy, Holy');
    assert.match(app.$('#followStatus').title, /some words/);
    await hear(holyHolyHoly, 2);
    assert.equal(app.onScreen().label, 'Verse 3');
    await hear(holyHolyHoly, 2);
    assert.equal(sentCount(), before + 2, 'the same again changes nothing');
    await hear(amazingGrace, 0);
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(status(), 'Following Amazing Grace');
});

test('a chorus is the next one round, so Next after taking over goes on from there', async () => {
    await bootFollowing();
    await hear(amazingGrace, 0);
    const order = app.state('navigationOrder');
    const chorus = order[1];
    const last = order.at(-2);                  // the last verse, before the closing chorus
    await hear(amazingGrace, last);
    await hear(amazingGrace, chorus);
    assert.equal(app.state('navPosition'), order.length - 1);
    assert.equal(app.onScreen().label, 'Chorus');
    await app.press('ArrowLeft');
    assert.equal(app.state('currentVerseIndex'), last);
});

test('when unsure it holds still, says so, and goes on when it is sure again', async () => {
    await bootFollowing();
    await hear(null, null, 0);
    assert.equal(status(), 'Follow: listening', 'nothing followed yet, so nothing held');
    await hear(holyHolyHoly, 1);
    const before = sentCount();
    for (const unsure of [[null, null, 0], [null, 2, 0.9], [holyHolyHoly, null], [holyHolyHoly, 99]]) {
        await hear(...unsure);
        assert.equal(status(), 'Follow: holding, unsure');
        assert.equal(app.onScreen().label, 'Verse 2');
    }
    assert.equal(sentCount(), before);
    await hear(holyHolyHoly, 2);
    assert.equal(app.onScreen().label, 'Verse 3');
    assert.equal(status(), 'Following Holy, Holy, Holy');
});

const takeOvers = {
    'an arrow key': () => app.press('ArrowRight'),
    'an arrow key with nowhere to go': () => app.press('ArrowLeft'),
    'a digit': () => app.press('2'),
    'a click on a verse': () => app.click('.verse-card[data-index="2"]'),
    'a click on the running order': () => app.click('.nav-flow-btn[data-nav-pos="1"]'),
    'a click on a song': () => app.click(`.song-item[data-id="${amazingGrace.id}"]`),
    'Escape': () => app.press('Escape'),
    'an item of the order of service': () => app.eval(`openCollectionDetail(${sundayService.id}).then(() => navigateCollection(1))`),
    'scripture': () => app.eval("remoteProjectScripture({ ref: 'John 3:16' })"),
    'the remote: Next': () => ask({ action: 'step', dir: 1 }),
    'the remote: a song': () => ask({ action: 'song', id: amazingGrace.id }),
};
for (const [name, act] of Object.entries(takeOvers)) {
    test(`taking over pauses it: ${name}`, async () => {
        await bootFollowing();
        await hear(holyHolyHoly, 0);
        await act();
        await app.settle(20);
        assert.equal(status(), 'Follow: paused by you');
        assert.equal(hidden('#followResumeBtn'), false);
        assert.equal(app.$('#followBtn').classList.contains('active'), false);
        const mine = sentCount();
        await hear(holyHolyHoly, 1);
        assert.equal(sentCount(), mine, 'the slide is the operator\'s');
        assert.equal(status(), 'Follow: paused by you');

        await app.click('#followResumeBtn');
        await app.settle(20);
        assert.equal(app.onScreen().title, 'Holy, Holy, Holy', 'one click, and it is where the singing is');
        assert.equal(app.onScreen().label, 'Verse 2');
        assert.equal(status(), 'Following Holy, Holy, Holy');
        assert.equal(hidden('#followResumeBtn'), true);
    });
}

test('opening the projector shows what is followed, and is not taking over', async () => {
    app = await bootApp({ songs, commands });
    await app.settle(20);
    await app.click('#followBtn');
    await hear(holyHolyHoly, 1);
    await app.openProjector();
    await app.sleep(600);                // it is sent what is live after 500 ms
    assert.equal(app.onScreen().label, 'Verse 2');
    assert.equal(status(), 'Following Holy, Holy, Holy');
});

test('a song still being read when the operator takes over does not come up', async () => {
    await bootFollowing();
    await app.openSong(amazingGrace.id);
    await app.click('#followResumeBtn');
    app.emit('follow-decision', { song_id: holyHolyHoly.id, verse_index: 1, confidence: 1, heard: '' });
    await app.press('ArrowRight');
    await app.settle(20);
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(app.onScreen().label, 'Chorus');
    assert.equal(status(), 'Follow: paused by you');
});

test('a blank screen stays blank while it follows behind, and comes back at the right verse', async () => {
    await bootFollowing();
    await hear(holyHolyHoly, 0);
    await app.press(' ');
    assert.equal(status(), 'Following Holy, Holy, Holy', 'blank chooses no slide, so it does not take over');
    for (const [song, verse] of [[holyHolyHoly, 1], [amazingGrace, 0], [holyHolyHoly, 2]]) {
        await hear(song, verse);
        assert.equal(app.state('isBlank'), true);
        assert.equal(app.onScreen().isBlank, true);
        assert.equal(app.onScreen().text, '');
    }
    await app.press(' ');
    assert.equal(app.onScreen().isBlank, false);
    assert.equal(app.onScreen().label, 'Verse 3');
});

test('the logo stays up while it follows behind', async () => {
    await bootFollowing();
    await app.press('l');
    const logos = () => called('send_to_projector').filter(i => i.args.event === 'show-logo');
    const before = logos().length;
    await hear(holyHolyHoly, 0);
    await hear(holyHolyHoly, 1);
    assert.equal(app.state('showLogo'), true);
    assert.equal(logos().length, before);
    assert.equal(status(), 'Following Holy, Holy, Holy');
});

test('turning it off stops the listening, and nothing after that is acted on', async () => {
    await bootFollowing();
    await hear(holyHolyHoly, 0);
    // One on its way as it is turned off, and one after.
    app.emit('follow-decision', { song_id: amazingGrace.id, verse_index: 0, confidence: 1, heard: '' });
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(listening, false);
    assert.equal(status(), 'Follow: off');
    await hear(holyHolyHoly, 2);
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(app.onScreen().label, 'Verse 1');
});

test('it can be turned off while paused, and is not paused when turned on again', async () => {
    await bootFollowing();
    await app.openSong(amazingGrace.id);
    assert.equal(status(), 'Follow: paused by you');
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(listening, false);
    assert.equal(hidden('#followResumeBtn'), true);
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(status(), 'Follow: listening');
});

test('turned off while the engine is still loading, it does not end up listening', async () => {
    let loaded;
    await boot({ commands: { follow_start: () => new Promise(resolve => { loaded = () => { listening = true; resolve(engine()); }; }) } });
    await app.click('#followBtn');
    assert.equal(status(), 'Follow: starting…');
    await app.click('#followBtn');
    loaded();
    await app.settle(20);
    assert.equal(listening, false);
    assert.equal(status(), 'Follow: off');
});

test('closing the projector stops the listening', async () => {
    await bootFollowing();
    await app.emit('projector-closed');
    await app.settle(20);
    assert.equal(listening, false);
    assert.equal(status(), 'Follow: off');
});

test('restoring a backup stops it: the engine knows the songs that were there before', async () => {
    await bootFollowing({ backups: [{ name: 'b.db', created_at_ms: 1794477330000, size_bytes: 1 }] });
    await app.eval("restoreBackup('b.db')");
    await app.settle(20);
    assert.equal(listening, false);
});

test('a decision for a deleted song is ignored', async () => {
    await bootFollowing();
    await hear(holyHolyHoly, 1);
    app.backend.songs = app.backend.songs.filter(s => s.id !== amazingGrace.id);
    const before = sentCount();
    await hear(amazingGrace, 0);
    assert.equal(sentCount(), before);
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(app.state('currentSong').id, holyHolyHoly.id);
    assert.equal(status(), 'Follow: holding, unsure');
    await hear(holyHolyHoly, 2);
    assert.equal(app.onScreen().label, 'Verse 3', 'and it goes on after');
});

test('if it cannot start, or stops by itself, the operator is told and it is shown off', async () => {
    await boot({ commands: { follow_start: () => { throw new Error('No listening engine is installed'); } } });
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(status(), 'Follow: off');
    assert.match(app.$('#toast').textContent, /could not be turned on: No listening engine is installed/);
    app.close();

    // An answer that does not say it is listening is not taken to mean it is.
    await boot({ commands: { follow_start: () => null } });
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(status(), 'Follow: off');
    app.close();

    await bootFollowing();
    await app.emit('follow-stopped', { reason: 'It was unplugged' });
    assert.equal(status(), 'Follow: off');
    assert.match(app.$('#toast').textContent, /Follow stopped: It was unplugged/);
});

test('the open order of service is what the engine is told to expect, and it moves on with the singing', async () => {
    await boot();
    await app.eval(`openCollectionDetail(${sundayService.id})`);
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(called('follow_start').at(-1).args.collection, sundayService.id);
    const at = sundayService.songs.findIndex(e => e.song_id === holyHolyHoly.id);
    await hear(holyHolyHoly, 0);
    assert.equal(app.state('collectionPosition'), at);
});

test('the microphone is chosen in Settings, which says where the sound goes', async () => {
    await bootFollowing();
    assert.deepEqual(called('follow_start').at(-1).args, { microphone: null, collection: null });
    await app.openSong(amazingGrace.id);        // paused, and to stay so
    await app.click('#settingsBtn');
    await app.click('.settings-tab[data-tab="follow"]');
    await app.settle(20);
    const panel = app.$('.settings-panel[data-panel="follow"]');
    assert.match(panel.textContent.replace(/\s+/g, ' '), /sound never leaves this computer, and it is not recorded or saved/);
    const select = app.$('#setFollowMicrophone');
    assert.deepEqual([...select.options].map(o => o.value), ['', 'desk']);
    select.value = 'desk';
    select.dispatchEvent(new app.window.Event('change'));
    await app.sleep(300);                // the save waits 250 ms
    assert.equal(app.sent('PUT /settings').at(-1).follow.microphone, 'desk');
    assert.equal(called('follow_stop').length, 1);
    assert.deepEqual(called('follow_start').at(-1).args, { microphone: 'desk', collection: null });
    assert.equal(status(), 'Follow: paused by you');

    await app.click('#settingsResetBtn');
    assert.equal(app.state('settings.follow.microphone'), 'desk');
});

test('a chosen microphone that is not connected is shown as such, and being on is never remembered', async () => {
    await boot({ settings: { follow: { microphone: 'gone', on: true } } });
    assert.equal(called('follow_start').length, 0);
    await app.click('#settingsBtn');
    await app.click('.settings-tab[data-tab="follow"]');
    await app.settle(20);
    assert.equal(app.$('#setFollowMicrophone').value, 'gone');
    assert.match(app.$('#setFollowMicrophone').selectedOptions[0].textContent, /not connected/);
});

const shownView = () => ['songDisplay', 'bibleDisplay', 'messageDisplay', 'contentPlaceholder'].filter(id => !app.document.getElementById(id).hidden);

test('looking up scripture, the operator is left there while the slides go on', async () => {
    await bootFollowing();
    await hear(holyHolyHoly, 0);
    assert.deepEqual(shownView(), ['songDisplay']);
    await app.click('#bibleTabBtn');
    await app.until(() => app.$('.bible-book-cell'), 'the book list');
    await app.click('.bible-book-cell[data-code="43N"]');
    await app.click('.bible-chapter-cell[data-chapter="3"]');
    await app.until(() => app.$('#bibleVerseGrid .verse-card'), 'the chapter to load');
    assert.deepEqual(shownView(), ['bibleDisplay']);

    // The next verse, and another song.
    for (const [song, verse, label] of [[holyHolyHoly, 1, 'Verse 2'], [amazingGrace, 0, 'Verse 1']]) {
        await hear(song, verse);
        assert.equal(app.onScreen().title, song.title);
        assert.equal(app.onScreen().label, label);
        assert.deepEqual(shownView(), ['bibleDisplay']);
        assert.equal(app.$('#bibleTabBtn').classList.contains('active'), true);
    }
    assert.equal(status(), 'Following Amazing Grace');

    // Back at the library, there is the song, and it is followed still.
    await app.click('#libraryTabBtn');
    assert.deepEqual(shownView(), ['songDisplay']);
    assert.equal(app.$('#displayTitle').textContent.includes('Amazing Grace'), true);
    assert.equal(status(), 'Following Amazing Grace');

    // The arrow keys are the operator's own doing, and show the song as ever.
    await app.click('#bibleTabBtn');
    await app.press('ArrowRight');
    assert.equal(app.onScreen().label, 'Chorus');
    assert.equal(status(), 'Follow: paused by you');
});

test('reading a message, or in Settings, the operator is left there too', async () => {
    await bootFollowing({ messages: messageLibrary });
    await hear(holyHolyHoly, 0);
    await app.eval("openMessage('58-0105M')");
    await app.settle(20);
    assert.deepEqual(shownView(), ['messageDisplay']);
    await app.click('#settingsBtn');
    await hear(holyHolyHoly, 1);
    await hear(amazingGrace, 0);
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.deepEqual(shownView(), ['messageDisplay']);
    assert.equal(app.$('#settingsModal').classList.contains('active'), true);
});

test('on a computer that cannot run the engine, Settings says why, and there is no button', async () => {
    await boot({ commands: { follow_state: () => ({ engine: null, unavailable: 'This computer is too old', listening: false, microphones: [] }) } });
    assert.equal(hidden('#followControls'), true);
    assert.equal(hidden('.settings-tab[data-tab="follow"]'), false);
    await app.click('#settingsBtn');
    await app.click('.settings-tab[data-tab="follow"]');
    await app.settle(20);
    assert.equal(app.$('#followUnavailable').textContent, 'This computer is too old');
    assert.equal(app.$('#followChoices').hidden, true);
});

test('a microphone that gives no sound at all is said in the status bar, until sound comes', async () => {
    await bootFollowing();
    await app.emit('follow-sound', { sound: false });
    assert.equal(status(), 'Follow: no sound from the microphone');
    assert.match(app.$('#followStatus').title, /privacy settings/);
    // Unsure decisions keep coming, and do not hide it.
    await hear(null, null);
    assert.equal(status(), 'Follow: no sound from the microphone');
    await app.press('ArrowRight');
    assert.equal(status(), 'Follow: paused by you');
    await app.click('#followResumeBtn');
    await app.emit('follow-sound', { sound: true });
    assert.equal(status(), 'Follow: listening');

    // It is not left over for the next time.
    await app.emit('follow-sound', { sound: false });
    await app.click('#followBtn');
    assert.equal(status(), 'Follow: off');
    await app.emit('follow-sound', { sound: false });
    assert.equal(status(), 'Follow: off');
    await app.click('#followBtn');
    await app.settle(20);
    assert.equal(status(), 'Follow: listening');
});

// ---- Bible verses ---------------------------------------------------------------

const sentSlides = () => called('send_to_projector').filter(i => i.args.event === 'update-lyrics').map(i => JSON.parse(i.args.payload));

test('a verse read goes on screen as the Bible view would show it, and moves on with the reader', async () => {
    await bootFollowing();
    await app.eval("lookupAndProjectReference({ book: { code: '19O', name: 'Psalms' }, chapter: 23, verse: 1 })");
    const own = sentSlides().at(-1);
    await app.click('#followResumeBtn');
    await hear(holyHolyHoly, 1);
    await app.click('#libraryTabBtn');
    assert.deepEqual(shownView(), ['songDisplay']);

    await read('19O', 23, 1);
    assert.deepEqual(sentSlides().at(-1), own, 'the very slide the operator would have shown');
    assert.deepEqual(shownView(), ['bibleDisplay']);
    assert.equal(app.$('#bibleDisplayTitle').textContent, 'Psalms 23:1');
    assert.equal(app.$('#libraryTabBtn').classList.contains('active'), true, 'the side bar is left alone');
    assert.equal(status(), 'Following Psalms 23:1');

    const before = sentCount();
    await read('19O', 23, 1);
    assert.equal(sentCount(), before, 'the same again changes nothing');
    await read('19O', 23, 2);
    assert.equal(app.onScreen().title, 'Psalms 23:2');
    assert.equal(app.$('#bibleVerseGrid .active').dataset.verse, '2');
    await read('43N', 3, 16);
    assert.equal(app.onScreen().text, 'For God so loved the world');
    assert.equal(sentCount(), before + 2);

    // Nobody reads any more: it stays. Then they sing, and the song takes over,
    // even at the slide it was at before.
    await hear(null, null, 0);
    assert.equal(status(), 'Follow: holding, unsure');
    assert.equal(app.onScreen().title, 'John 3:16');
    await hear(holyHolyHoly, 1);
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(app.onScreen().label, 'Verse 2');
    assert.deepEqual(shownView(), ['songDisplay']);
    await read('43N', 3, 17);
    await hear(amazingGrace, 0);
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.deepEqual(shownView(), ['songDisplay']);
});

test('taking over from a reading: the arrows step through the chapter, and Resume goes to the reader', async () => {
    await bootFollowing();
    await read('43N', 3, 16);
    await app.press('ArrowRight');
    assert.equal(app.onScreen().title, 'John 3:17');
    assert.equal(status(), 'Follow: paused by you');
    await read('43N', 3, 20);
    assert.equal(app.onScreen().title, 'John 3:17');
    await app.click('#followResumeBtn');
    await app.settle(20);
    assert.equal(app.onScreen().title, 'John 3:20');
    assert.equal(status(), 'Following John 3:20');
});

test('a chapter still being fetched when the operator takes over does not come up', async () => {
    await bootFollowing();
    await hear(holyHolyHoly, 0);
    app.emit('follow-decision', { song_id: null, verse_index: null, bible: { book: '43N', chapter: 3, verse: 16 }, confidence: 1, heard: '' });
    await app.press('ArrowRight');
    await app.settle(20);
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(status(), 'Follow: paused by you');
});

test('blank and logo stay up over a reading', async () => {
    await bootFollowing();
    await app.press(' ');
    await read('43N', 3, 16);
    assert.equal(app.state('isBlank'), true);
    assert.equal(app.onScreen().isBlank, true);
    assert.equal(app.onScreen().text, '');
    await app.press(' ');
    assert.equal(app.onScreen().text, 'For God so loved the world');
    await app.press('l');
    await read('43N', 3, 17);
    assert.equal(app.state('showLogo'), true);
    assert.equal(status(), 'Following John 3:17');
});

test('a verse that is not there is ignored', async () => {
    await bootFollowing();
    await hear(holyHolyHoly, 0);
    for (const at of [['43N', 3, 99], ['43N', 99, 1], ['99X', 1, 1]]) {
        await read(...at);
        assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
        assert.equal(status(), 'Follow: holding, unsure');
    }
});

test('an operator with a chapter or a message open is left there while the reading goes on', async () => {
    await bootFollowing({ messages: messageLibrary });
    await app.click('#bibleTabBtn');
    await app.until(() => app.$('.bible-book-cell'), 'the book list');
    await app.click('.bible-book-cell[data-code="43N"]');
    await app.click('.bible-chapter-cell[data-chapter="3"]');
    await app.until(() => app.$('#bibleVerseGrid .verse-card'), 'the chapter to load');
    await read('19O', 23, 2);
    assert.equal(app.onScreen().title, 'Psalms 23:2');
    assert.equal(app.$('#bibleDisplayTitle').textContent, 'John 3', 'theirs is still open');
    await read('43N', 3, 16);
    assert.equal(app.$('#bibleDisplayTitle').textContent, 'John 3:16', 'the reader has come to it');
    await hear(holyHolyHoly, 0);
    assert.deepEqual(shownView(), ['bibleDisplay'], 'they opened it, so a song does not close it');

    await app.eval("openMessage('58-0105M')");
    await app.settle(20);
    await read('19O', 23, 1);
    assert.equal(app.onScreen().title, 'Psalms 23:1');
    assert.deepEqual(shownView(), ['messageDisplay']);
    assert.equal(status(), 'Following Psalms 23:1');
    // Back from it, there is the reading.
    const before = sentCount();
    await app.click('#libraryTabBtn');
    assert.deepEqual(shownView(), ['bibleDisplay']);
    assert.equal(app.$('#bibleDisplayTitle').textContent, 'Psalms 23:1');
    assert.equal(sentCount(), before);
    await hear(holyHolyHoly, 0);
    assert.deepEqual(shownView(), ['songDisplay']);
});

test('a reading in the order of service moves it on', async () => {
    await boot();
    await app.eval(`openCollectionDetail(${sundayService.id})`);
    await app.settle(20);
    await app.click('#followBtn');
    await app.settle(20);
    await hear(holyHolyHoly, 0);
    await read('43N', 3, 15);
    assert.equal(app.state('collectionPosition'), 0, 'not come to it yet');
    await read('43N', 3, 17);
    assert.equal(app.state('collectionPosition'), 1);
});

test('Bible verses can be switched off in Settings, at once', async () => {
    await bootFollowing();
    await hear(holyHolyHoly, 0);
    await app.click('#settingsBtn');
    await app.click('.settings-tab[data-tab="follow"]');
    await app.settle(20);
    const box = app.$('#setFollowBible');
    assert.equal(box.checked, true);
    const turn = async (on) => {
        box.checked = on;
        box.dispatchEvent(new app.window.Event('change'));
        await app.sleep(300);                // the save waits 250 ms
        assert.equal(app.sent('PUT /settings').at(-1).follow.bible, on);
    };
    await turn(false);
    await read('43N', 3, 16);
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    await turn(true);
    assert.equal(app.onScreen().title, 'John 3:16');
    await turn(false);
    await app.click('#settingsResetBtn');
    assert.equal(app.state('settings.follow.bible'), false);
    app.close();
    await boot({ settings: { follow: { microphone: 'desk', bible: false } } });
    assert.equal(app.state('settings.follow.bible'), false);
    app.close();
    await boot({ settings: { follow: { microphone: 'desk' } } });
    assert.equal(app.state('settings.follow.bible'), true, 'on for those who never chose');
});
