// Remote control, the operator window's side: what a paired tablet asks for is
// carried out here, by the same functions the keyboard uses, and what is on
// screen is described back for the tablet to show. (The server between them
// is tested in src-tauri/src/remote.rs; the tablet's page in remote-page.test.js.)
const { test, afterEach } = require('node:test');
const assert = require('node:assert/strict');
const { bootApp } = require('./helpers/boot');
const { songs, bible, amazingGrace, holyHolyHoly, sundayService, messageLibrary } = require('./helpers/fixtures');

let app;
afterEach(() => { app?.close(); serverOn = false; });

const RUNNING = {
    running: true, port: 8790, url: 'http://192.168.1.20:8790/', pin: '123456',
    qr_svg: '<svg data-test="qr"></svg>', devices: 0,
};
const STOPPED = { running: false, port: null, url: null, pin: null, qr_svg: null, devices: 0 };
// A stand-in for the back end's side: on, off, and asked how things stand.
let serverOn = false;
const commands = {
    remote_start: () => { serverOn = true; return RUNNING; },
    remote_stop: () => { serverOn = false; return STOPPED; },
    remote_status: () => (serverOn ? { ...RUNNING, devices: 1 } : STOPPED),
};
const called = (cmd) => app.invokes.filter(i => i.cmd === cmd);
/** What the tablet was last told is on screen. */
const told = () => called('remote_publish_state').at(-1)?.args.state;
/** A paired device asks for something, as the back end passes it on. */
const ask = async (action) => { await app.emit('remote-action', JSON.stringify(action)); await app.settle(20); };

async function bootWithRemote(options = {}) {
    app = await bootApp({ songs, bible, commands, settings: { remote: { enabled: true } }, ...options });
    await app.until(() => called('remote_start').length === 1, 'the remote to be turned on');
    await app.settle();
    await app.openProjector();
}

test('it is off until turned on: nothing is started and nothing is published', async () => {
    app = await bootApp({ songs, commands });
    await app.openSong(amazingGrace.id);
    await app.press('ArrowRight');
    await app.sleep(300);                // longer than the look for changes
    assert.equal(called('remote_start').length, 0);
    assert.equal(called('remote_publish_state').length, 0);
    assert.equal(app.state('settings.remote.enabled'), false);
});

test('turning it on in Settings shows the address, the PIN and the code, and remembers the choice', async () => {
    app = await bootApp({ songs, commands });
    await app.click('#settingsBtn');
    await app.click('.settings-tab[data-tab="remote"]');
    assert.equal(app.$('#remoteDetails').hidden, true);
    assert.match(app.$('#remoteHint').textContent, /^Off\./);
    assert.equal(app.$('.settings-body').classList.contains('library-mode'), true, 'no projector preview on this tab');

    await app.check('#setRemoteEnabled', true);
    await app.settle(20);
    assert.equal(called('remote_start').length, 1);
    assert.equal(app.$('#remoteDetails').hidden, false);
    assert.equal(app.$('#remoteUrl').textContent, 'http://192.168.1.20:8790/');
    assert.equal(app.$('#remotePin').textContent, '123 456');
    assert.ok(app.$('#remoteQr svg[data-test="qr"]'));
    assert.equal(app.$('#remoteDevices').textContent, 'No device paired yet');
    await app.sleep(300);                // the save waits 250 ms
    assert.equal(app.sent('PUT /settings').at(-1).remote.enabled, true);

    // Coming back to the tab asks afresh: a tablet has paired since.
    await app.click('.settings-tab[data-tab="typography"]');
    await app.click('.settings-tab[data-tab="remote"]');
    await app.settle(20);
    assert.equal(app.$('#remoteDevices').textContent, '1 device paired');

    await app.check('#setRemoteEnabled', false);
    await app.settle(20);
    assert.equal(called('remote_stop').length, 1);
    assert.equal(app.$('#remoteDetails').hidden, true);
    await app.sleep(300);
    assert.equal(app.sent('PUT /settings').at(-1).remote.enabled, false);
});

