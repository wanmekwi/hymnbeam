// The status bar: what is on screen, the version, and an update to install.
const { test, afterEach } = require('node:test');
const assert = require('node:assert/strict');
const { bootApp } = require('./helpers/boot');
const { songs, bible, amazingGrace } = require('./helpers/fixtures');

let app;
afterEach(() => app?.close());

const showing = () => { app.eval('renderStatusBar()'); return app.$('#statusBarShowing').textContent; };
const isLive = () => app.$('#statusBar').classList.contains('is-live');
const updateLink = () => app.$('#statusBarUpdate');

test('it gives the version, and says when the projector is closed', async () => {
    app = await bootApp({ songs, version: '0.7.0' });
    await app.until(() => app.$('#statusBarVersion').textContent, 'the version');
    assert.equal(app.$('#statusBarVersion').textContent, 'v0.7.0');
    assert.equal(showing(), 'Projector closed');
    assert.equal(isLive(), false);
    assert.equal(updateLink().hidden, true, 'no update, no link');
});

test('it follows the song and verse on screen', async () => {
    app = await bootApp({ songs });
    await app.openSong(amazingGrace.id);
    await app.openProjector();
    assert.equal(showing(), 'Amazing Grace · Verse 1');
    assert.equal(isLive(), true);
    await app.press('ArrowRight');
    assert.equal(showing(), 'Amazing Grace · Chorus');
});

test('blanking and the holding slide are named in place of the song', async () => {
    app = await bootApp({ songs });
    await app.openSong(amazingGrace.id);
    await app.openProjector();
    app.eval('toggleBlank()');
    assert.equal(showing(), 'Screen blanked');
    assert.equal(isLive(), false);
    app.eval('toggleBlank(); toggleLogo()');
    assert.equal(showing(), 'Holding slide');
});

test('scripture on screen is named by its reference', async () => {
    app = await bootApp({ songs, bible });
    await app.openProjector();
    await app.click('#bibleTabBtn');
    await app.until(() => app.$('.bible-book-cell'), 'the book list');
    await app.click('.bible-book-cell[data-code="43N"]');
    await app.click('.bible-chapter-cell[data-chapter="3"]');
    await app.until(() => app.$('#bibleVerseGrid .verse-card'), 'the chapter to load');
    await app.click('#bibleVerseGrid .verse-card[data-verse="16"]');
    await app.until(() => showing() === 'John 3:16', 'the verse to be named');
});

test('a found update is offered, and clicking it opens About', async () => {
    app = await bootApp({ songs, updater: { async check() { return { version: '9.9.9', available: true }; } } });
    await app.eval('checkForUpdates({ silent: true })');
    await app.settle();
    assert.equal(updateLink().hidden, false);
    assert.equal(updateLink().textContent, 'Update available: 9.9.9');
    await app.click('#statusBarUpdate');
    await app.until(() => app.$('#aboutModal').classList.contains('active'), 'About to open');
});
