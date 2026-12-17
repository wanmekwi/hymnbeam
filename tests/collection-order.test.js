// Changing the order of the open collection: by dragging, and by the buttons.
const { test, afterEach } = require('node:test');
const assert = require('node:assert/strict');
const { bootApp } = require('./helpers/boot');
const { songs, bible, sundayService } = require('./helpers/fixtures');

let app;
afterEach(() => app?.close());

const HOLY = 'Holy, Holy, Holy', JOHN = 'John 3:16', LOGO = 'Logo', GRACE = 'Amazing Grace';
const REORDER = `/collections/${sundayService.id}/reorder`;
const entries = () => app.$$('#collectionSongItems .collection-song-title').map(e => e.textContent);
const row = (title) => app.$$('#collectionSongItems .collection-song-item')
    .find(r => r.querySelector('.collection-song-title').textContent === title);
const current = () => app.$('#collectionSongItems .active-song .collection-song-title')?.textContent ?? null;
const storedIds = () => app.backend.collections.find(c => c.id === sundayService.id).songs.map(e => e.id);
const orders = () => app.sent(`PUT ${REORDER}`).map(b => b.order);

// jsdom has no layout: each row is given 50px, the first from 0 to 50.
async function open(options = {}) {
    app = await bootApp({ songs, bible, collections: [sundayService], ...options });
    const own = app.window.Element.prototype.getBoundingClientRect;
    app.window.Element.prototype.getBoundingClientRect = function () {
        const at = app.$$('#collectionSongItems .collection-song-item').indexOf(this);
        if (this.id === 'collectionSongItems') return { top: -1000, bottom: 1000, left: 0, right: 300, width: 300, height: 2000 };
        return at === -1 ? own.call(this) : { top: at * 50, bottom: at * 50 + 50, left: 0, right: 300, width: 300, height: 50 };
    };
    await app.openProjector();
    await app.openCollection(sundayService.id);
}

async function pointer(type, target, y, more = {}) {
    target.dispatchEvent(new app.window.PointerEvent(type, {
        bubbles: true, cancelable: true, pointerId: 1, pointerType: 'mouse', button: type === 'pointermove' ? -1 : 0,
        buttons: type === 'pointerup' ? 0 : 1, clientX: 100, clientY: y, ...more,
    }));
    await app.settle();
}
const press = (target, more) => pointer('pointerdown', target, 0, { clientY: middle(target), ...more });
const move = (y, more) => pointer('pointermove', app.document.body, y, more);
const drop = (y, more) => pointer('pointerup', app.document.body, y, more);
function middle(target) {
    const box = target.closest('.collection-song-item').getBoundingClientRect();
    return box.top + 25;
}
async function drag(title, y) {
    await press(row(title));
    await move(y);
    await drop(y);
    await app.sleep(60);    // the click that may end a drag is waited for this long
}

test('an item is dragged down past several others in one move', async () => {
    await open();
    await drag(HOLY, 130);
    assert.deepEqual(entries(), [JOHN, LOGO, HOLY, GRACE]);
    assert.deepEqual(orders(), [[102, 103, 101, 104]], 'saved once');
    assert.deepEqual(storedIds(), [102, 103, 101, 104]);
});

test('an item is dragged up, to the top and to the bottom', async () => {
    await open();
    await drag(LOGO, 60);
    assert.deepEqual(entries(), [HOLY, LOGO, JOHN, GRACE]);
    await drag(GRACE, -30);
    assert.deepEqual(entries(), [GRACE, HOLY, LOGO, JOHN]);
    await drag(GRACE, 400);
    assert.deepEqual(entries(), [HOLY, LOGO, JOHN, GRACE]);
    assert.deepEqual(storedIds(), [101, 103, 102, 104]);
});

test('a line shows where the item will go, and is gone once it is dropped', async () => {
    await open();
    await press(row(HOLY));
    await move(130);
    assert.ok(row(HOLY).classList.contains('dragging'));
    assert.ok(row(GRACE).classList.contains('drop-before'));
    await move(400);
    assert.ok(row(GRACE).classList.contains('drop-after'));
    assert.equal(app.$$('.drop-before').length, 0);
    await move(60);
    assert.equal(app.$$('.drop-before, .drop-after').length, 0, 'beside itself is where it already is');
    await drop(60);
    assert.equal(app.$$('.dragging, .reordering').length, 0);
    assert.deepEqual(orders(), []);
});