test('a network no tablet can reach this computer on is said so, and the code appears on another', async () => {
    let now = { ...RUNNING, url: null, unreachable: true, qr_svg: null };
    app = await bootApp({ songs, commands: { ...commands, remote_start: () => { serverOn = true; return now; }, remote_status: () => now } });
    await app.click('#settingsBtn');
    await app.click('.settings-tab[data-tab="remote"]');
    await app.check('#setRemoteEnabled', true);
    await app.settle(20);
    assert.match(app.$('#remoteHint').textContent, /^On, but no tablet or phone can reach this computer/);
    assert.equal(app.$('#remoteUrl').textContent, 'None a tablet can reach');
    assert.equal(app.$('#remoteQr').innerHTML, '');

    now = { ...now, unreachable: false };
    await app.until(() => /not on a network/.test(app.$('#remoteHint').textContent), 'the Wi-Fi to be left', 4000);
    now = RUNNING;
    await app.until(() => app.$('#remoteUrl').textContent === RUNNING.url, 'the new address, without a tap', 4000);
    assert.ok(app.$('#remoteQr [data-test="qr"]'));
    assert.match(app.$('#remoteHint').textContent, /^On\. Scan the code/);
    assert.equal(called('remote_start').length, 1, 'without being turned off and on, which would forget every device');
});

test('the address is not looked at again with the tab out of sight', async () => {
    await bootWithRemote();
    await app.sleep(2300);
    assert.equal(called('remote_status').length, 0);
});

test('left on, it is on again at the next start, and Reset to defaults leaves it on', async () => {
    await bootWithRemote();
    assert.equal(called('remote_start').length, 1);
    await app.click('#settingsBtn');
    await app.click('#settingsResetBtn');
    assert.equal(app.state('settings.remote.enabled'), true);
});

test('if it cannot be turned on, Settings says why and the choice is not kept', async () => {
    app = await bootApp({ songs, commands: { ...commands, remote_start: () => { throw new Error('Could not open port 8790'); } } });
    await app.click('#settingsBtn');
    await app.click('.settings-tab[data-tab="remote"]');
    await app.check('#setRemoteEnabled', true);
    await app.settle(20);
    assert.match(app.$('#remoteHint').textContent, /could not be turned on: Could not open port 8790/);
    assert.equal(app.$('#setRemoteEnabled').checked, false);
    assert.equal(app.state('settings.remote.enabled'), false);
});

test('the tablet is told what is on screen and what comes next', async () => {
    await bootWithRemote();
    await app.openSong(amazingGrace.id);
    await app.sleep(300);
    let s = told();
    assert.equal(s.projectorOpen, true);
    assert.equal(s.blank, false);
    assert.deepEqual(s.slide, {
        kind: 'song', title: 'Amazing Grace', label: 'Verse 1', text: 'Amazing grace, how sweet the sound',
        hasPrev: false, hasNext: true,
    });
    assert.deepEqual(s.next, { label: 'Chorus', text: 'My chains are gone, I have been set free' });
    assert.equal(s.song.number, 12);
    assert.equal(s.song.key, 'G');
    assert.deepEqual(s.song.order, app.state('navigationOrder'));
    assert.equal(s.song.onScreen, true);

    // A change made at the computer reaches the tablet without being asked for.
    await app.press(' ');
    await app.sleep(300);
    assert.equal(told().blank, true);
});

test('Next and Back step whatever is on screen, as the arrow keys do', async () => {
    await bootWithRemote();
    await app.openSong(amazingGrace.id);
    await ask({ action: 'step', dir: 1 });
    assert.equal(app.onScreen().label, 'Chorus');
    assert.equal(told().slide.label, 'Chorus', 'told at once, not at the next look');
    await ask({ action: 'step', dir: -1 });
    assert.equal(app.onScreen().label, 'Verse 1');

    // With scripture on screen they step the scripture, not the song behind it.
    await ask({ action: 'bible', ref: 'John 3:16' });
    assert.equal(app.onScreen().title, 'John 3:16');
    await ask({ action: 'step', dir: 1 });
    assert.equal(app.onScreen().title, 'John 3:17');
    assert.deepEqual(told().slide, {
        kind: 'bible', title: 'John 3:17', text: 'John three verse 17', hasPrev: true, hasNext: true,
    });
    assert.deepEqual(told().next, { label: '3:18', text: 'John three verse 18' });
    assert.equal(told().song.onScreen, false);
});

