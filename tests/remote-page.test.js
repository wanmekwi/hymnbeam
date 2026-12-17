// The remote-control page, as a tablet has it (frontend/remote.html): pairing,
// showing what is on screen, and asking for things. The page holds no state of
// its own: every test here is "the app said this, so the page shows that" or
// "this was tapped, so the app was asked for that".
const { test, afterEach } = require('node:test');
const assert = require('node:assert/strict');
const { bootRemote } = require('./helpers/boot');
const { songs, bible, amazingGrace, sundayService, messageLibrary } = require('./helpers/fixtures');

let page;
afterEach(() => page?.close());

const songOnScreen = (overrides = {}) => ({
    projectorOpen: true, blank: false, logo: false,
    slide: { kind: 'song', title: 'Amazing Grace', label: 'Verse 1', text: 'Amazing grace, how sweet the sound', hasPrev: false, hasNext: true },
    next: { label: 'Chorus', text: 'My chains are gone, I have been set free' },
    song: {
        id: 1, title: 'Amazing Grace', number: 12, key: 'G', author: 'John Newton',
        verses: amazingGrace.verses, order: [0, 1, 2, 1, 3, 1], pos: 0, onScreen: true,
    },
    collection: null, messages: null, notice: null,
    ...overrides,
});
const tapRow = async (containing) => {
    const row = page.$$('#list .row').find(r => r.textContent.includes(containing));
    assert.ok(row, `a row with "${containing}"`);
    await page.click(row);
    await page.settle(20);
};
const type = async (id, value) => { await page.type('#' + id, value); await page.sleep(400); await page.settle(20); };

test('a device that is not paired is asked for the PIN, and the right one lets it in', async () => {
    page = await bootRemote({ paired: false, state: songOnScreen() });
    assert.equal(page.shown('pairView'), true);
    assert.equal(page.shown('appView'), false);
    assert.equal(page.server.requests.some(r => r.includes('/api/state')), false, 'nothing is asked for before pairing');

    await page.type('#pinInput', '654321');
    await page.settle(20);
    assert.equal(page.text('pairError'), 'That is not the PIN on the computer.');
    assert.equal(page.shown('appView'), false);

    await page.type('#pinInput', '123456');      // pairs on the sixth digit
    await page.settle(20);
    assert.deepEqual(page.server.pairings, ['654321', '123456']);
    assert.equal(page.shown('appView'), true);
    assert.equal(page.window.localStorage.getItem('hymnbeam.remote.token'), 'token-1');
    assert.equal(page.text('liveText'), 'Amazing grace, how sweet the sound');
});

test('the QR code\'s address pairs by itself and the PIN is taken out of the address', async () => {
    page = await bootRemote({ paired: false, hash: '#pin=123456', state: songOnScreen() });
    assert.deepEqual(page.server.pairings, ['123456']);
    assert.equal(page.shown('appView'), true);
    assert.equal(page.window.location.hash, '');
});

test('a device the app has forgotten is sent back to the PIN', async () => {
    page = await bootRemote({ state: songOnScreen() });
    assert.equal(page.shown('appView'), true);
    page.server.tokens.clear();                  // the remote was turned off and on
    await page.click('#nextBtn');
    await page.settle(20);
    assert.equal(page.shown('pairView'), true);
    assert.match(page.text('pairError'), /no longer paired/);
    assert.equal(page.window.localStorage.getItem('hymnbeam.remote.token'), null);
});