test('a drag projects nothing, even when the browser ends it with a click', async () => {
    await open();
    const sent = app.projected().length;
    await press(row(HOLY));
    await move(130);
    await drop(130);
    await app.click(row(HOLY));
    await app.settle(20);
    assert.deepEqual(entries(), [JOHN, LOGO, HOLY, GRACE]);
    assert.equal(app.projected().length, sent);
    assert.equal(app.state('currentSong'), null);

    await press(row(GRACE));
    await drop(middle(row(GRACE)));
    await app.click(row(GRACE));
    await app.settle(20);
    assert.equal(app.onScreen().title, GRACE, 'the next click is a click again');
});

test('a click that wanders a little is still a click', async () => {
    await open();
    const y = middle(row(GRACE));
    await press(row(GRACE));
    await move(y + 3);
    await drop(y + 3);
    await app.click(row(GRACE));
    await app.settle(20);
    assert.equal(app.onScreen().title, GRACE);
    assert.deepEqual(orders(), []);
});

test('Escape puts the item back, and leaves the display alone', async () => {
    await open();
    await app.click(row(GRACE));
    await app.settle(20);
    const sent = app.projected().length;
    await press(row(HOLY));
    await move(130);
    await app.press('Escape');
    assert.equal(app.$$('.dragging, .drop-before').length, 0);
    await app.sleep(60);
    await drop(130);
    await app.click(row(LOGO));
    assert.deepEqual(entries(), [HOLY, JOHN, LOGO, GRACE]);
    assert.deepEqual(orders(), []);
    assert.equal(app.projected().length, sent, 'nor does letting go project anything');
    assert.equal(app.onScreen().title, GRACE);
});

test('the service keeps its place when items are moved around it', async () => {
    await open();
    await app.click(row(JOHN));
    await app.settle(30);
    assert.equal(current(), JOHN);
    const sent = app.projected().length;

    await drag(JOHN, 400);
    assert.equal(current(), JOHN, 'the current item is moved');
    assert.equal(app.$('#collectionPosition').textContent, '4 / 4');
    await drag(GRACE, -30);
    assert.equal(current(), JOHN, 'another is moved past it');
    await app.click(row(JOHN).querySelector('.up'));
    await app.settle(20);
    assert.equal(current(), JOHN, 'and by the buttons');
    assert.equal(app.projected().length, sent, 'nothing changed on screen');

    await app.press('PageDown');
    await app.settle(30);
    assert.equal(current(), LOGO, 'Next goes on from there');
});

const remove = async (title) => { await app.click(row(title).querySelector('.remove')); await app.settle(30); };

test('the service keeps its place when an item before or after it is removed', async () => {
    await open();
    await app.click(row(LOGO));
    await app.settle(30);
    await remove(HOLY);
    assert.equal(current(), LOGO, 'a logo slide, with no song on screen to go by');
    assert.equal(app.$('#collectionPosition').textContent, '2 / 3');
    await remove(GRACE);
    assert.equal(current(), LOGO);
    await app.press('PageUp');
    await app.settle(30);
    assert.equal(current(), JOHN);
});

test('with the current item removed, Next goes to the one after it and not to the first', async () => {
    await open();
    await app.click(row(JOHN));
    await app.settle(30);
    const sent = app.projected().length;
    await remove(JOHN);
    assert.equal(current(), null);
    assert.equal(app.projected().length, sent, 'what is on screen stays there');
    await app.press('PageDown');
    await app.settle(30);
    assert.equal(current(), LOGO);
});

test('with the current item removed, Previous goes to the one before it', async () => {
    await open();
    await app.click(row(LOGO));
    await app.settle(30);
    await remove(LOGO);
    await app.click('#collectionPrevBtn');
    await app.settle(30);
    assert.equal(current(), JOHN);
});