test('a place in the song is gone to, and a song is projected from a chosen verse', async () => {
    await bootWithRemote();
    await ask({ action: 'song', id: holyHolyHoly.id });
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(app.onScreen().label, 'Verse 1');
    await ask({ action: 'nav', pos: 2 });
    assert.equal(app.onScreen().label, 'Verse 3');
    await ask({ action: 'nav', pos: 99 });
    assert.equal(app.onScreen().label, 'Verse 3', 'a place that is not there is ignored');

    await ask({ action: 'song', id: amazingGrace.id, verse: 2 });
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(app.onScreen().label, 'Verse 2');
    assert.equal(app.$('#songDisplay').hidden, false, 'the computer shows what the tablet chose');
});

test('blank and logo are set, not toggled, so a repeated tap cannot undo itself', async () => {
    await bootWithRemote();
    await app.openSong(amazingGrace.id);
    await ask({ action: 'blank', on: true });
    await ask({ action: 'blank', on: true });
    assert.equal(app.state('isBlank'), true);
    assert.equal(app.onScreen().isBlank, true);
    assert.equal(app.$('#blankBtn').classList.contains('active'), true);
    await ask({ action: 'blank', on: false });
    assert.equal(app.state('isBlank'), false);

    await ask({ action: 'logo', on: true });
    await ask({ action: 'logo', on: true });
    assert.equal(app.state('showLogo'), true);
    assert.equal(told().logo, true);
    // Choosing something to show takes the holding slide down.
    await ask({ action: 'song', id: holyHolyHoly.id });
    assert.equal(app.state('showLogo'), false);
    assert.equal(app.projected('show-logo').at(-1).show, false);
});

test('scripture comes by book, chapter and verse, or as typed; a passage that is not there is said so', async () => {
    await bootWithRemote();
    await ask({ action: 'bible', book: '19O', chapter: 23, verse: 2 });
    assert.equal(app.onScreen().isBible, true);
    assert.equal(app.onScreen().title, 'Psalms 23:2');

    await ask({ action: 'bible', ref: 'ps 23' });
    assert.equal(app.onScreen().title, 'Psalms 23:1', 'a chapter alone starts at its first verse');

    const sent = app.projected().length;
    await ask({ action: 'bible', ref: 'Hezekiah 4:2' });
    assert.equal(app.projected().length, sent, 'nothing was put on screen');
    assert.match(told().notice.text, /no such passage: Hezekiah 4:2/);
    assert.match(app.toast(), /^Remote: no such passage/);

    await ask({ action: 'bible', book: '19O', chapter: 23, verse: 40 });
    assert.match(told().notice.text, /Psalms 23 has no verse 40/);
    assert.equal(app.onScreen().title, 'Psalms 23:1');
});

test('an item of the order of service is projected, opening its collection on the computer', async () => {
    await bootWithRemote({ collections: [sundayService] });
    assert.equal(told().collection, null);
    await ask({ action: 'entry', collection: sundayService.id, pos: 1 });
    assert.equal(app.onScreen().title, 'John 3:16');
    assert.equal(app.state('openCollection').id, sundayService.id);
    assert.equal(app.state('collectionPosition'), 1);
    const c = told().collection;
    assert.equal(c.name, 'Sunday Morning');
    assert.equal(c.pos, 1);
    assert.deepEqual(c.entries.map(e => [e.type, e.title, e.sub]), [
        ['song', 'Holy, Holy, Holy', 'Reginald Heber'],
        ['bible', 'John 3:16', 'Scripture'],
        ['logo', 'Logo', 'Holding slide'],
        ['song', 'Amazing Grace', 'John Newton'],
    ]);

    await ask({ action: 'item', dir: 1 });
    assert.equal(app.state('collectionPosition'), 2);
    assert.equal(told().logo, true);
    await ask({ action: 'item', dir: -1 });
    await ask({ action: 'item', dir: -1 });
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
});