test('it shows what is on screen, what comes next, and the song\'s running order', async () => {
    page = await bootRemote({ state: songOnScreen() });
    assert.equal(page.text('liveTitle'), '#12 Amazing Grace');
    assert.equal(page.text('liveLabel'), 'Verse 1 · Key G');
    assert.equal(page.text('liveText'), 'Amazing grace, how sweet the sound');
    assert.equal(page.text('nextLabel'), 'Next · Chorus');
    assert.equal(page.text('nextText'), 'My chains are gone, I have been set free');
    assert.deepEqual(page.$$('#chips .chip').map(c => c.textContent), ['V1', 'C', 'V2', 'C', 'V3', 'C']);
    assert.deepEqual(page.$$('#chips .chip.on').map(c => c.dataset.pos), ['0']);
    assert.equal(page.$('#prevBtn').disabled, true);
    assert.equal(page.$('#nextBtn').disabled, false);
    assert.equal(page.shown('liveCover'), false);
    assert.equal(page.text('statusFlag'), '');

    // The app says the screen has changed: the page follows without being touched.
    await page.setState(songOnScreen({
        blank: true, projectorOpen: false,
        slide: { kind: 'song', title: 'Amazing Grace', label: 'Verse 3', text: 'Through many dangers', hasPrev: true, hasNext: true },
        next: null,
        song: { ...songOnScreen().song, pos: 4 },
    }));
    assert.equal(page.text('liveText'), 'Through many dangers');
    assert.equal(page.text('liveCover'), 'The screen is blank');
    assert.equal(page.$('#blankBtn').getAttribute('aria-pressed'), 'true');
    assert.equal(page.text('statusFlag'), 'Projector is closed');
    assert.equal(page.text('nextText'), 'End of song');
    assert.deepEqual(page.$$('#chips .chip.on').map(c => c.dataset.pos), ['4']);
});

test('Next, Back, a chip, Blank and Logo each ask at one tap', async () => {
    page = await bootRemote({ state: songOnScreen({ slide: { ...songOnScreen().slide, hasPrev: true } }) });
    await page.click('#nextBtn');
    await page.click('#prevBtn');
    await page.click('#chips .chip[data-pos="3"]');
    await page.click('#blankBtn');
    await page.click('#logoBtn');
    assert.deepEqual(page.actions, [
        { action: 'step', dir: 1 },
        { action: 'step', dir: -1 },
        { action: 'nav', pos: 3 },
        { action: 'blank', on: true },
        { action: 'logo', on: true },
    ]);
    // Blank says what it wants, not "the other way": while blank, it asks for not blank.
    await page.setState(songOnScreen({ blank: true }));
    await page.click('#blankBtn');
    assert.deepEqual(page.actions.at(-1), { action: 'blank', on: false });
});

test('scripture and a message are shown as they are on screen', async () => {
    page = await bootRemote({ state: songOnScreen({
        slide: { kind: 'bible', title: 'John 3:16', text: 'For God so loved the world', hasPrev: true, hasNext: true },
        next: { label: '3:17', text: 'For God sent not his Son' },
        song: { ...songOnScreen().song, onScreen: false },
    }) });
    assert.equal(page.text('liveTitle'), 'John 3:16');
    assert.equal(page.text('nextLabel'), 'Next · 3:17');
    assert.equal(page.shown('chips'), false, 'no way to put the song back over it by one stray tap');
    assert.equal(page.shown('pages'), false);

    await page.setState(songOnScreen({
        slide: { kind: 'message', title: 'Seeds In Winter', sub: '58-0105M', code: '58-0105M', hasPrev: true, hasNext: true,
            paragraphs: [{ number: 2, text: 'And the farmer <waits>' }, { number: 3, text: 'Let us bow our heads.' }] },
        next: null, song: null, messages: { label: 'Sermons' },
    }));
    assert.equal(page.text('liveText'), '2And the farmer <waits>3Let us bow our heads.');
    assert.equal(page.$('#liveText').querySelector('waits'), null, 'text is text, never markup');
    assert.equal(page.shown('next'), false);
    assert.equal(page.shown('pages'), true);
    await page.click('#pages [data-dir="1"]');
    assert.deepEqual(page.actions.at(-1), { action: 'screen', dir: 1 });
    assert.equal(page.shown('messagesTab'), true);
});

