// The remote-control page at the sizes it is held at. The other tests run in
// jsdom, which has no layout: there a button pushed off the bottom of a phone
// is still "there". These open the real page in Chrome, at a phone's and a
// tablet's size, and ask where things are.
//
// Skipped where there is no Chrome (set CHROME_PATH to say where it is). The
// machines that run the tests on GitHub have one.
const { test, before, after, afterEach } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { sundayService } = require('./helpers/fixtures');

const CHROME = [
    process.env.CHROME_PATH,
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/usr/bin/google-chrome', '/usr/bin/google-chrome-stable', '/usr/bin/chromium', '/usr/bin/chromium-browser',
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
].find(p => p && fs.existsSync(p));
const skip = CHROME ? false : 'no Chrome on this machine';
const FRONTEND = path.join(__dirname, '..', 'frontend');

// What is left for the page once the browser has its bars.
const SIZES = {
    'a small phone upright': [375, 553],
    'a phone upright': [390, 664],
    'a small phone on its side': [667, 331],
    'a phone on its side': [844, 340],
    'a tablet upright': [810, 1010],
    'a tablet on its side': [1180, 740],
};

// A long verse, and a long one after it: what pushed the buttons off a phone.
const lines = (word, n) => Array.from({ length: n }, (_, i) => `${word} line ${i + 1} that is long enough to wrap on a phone`).join('\n');
const verses = ['Verse 1', 'Chorus', 'Verse 2', 'Verse 3', 'Verse 4'].map(label => ({ label, text: lines(label, 8) }));
const LONG_SONG = { id: 1, title: 'A Song With A Fairly Long Title', song_number: 1204, author: 'Someone', musical_key: 'G', verses };
const base = {
    projectorOpen: true, blank: false, logo: false, notice: null, messages: { label: 'Sermons' },
    song: { id: 1, title: LONG_SONG.title, number: 1204, key: 'G', author: 'Someone', verses, order: [0, 1, 2, 1, 3, 1, 4, 1], pos: 2, onScreen: true },
    collection: { id: 7, name: sundayService.name, pos: 0, hasPrev: false, hasNext: true, entries: sundayService.songs.map(s => ({ id: s.id, type: s.item_type, title: s.title, sub: '' })) },
};
const SONG = {
    ...base,
    slide: { kind: 'song', title: LONG_SONG.title, label: 'Verse 2', text: verses[2].text, hasPrev: true, hasNext: true },
    next: { label: 'Chorus', text: verses[1].text },
};
const SERMON = {
    ...base, song: null, next: null,
    slide: {
        kind: 'message', title: 'A Sermon', sub: '58-0105M', code: '58-0105M', hasPrev: true, hasNext: true,
        paragraphs: [1, 2, 3].map(number => ({ number, text: lines('Paragraph', 6) })),
    },
};

let server, chrome, profile, socket, origin, screen = SONG;
let calls = 0;
const waiting = new Map();

function send(method, params = {}, sessionId) {
    const id = ++calls;
    socket.send(JSON.stringify({ id, method, params, sessionId }));
    return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
}

before(async () => {
    if (skip) return;
    const songs = Array.from({ length: 80 }, (_, i) => ({ id: i + 1, song_number: i + 1, title: `Song ${i + 1}`, author: 'Someone', verse_count: 5 }));
    server = http.createServer((request, response) => {
        const { pathname, searchParams } = new URL(request.url, 'http://remote');
        const json = (body) => response.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify(body));
        if (pathname === '/') return response.writeHead(200, { 'content-type': 'text/html' }).end(fs.readFileSync(path.join(FRONTEND, 'remote.html')));
        if (pathname === '/font.woff2') return response.writeHead(200, { 'content-type': 'font/woff2' }).end(fs.readFileSync(path.join(FRONTEND, 'fonts/montserrat-latin.woff2')));
        if (pathname === '/api/pair') return json({ token: 'a-token' });
        // With the version the page has, the request waits for a change that never comes.
        if (pathname === '/api/state') return searchParams.has('v') ? undefined : json({ v: 1, state: screen });
        if (pathname === '/api/songs') return json(songs);
        if (pathname.startsWith('/api/songs/')) return json(LONG_SONG);
        return response.writeHead(404).end();
    });
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    origin = `http://127.0.0.1:${server.address().port}/`;

    profile = fs.mkdtempSync(path.join(os.tmpdir(), 'hymnbeam-layout-'));
    chrome = spawn(CHROME, [
        '--headless=new', '--no-sandbox', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
        '--remote-debugging-port=0', `--user-data-dir=${profile}`, 'about:blank',
    ], { stdio: ['ignore', 'ignore', 'pipe'] });
    const address = await new Promise((resolve, reject) => {
        let said = '';
        chrome.stderr.on('data', (chunk) => {
            said += chunk;
            const found = /DevTools listening on (ws:\S+)/.exec(said);
            if (found) resolve(found[1]);
        });
        chrome.on('error', reject);
        chrome.on('exit', () => reject(new Error(`Chrome did not start: ${said}`)));
    });
    socket = new WebSocket(address);
    socket.addEventListener('message', ({ data }) => {
        const { id, result, error } = JSON.parse(data);
        const call = waiting.get(id);
        if (!call) return;
        waiting.delete(id);
        if (error) call.reject(new Error(error.message)); else call.resolve(result);
    });
    await new Promise((resolve, reject) => { socket.addEventListener('open', resolve); socket.addEventListener('error', reject); });
});