test('the gap an item left is kept while others are moved and removed, and over a change of tab', async () => {
    await open();
    await app.click(row(LOGO));
    await app.settle(30);
    await remove(LOGO);                                    // Holy, John | Grace
    await remove(HOLY);                                    // John | Grace
    await app.click(row(GRACE).querySelector('.up'));      // Grace, John |
    await app.settle(30);
    assert.equal(app.$('#collectionNextBtn').disabled, true, 'nothing is left after it');
    await app.click(row(GRACE).querySelector('.down'));    // John | Grace
    await app.settle(30);
    await app.click('#libraryTabBtn');
    await app.click('#collectionsTabBtn');
    await app.settle(30);
    await app.press('PageDown');
    await app.settle(30);
    assert.equal(current(), GRACE, 'put where the gap is, it comes next: it must not be passed over');
});

test('removing the last item, as the current one, leaves nothing for Next', async () => {
    await open();
    await app.click(row(GRACE));
    await app.settle(30);
    await remove(GRACE);
    assert.equal(app.$('#collectionNextBtn').disabled, true);
    assert.equal(app.$('#collectionPrevBtn').disabled, false);
    const sent = app.projected().length;
    await app.press('PageDown');
    await app.settle(30);
    assert.equal(app.projected().length, sent);
});

test('a collection opened afresh does not start from a gap left before', async () => {
    await open();
    await app.click(row(JOHN));
    await app.settle(30);
    await remove(JOHN);
    await app.click('#backToCollectionsBtn');
    await app.settle(20);
    await app.openCollection(sundayService.id);
    await app.press('PageDown');
    await app.settle(30);
    assert.equal(current(), HOLY);
});

test('an item that could not be removed stays, and so does the place', async () => {
    await open({ failing: [/^DELETE \/collections\/\d+\/songs\/\d+$/] });
    await app.click(row(JOHN));
    await app.settle(30);
    await remove(JOHN);
    assert.deepEqual(entries(), [HOLY, JOHN, LOGO, GRACE]);
    assert.equal(current(), JOHN);
});

test('with a finger, only the grip drags', async () => {
    await open();
    const touch = { pointerType: 'touch' };
    await press(row(HOLY).querySelector('.collection-song-title'), touch);
    await move(130, touch);
    await drop(130, touch);
    assert.deepEqual(orders(), [], 'elsewhere it scrolls the list');

    await press(row(HOLY).querySelector('.collection-song-grip'), touch);
    await move(130, touch);
    await drop(130, touch);
    await app.settle(20);
    assert.deepEqual(entries(), [JOHN, LOGO, HOLY, GRACE]);
});

test('the buttons and the other mouse buttons do not start a drag', async () => {
    await open();
    await press(row(HOLY).querySelector('.remove'));
    await move(130);
    assert.equal(app.$$('.dragging').length, 0);
    await drop(130);
    await press(row(HOLY), { button: 2, buttons: 2 });
    await move(130, { buttons: 2 });
    assert.equal(app.$$('.dragging').length, 0);
});

test('a list drawn afresh during a drag does not end it', async () => {
    await open();
    await press(row(HOLY));
    await move(130);
    app.eval('renderCollectionDetail()');
    assert.ok(row(HOLY).classList.contains('dragging'));
    assert.ok(row(GRACE).classList.contains('drop-before'));
    await drop(130);
    await app.settle(20);
    assert.deepEqual(entries(), [JOHN, LOGO, HOLY, GRACE]);
});

test('a drag let go outside the window ends when the pointer comes back', async () => {
    await open();
    await press(row(HOLY));
    await move(130);
    await move(140, { buttons: 0 });
    assert.equal(app.$$('.dragging').length, 0);
    assert.deepEqual(orders(), []);
});

test('two quick moves are saved in turn, and both stand', async () => {
    await open();
    app.eval('moveCollectionEntry(101, 3); moveCollectionEntry(102, 2)');
    assert.deepEqual(entries(), [LOGO, GRACE, JOHN, HOLY], 'shown at once');
    await app.until(() => orders().length === 2, 'both to be saved');
    await app.settle(20);
    assert.deepEqual(storedIds(), [103, 104, 102, 101]);
});

test('an order that cannot be saved is said so, and the list goes back', async () => {
    await open({ failing: [/^PUT \/collections\/\d+\/reorder$/] });
    await app.click(row(JOHN));
    await app.settle(30);
    await drag(HOLY, 400);
    assert.equal(app.toast(), 'Could not move the item');
    assert.deepEqual(entries(), [HOLY, JOHN, LOGO, GRACE]);
    assert.equal(current(), JOHN);
});
