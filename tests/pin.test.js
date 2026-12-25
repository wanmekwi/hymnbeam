// Pinning the screen: other songs can be opened without changing what is up.
const { test, afterEach } = require('node:test');
const assert = require('node:assert/strict');
const { bootApp } = require('./helpers/boot');
const { songs, bible, amazingGrace, holyHolyHoly, sundayService, messageLibrary } = require('./helpers/fixtures');

let app;
afterEach(() => app?.close());

const status = () => app.eval('statusBarShowing()');
const pinned = () => app.$('#pinBtn').getAttribute('aria-pressed') === 'true';
const notice = () => app.$('#pinNotice').hidden ? null : app.$('#pinNoticeText').textContent;
const remote = () => app.eval('JSON.parse(JSON.stringify(remoteSnapshot()))');

// Amazing Grace pinned at its chorus, with Holy, Holy, Holy opened behind it.
async function pinAndBrowse() {
    app = await bootApp({ songs, bible });
    await app.openSong(amazingGrace.id);
    await app.openProjector();
    await app.press('ArrowRight');
    await app.press('k');
    await app.openSong(holyHolyHoly.id);
}

test('a pinned verse stays on screen while another song is opened', async () => {
    await pinAndBrowse();
    assert.equal(app.$('#displayTitle').textContent, '#3  Holy, Holy, Holy', 'the new song is open');
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(app.onScreen().label, 'Chorus');
    assert.equal(status(), 'Amazing Grace · Chorus');
    assert.equal(remote().slide.title, 'Amazing Grace');
    assert.equal(remote().next.label, 'Verse 2');
    assert.equal(remote().song.id, amazingGrace.id);
    assert.equal(notice(), 'Pinned on screen: Amazing Grace · Chorus');
    assert.equal(app.$('.verse-card.active'), null, 'nothing of the new song is marked as on screen');
});

test('the arrows, digits and remote step the pinned song, not the open one', async () => {
    await pinAndBrowse();
    await app.press('ArrowRight');
    assert.equal(app.onScreen().text, amazingGrace.verses[2].text);
    assert.equal(notice(), 'Pinned on screen: Amazing Grace · Verse 2');
    await app.press('4');
    assert.equal(app.onScreen().text, amazingGrace.verses[3].text);
    app.eval('remoteGoToNavPosition(0)');
    assert.equal(app.onScreen().text, amazingGrace.verses[0].text);
    await app.press('ArrowLeft');
    assert.equal(app.onScreen().text, amazingGrace.verses[0].text, 'stops at the start');
    assert.equal(app.state('currentSong').id, holyHolyHoly.id);
    assert.equal(pinned(), true);
});

test('choosing a verse of the new song puts it up and ends the pin', async () => {
    await pinAndBrowse();
    await app.click(app.$$('.verse-card')[1]);
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(app.onScreen().label, 'Verse 2');
    assert.equal(pinned(), false);
    assert.equal(notice(), null);
    assert.equal(app.$('.verse-card.active .verse-card-label').textContent, 'Verse 2');
    await app.press('ArrowRight');
    assert.equal(app.onScreen().label, 'Verse 3');
});

test('"Show this song" puts the new song up from its start', async () => {
    await pinAndBrowse();
    await app.click('#pinNoticeShowBtn');
    assert.equal(app.onScreen().title, 'Holy, Holy, Holy');
    assert.equal(app.onScreen().label, 'Verse 1');
    assert.equal(pinned(), false);
    assert.equal(app.$$('.verse-card.active').length, 1);
});

test('unpinning leaves the screen alone; the next song opened goes up', async () => {
    await pinAndBrowse();
    await app.press('k');
    assert.equal(pinned(), false);
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(notice(), 'Still on screen: Amazing Grace · Chorus');
    await app.openSong(3);
    assert.equal(app.onScreen().title, 'Blessed Assurance');
    assert.equal(notice(), null);
});