test('the tablet goes on from where an item was removed on the computer', async () => {
    await bootWithRemote({ collections: [sundayService] });
    await ask({ action: 'entry', collection: sundayService.id, pos: 2 });
    await app.click('#collectionSongItems [data-entry-id="103"] .remove');
    await app.settle(30);
    await app.until(() => told().collection.entries.length === 3, 'the tablet to be told');
    assert.deepEqual([told().collection.pos, told().collection.hasPrev, told().collection.hasNext], [-1, true, true]);
    await ask({ action: 'item', dir: 1 });
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.deepEqual([told().collection.pos, told().collection.hasPrev, told().collection.hasNext], [2, true, false]);
});

test('a paragraph of a message is projected, and Next rolls it', async () => {
    await bootWithRemote({ messages: messageLibrary });
    await app.until(() => app.state('settings') && told()?.messages, 'the message library to be noticed');
    assert.deepEqual(told().messages, { label: 'The Test Tab' });

    await ask({ action: 'message', code: '58-0105M', paragraph: 2 });
    assert.equal(app.onScreen().mode, 'message');
    assert.equal(app.onScreen().title, 'Seeds In Winter');
    assert.equal(app.$('#messageDisplay').hidden, false);
    const slide = told().slide;
    assert.equal(slide.kind, 'message');
    assert.equal(slide.title, 'Seeds In Winter');
    assert.equal(slide.code, '58-0105M');
    // A message this short fits the screen whole, from its first paragraph.
    assert.deepEqual(slide.paragraphs.map(p => p.number), [1, 2, 3]);
    assert.match(slide.paragraphs[1].text, /^And the farmer waits/);
    assert.equal(told().next, null);

    // Next and Back roll the message (this one fits the screen, so it stays
    // where it is); they never bring back the song that was open before it.
    await ask({ action: 'song', id: amazingGrace.id });
    await ask({ action: 'message', code: '58-0105M', paragraph: 2 });
    await ask({ action: 'step', dir: 1 });
    await ask({ action: 'screen', dir: -1 });
    assert.equal(app.onScreen().mode, 'message');
    assert.equal(app.state('navPosition'), 0);
});

// Each is finished before the next is begun, however close together they come.
test('a song projected and Next tapped straight after it steps the new song, not the old', async () => {
    await bootWithRemote();
    await app.openSong(holyHolyHoly.id);
    const sent = [
        app.emit('remote-action', JSON.stringify({ action: 'song', id: amazingGrace.id })),
        app.emit('remote-action', JSON.stringify({ action: 'step', dir: 1 })),
        app.emit('remote-action', JSON.stringify({ action: 'step', dir: 1 })),
    ];
    await Promise.all(sent);
    await app.settle(20);
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(app.onScreen().label, 'Verse 2', 'two steps on from its first verse');
    assert.equal(app.projected().some(p => p.title === 'Holy, Holy, Holy' && p.label !== 'Verse 1'), false,
        'the song that was on screen was not stepped');
});

// The remote can open a song while a dialog stands on the computer.
test('a song opened from the tablet while "Delete?" is up is not the one deleted', async () => {
    await bootWithRemote();
    await app.openSong(holyHolyHoly.id);
    await app.click('#deleteSongBtn');
    assert.match(app.$('#confirmMessage').textContent, /Holy, Holy, Holy/);

    await ask({ action: 'song', id: amazingGrace.id });
    assert.equal(app.state('currentSong').id, amazingGrace.id);

    await app.click('#confirmDeleteBtn');
    await app.settle(30);
    assert.deepEqual(app.backend.songs.map(s => s.title).sort(), ['Amazing Grace', 'Blessed Assurance']);
    assert.equal(app.state('currentSong').id, amazingGrace.id, 'the song from the tablet is still open');
    assert.equal(app.onScreen().title, 'Amazing Grace');
});

test('what is not an action does nothing', async () => {
    await bootWithRemote();
    await app.openSong(amazingGrace.id);
    const sent = app.projected().length;
    await app.emit('remote-action', 'not json');
    await ask({ action: 'delete-song', id: amazingGrace.id });
    await ask({ action: 'song', id: 'DROP TABLE' });
    await ask({ action: 'entry', collection: 999, pos: 0 });
    await ask(null);
    assert.equal(app.projected().length, sent);
    assert.equal(app.backend.songs.length, songs.length);
    assert.deepEqual(app.pageErrors, []);
});