after(async () => {
    if (skip) return;
    socket?.close();
    if (chrome && chrome.exitCode === null) {
        const gone = new Promise(resolve => chrome.once('exit', resolve));
        chrome.kill();
        await gone;
    }
    server?.closeAllConnections();
    server?.close();
    if (profile) fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
});

// Closed whatever became of the test: each page open holds a request waiting
// for a change, and Chrome allows six at a time to one address.
const opened = [];
afterEach(async () => {
    for (const page of opened.splice(0)) await page.close();
});

// The page, paired and showing `state`, on a touch screen of that size.
async function open([width, height], state) {
    screen = state;
    const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: true }, sessionId);
    await send('Emulation.setTouchEmulationEnabled', { enabled: true }, sessionId);
    await send('Page.navigate', { url: `${origin}#pin=123456` }, sessionId);
    const run = async (expression) => {
        const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, sessionId);
        if (exceptionDetails) throw new Error(exceptionDetails.exception?.description || exceptionDetails.text);
        return result.value;
    };
    const until = async (expression) => {
        for (let i = 0; i < 100; i++) {
            if (await run(expression).catch(() => false)) return;
            await new Promise(resolve => setTimeout(resolve, 50));
        }
        throw new Error(`never came true: ${expression}`);
    };
    await until(`document.querySelector('#liveTitle')?.textContent.length > 0`);
    await run('document.fonts.ready.then(() => true)');
    const page = {
        run, until,
        // Which of these cannot be tapped as the page stands: off the screen,
        // or under something else.
        outOfReach: (selectors) => run(`${JSON.stringify(selectors)}.filter(selector => {
            const el = document.querySelector(selector);
            const box = el.getBoundingClientRect();
            if (!box.width || box.top < 0 || box.left < 0 || box.bottom > innerHeight + 0.5 || box.right > innerWidth + 0.5) return true;
            return !el.contains(document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2));
        })`),
        async shot(name) {
            if (!process.env.LAYOUT_SHOTS) return;
            const { data } = await send('Page.captureScreenshot', { format: 'png' }, sessionId);
            fs.writeFileSync(path.join(process.env.LAYOUT_SHOTS, `${name.replace(/\W+/g, '-')}.png`), Buffer.from(data, 'base64'));
        },
        close: () => send('Target.closeTarget', { targetId }),
    };
    opened.push(page);
    return page;
}

const CONTROLS = ['#prevBtn', '#nextBtn', '#logoBtn', '#blankBtn'];
const TABS = ['[data-tab="service"]', '[data-tab="songs"]', '[data-tab="bible"]', '[data-tab="messages"]'];

for (const [name, size] of Object.entries(SIZES)) {
    test(`on ${name}, every button is in reach without scrolling`, { skip, timeout: 60000 }, async () => {
        let page = await open(size, SONG);
        await page.shot(`${name} song`);
        assert.deepEqual(await page.outOfReach([...CONTROLS, ...TABS]), []);
        assert.ok(await page.run(`document.querySelector('#liveText').clientHeight`) >= 50, 'the words on screen can still be read');
        assert.ok(await page.run('document.documentElement.scrollWidth <= innerWidth'), 'nothing runs off the side');

        page = await open(size, SERMON);
        await page.shot(`${name} sermon`);
        assert.deepEqual(await page.outOfReach([...CONTROLS, ...TABS, '[data-do="screen"][data-dir="-1"]', '[data-do="screen"][data-dir="1"]']), []);
    });

    test(`on ${name}, a song is found and projected with the controls still in reach`, { skip, timeout: 60000 }, async () => {
        const page = await open(size, SONG);
        await page.run(`document.querySelector('[data-tab="songs"]').click()`);
        await page.until(`document.querySelectorAll('#list .row').length > 20`);
        await page.until(`(() => { const y = scrollY; return new Promise(r => setTimeout(() => r(scrollY === y), 120)); })()`);
        await page.shot(`${name} songs`);
        assert.deepEqual(await page.outOfReach(['#songSearch', '#list .row', ...CONTROLS]), []);

        await page.run(`document.querySelector('#list .row').click()`);
        await page.until(`!document.querySelector('#project').hidden && document.querySelector('#list [data-verse]')`);
        await page.shot(`${name} chosen`);
        assert.deepEqual(await page.outOfReach(['#projectBtn', ...CONTROLS]), []);
        // The last of the list can be brought clear of what is fixed over it.
        await page.run(`document.querySelector('#list').scrollTo(0, 1e6); window.scrollTo(0, 1e6)`);
        assert.equal(await page.run(`(() => {
            const row = document.querySelector('#list .row:last-child');
            const box = row.getBoundingClientRect();
            return row.contains(document.elementFromPoint(box.left + box.width / 2, box.bottom - 12));
        })()`), true, 'the end of the last row can be tapped');
    });
}

test('a change on screen does not move a page that has been scrolled', { skip, timeout: 60000 }, async () => {
    const page = await open(SIZES['a phone upright'], SONG);
    assert.equal(await page.run('scrollY'), 0, 'it opens at its top');
    await page.run('window.scrollTo(0, 150)');
    const at = await page.run('scrollY');
    assert.ok(at > 0);
    // As when the app answers: the verse on screen is now the song's last.
    await page.run('S.song.pos = 7; renderNow()');
    assert.equal(await page.run('scrollY'), at);
    const chip = await page.run(`(() => {
        const on = document.querySelector('.chip.on').getBoundingClientRect();
        return on.left >= 0 && on.right <= innerWidth;
    })()`);
    assert.equal(chip, true, 'the running order has moved along to it');
});