test('going back to the pinned song finds it where it was', async () => {
    await pinAndBrowse();
    await app.press('ArrowRight');
    await app.press('ArrowRight');              // the second chorus
    await app.openSong(amazingGrace.id);
    assert.equal(app.state('navPosition'), 3);
    assert.equal(app.onScreen().label, 'Chorus');
    assert.equal(pinned(), true);
    await app.press('ArrowRight');
    assert.equal(app.onScreen().label, 'Verse 3');
});

test('blanking and unblanking bring back the pinned song', async () => {
    await pinAndBrowse();
    await app.press(' ');
    assert.equal(app.onScreen().isBlank, true);
    await app.press(' ');
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(app.onScreen().text, amazingGrace.verses[1].text);
});

test('Escape closes the open song and keeps the pinned one', async () => {
    app = await bootApp({ songs });
    await app.openSong(amazingGrace.id);
    await app.openProjector();
    await app.press('k');
    await app.press('Escape');
    assert.equal(app.state('currentSong'), null);
    await app.press('ArrowRight');
    assert.equal(app.onScreen().title, 'Amazing Grace');
    assert.equal(app.onScreen().label, 'Chorus');
    assert.equal(pinned(), true);
});

test('reading the open song again after an edit does not put it on screen', async () => {
    await pinAndBrowse();
    await app.eval(`loadSong(${holyHolyHoly.id}, { reload: true })`);
    assert.equal(app.onScreen().title, 'Amazing Grace');
    await app.press('k');
    await app.eval(`loadSong(${holyHolyHoly.id}, { reload: true })`);
    assert.equal(app.onScreen().title, 'Amazing Grace', 'nor once unpinned');
});

test('a song projected from the remote ends the pin', async () => {
    await pinAndBrowse();
    await app.eval('remoteProjectSong(3)');
    assert.equal(app.onScreen().title, 'Blessed Assurance');
    assert.equal(pinned(), false);
});

test('scripture can be pinned, and replaces a pinned song', async () => {
    await pinAndBrowse();
    await app.eval("projectCollectionBible('John 3:16')");
    assert.equal(app.onScreen().title, 'John 3:16');
    assert.equal(pinned(), false);
    await app.press('k');
    await app.openSong(amazingGrace.id);
    assert.equal(app.onScreen().title, 'John 3:16');
    assert.equal(notice(), 'Pinned on screen: John 3:16');
    await app.press('ArrowRight');
    assert.equal(app.onScreen().title, 'John 3:17');
    assert.equal(pinned(), true);
});

test('with nothing on screen there is nothing to pin', async () => {
    app = await bootApp({ songs });
    await app.press('k');
    assert.equal(pinned(), false);
});

test('stepping the order of service projects its item and ends the pin', async () => {
    app = await bootApp({ songs, bible, collections: [sundayService] });
    await app.openSong(holyHolyHoly.id);
    await app.openProjector();
    await app.press('k');
    await app.openCollection(sundayService.id);
    await app.press('PageDown');
    await app.until(() => app.onScreen().title === 'John 3:16', 'the next item');
    assert.equal(pinned(), false);
    assert.equal(notice(), null);
});

test('a pinned message stays up, and still scrolls, while a song is opened', async () => {
    app = await bootApp({ songs, messages: messageLibrary });
    await app.openProjector();
    await app.click('#messagesTabBtn');
    await app.until(() => app.$('.message-year-cell'), 'the message tab');
    await app.type('#messageSearchInput', '58-0105M');
    await app.until(() => app.$$('#messageParagraphs .message-paragraph').length === 3, 'the message');
    await app.click('#messageParagraphs .message-paragraph');
    const { title } = app.onScreen();
    await app.press('k');
    await app.click('#libraryTabBtn');
    await app.openSong(amazingGrace.id);
    assert.equal(app.onScreen().mode, 'message');
    assert.equal(notice(), `Pinned on screen: ${title}`);
    await app.press('ArrowRight');
    assert.equal(app.onScreen().mode, 'message', 'the arrows are still the message\'s');
    assert.equal(app.state('navPosition'), 0);
    assert.equal(pinned(), true);
});