test('a song is found by its number, chosen, and only then projected', async () => {
    page = await bootRemote({ songs, state: songOnScreen() });
    await page.click('.tab[data-tab="songs"]');
    await page.settle(20);
    assert.equal(page.rows().length, 3);

    await type('songSearch', '40');
    assert.deepEqual(page.rows().map(r => r.slice(0, 22)), ['#40 Blessed Assurance ']);
    await tapRow('Blessed Assurance');
    assert.deepEqual(page.actions, [], 'choosing shows the song; it does not project it');
    assert.equal(page.text('paneHead'), 'Back #40 Blessed Assurance');
    assert.equal(page.rows().length, 2);
    assert.equal(page.text('projectTitle'), '#40 Blessed Assurance');
    assert.equal(page.text('projectSub'), 'From Verse 1');

    await tapRow('This is my story');
    assert.equal(page.text('projectSub'), 'From Chorus');
    await page.click('#projectBtn');
    await page.settle(20);
    assert.deepEqual(page.actions, [{ action: 'song', id: 3, verse: 1 }]);
    assert.equal(page.shown('project'), false);
});

test('a song is found by its title, or by a line of it', async () => {
    page = await bootRemote({ songs, state: songOnScreen() });
    await page.click('.tab[data-tab="songs"]');
    await page.settle(20);
    await type('songSearch', 'holy');
    assert.equal(page.rows().length, 1);
    assert.match(page.rows()[0], /^#3 Holy, Holy, Holy/);

    await type('songSearch', 'chains are gone');
    assert.equal(page.text('list').startsWith('In the words'), true);
    assert.match(page.rows()[0], /Amazing Grace/);
});

test('a passage is typed as a reference, or found by book, chapter and verse', async () => {
    page = await bootRemote({ bible, state: songOnScreen() });
    await page.click('.tab[data-tab="bible"]');
    await page.settle(20);
    assert.deepEqual(page.$$('#list .cell').map(c => c.textContent), ['Genesis', 'Psalms', 'Ecclesiastes', 'John', '1 John']);

    // As typed: the app knows the books and their abbreviations, so it is sent as it stands.
    await type('bibleSearch', 'jn 3:16');
    assert.equal(page.text('projectTitle'), 'jn 3:16');
    await page.click('#projectBtn');
    await page.settle(20);
    assert.deepEqual(page.actions.at(-1), { action: 'bible', ref: 'jn 3:16' });

    await type('bibleSearch', '');
    await page.click('#list .cell[data-book="19O"]');
    await page.click('#list .cell[data-chapter="23"]');
    await page.settle(20);
    assert.equal(page.text('paneHead'), 'Back Psalms 23');
    assert.deepEqual(page.rows(), ['1 The LORD is my shepherd; I shall not want.', '2 He maketh me to lie down in green pastures']);
    await tapRow('He maketh me');
    assert.equal(page.text('projectTitle'), 'Psalms 23:2');
    await page.click('#projectBtn');
    await page.settle(20);
    assert.deepEqual(page.actions.at(-1), { action: 'bible', book: '19O', chapter: 23, verse: 2 });
});

test('a word finds verses that hold it', async () => {
    page = await bootRemote({ bible, state: songOnScreen() });
    await page.click('.tab[data-tab="bible"]');
    await page.settle(20);
    await type('bibleSearch', 'shepherd');
    assert.deepEqual(page.rows(), ['Psalms 23:1 The LORD is my shepherd; I shall not want.']);
    await tapRow('shepherd');
    await page.click('#projectBtn');
    await page.settle(20);
    assert.deepEqual(page.actions.at(-1), { action: 'bible', book: '19O', chapter: 23, verse: 1 });
});

test('the order of service follows the computer, and an item is chosen then projected', async () => {
    const collection = {
        id: 7, name: 'Sunday Morning', pos: 1, hasPrev: true, hasNext: true,
        entries: [
            { id: 101, type: 'song', title: 'Holy, Holy, Holy', sub: 'Reginald Heber' },
            { id: 102, type: 'bible', title: 'John 3:16', sub: 'Scripture' },
            { id: 104, type: 'song', title: 'Amazing Grace', sub: 'John Newton' },
        ],
    };
    page = await bootRemote({ collections: [sundayService], state: songOnScreen({ collection }) });
    assert.equal(page.text('paneHead'), 'Sunday Morning Collections');
    assert.deepEqual(page.rows(), ['1 Holy, Holy, Holy Reginald Heber', '2 John 3:16 Scripture', '3 Amazing Grace John Newton']);
    assert.equal(page.$('#list .row.now').textContent.includes('John 3:16'), true);

    await page.click('#list [data-item="1"]');
    assert.deepEqual(page.actions, [{ action: 'item', dir: 1 }], 'next item is one tap');

    await tapRow('Amazing Grace');
    assert.equal(page.actions.length, 1);
    assert.equal(page.text('projectSub'), 'Sunday Morning · item 3');
    await page.click('#projectBtn');
    await page.settle(20);
    assert.deepEqual(page.actions.at(-1), { action: 'entry', collection: 7, pos: 2 });

    await page.setState(songOnScreen({ collection: { ...collection, pos: 2, hasNext: false } }));
    assert.equal(page.$('#list .row.now').textContent.includes('Amazing Grace'), true);
    assert.equal(page.$('#list [data-item="1"]').disabled, true);
    assert.equal(page.$('#list [data-item="-1"]').disabled, false);
});

test('with no collection open, one is chosen from the list of them', async () => {
    page = await bootRemote({ songs, collections: [sundayService], state: songOnScreen() });
    assert.match(page.text('list'), /No collection is open/);
    await page.click('#paneHead [data-act="pick"]');
    await page.settle(20);
    assert.deepEqual(page.rows(), ['Sunday Morning 4 items']);
    await tapRow('Sunday Morning');
    assert.equal(page.rows().length, 4);
    await tapRow('John 3:16');
    await page.click('#projectBtn');
    await page.settle(20);
    assert.deepEqual(page.actions, [{ action: 'entry', collection: 7, pos: 1 }]);
});

test('a message is found by title or by a phrase, opened, and projected from a paragraph', async () => {
    page = await bootRemote({ messages: messageLibrary, state: songOnScreen({ messages: { label: 'The Test Tab' } }) });
    assert.equal(page.text('messagesTab'), 'The Test Tab');
    await page.click('#messagesTab');
    await page.settle(20);
    await type('messageSearch', 'narrow');
    assert.match(page.rows()[0], /^The Narrow Bridge 58-0105E/);
    await tapRow('The Narrow Bridge');
    assert.equal(page.rows().length, 2);
    assert.equal(page.shown('project'), false, 'opened to read: nothing is chosen yet');
    await tapRow('Only one could cross');
    await page.click('#projectBtn');
    await page.settle(20);
    assert.deepEqual(page.actions.at(-1), { action: 'message', code: '58-0105E', paragraph: 5 });

    // A phrase found opens the message at that paragraph, already chosen.
    await page.click('#paneHead [data-act="back"]');
    await type('messageSearch', 'lanterns');
    await tapRow('light the lanterns');
    assert.equal(page.text('projectTitle'), 'Lamps And Lanterns');
    assert.equal(page.text('projectSub'), 'From ¶1');
    assert.equal(page.$('#list .row.sel').textContent.includes('Trim the lamps'), true);
});

test('something the app could not do is said on the tablet', async () => {
    page = await bootRemote({ state: songOnScreen() });
    assert.equal(page.shown('toast'), false);
    await page.setState(songOnScreen({ notice: { text: 'no such passage: Hezekiah 4:2', at: 1234 } }));
    assert.equal(page.text('toast'), 'No such passage: Hezekiah 4:2');
    assert.deepEqual(page.pageErrors, []);
});
