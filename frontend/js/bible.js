const BOOK_ABBR = {
    '01O':'Gen','02O':'Exo','03O':'Lev','04O':'Num','05O':'Deu',
    '06O':'Jos','07O':'Jdg','08O':'Rut','09O':'1Sa','10O':'2Sa',
    '11O':'1Ki','12O':'2Ki','13O':'1Ch','14O':'2Ch','15O':'Ezr',
    '16O':'Neh','17O':'Est','18O':'Job','19O':'Psa','20O':'Pro',
    '21O':'Ecc','22O':'Sng','23O':'Isa','24O':'Jer','25O':'Lam',
    '26O':'Eze','27O':'Dan','28O':'Hos','29O':'Joe','30O':'Amo',
    '31O':'Oba','32O':'Jon','33O':'Mic','34O':'Nah','35O':'Hab',
    '36O':'Zep','37O':'Hag','38O':'Zec','39O':'Mal',
    '40N':'Mat','41N':'Mrk','42N':'Luk','43N':'Jhn','44N':'Act',
    '45N':'Rom','46N':'1Co','47N':'2Co','48N':'Gal','49N':'Eph',
    '50N':'Php','51N':'Col','52N':'1Th','53N':'2Th','54N':'1Ti',
    '55N':'2Ti','56N':'Tit','57N':'Phm','58N':'Heb','59N':'Jas',
    '60N':'1Pe','61N':'2Pe','62N':'1Jn','63N':'2Jn','64N':'3Jn',
    '65N':'Jud','66N':'Rev',
};

const BOOK_ALIASES = {
    '01O': ['gen','ge','gn'],
    '02O': ['exo','ex','exod'],
    '03O': ['lev','le','lv'],
    '04O': ['num','nu','nm','nb'],
    '05O': ['deut','dt','de'],
    '06O': ['josh','jos','jsh'],
    '07O': ['judg','jdg','jg','jdgs'],
    '08O': ['ru','rth'],
    '09O': ['1sam','1sa','1s','1samuel'],
    '10O': ['2sam','2sa','2s','2samuel'],
    '11O': ['1kgs','1ki','1k','1kings'],
    '12O': ['2kgs','2ki','2k','2kings'],
    '13O': ['1chr','1ch','1chron','1chronicles'],
    '14O': ['2chr','2ch','2chron','2chronicles'],
    '15O': ['ezr','ezra'],
    '16O': ['neh','ne'],
    '17O': ['est','es','esth'],
    '18O': ['job','jb'],
    '19O': ['ps','psa','psm','psalm','pss'],
    '20O': ['prov','pr','prv','pro'],
    '21O': ['ec','ecc','eccl','eccles','qoh'],
    '22O': ['song','songs','sos','sng','ss','cant','canticles',
            'songofsolomon','songofsongs'],
    '23O': ['isa','is','isai'],
    '24O': ['jer','je','jr'],
    '25O': ['lam','la'],
    '26O': ['ezek','eze','ezk'],
    '27O': ['dan','da','dn'],
    '28O': ['hos','ho'],
    '29O': ['joel','joe','jl'],
    '30O': ['amos','am','amo'],
    '31O': ['obad','ob','oba'],
    '32O': ['jonah','jon','jnh'],
    '33O': ['mic','mi','mc'],
    '34O': ['nah','na'],
    '35O': ['hab','hb'],
    '36O': ['zeph','zep','zp'],
    '37O': ['hag','hg'],
    '38O': ['zech','zec','zc'],
    '39O': ['mal','ml'],
    '40N': ['mt','matt','mat'],
    '41N': ['mk','mar','mrk','mr'],
    '42N': ['lk','luk','lu'],
    '43N': ['jn','joh','jhn'],
    '44N': ['ac','act'],
    '45N': ['rom','ro','rm'],
    '46N': ['1cor','1co','1c','1corinthians'],
    '47N': ['2cor','2co','2c','2corinthians'],
    '48N': ['gal','ga'],
    '49N': ['eph','ep'],
    '50N': ['phil','php','pp','philippians'],
    '51N': ['col','co'],
    '52N': ['1thess','1th','1thes','1thessalonians'],
    '53N': ['2thess','2th','2thes','2thessalonians'],
    '54N': ['1tim','1ti','1tm','1timothy'],
    '55N': ['2tim','2ti','2tm','2timothy'],
    '56N': ['tit','ti','tt'],
    '57N': ['philem','phm','phlm','pm','philemon'],
    '58N': ['heb','he'],
    '59N': ['jas','jm','jam'],
    '60N': ['1pet','1pe','1p','1peter'],
    '61N': ['2pet','2pe','2p','2peter'],
    '62N': ['1jn','1jo','1joh','1j','1john'],
    '63N': ['2jn','2jo','2joh','2j','2john'],
    '64N': ['3jn','3jo','3joh','3j','3john'],
    '65N': ['jude','jud','jd'],
    '66N': ['rev','re','rv','apoc','apocalypse'],
};

// <book…>  <chapter>  [ : . space ]  [<verse>]
const REF_RE = /^(.+?)\s*(\d{1,3})(?:\s*[:.\s]\s*(\d{1,3}))?$/;

let _bookIndex = null;

function normRef(s) {
    return s.toLowerCase()
        .replace(/\./g, ' ')
        .replace(/\s+/g, ' ')
        .trim();
}

function compact(s) {
    return normRef(s).replace(/\s/g, '');
}

function deromanize(token) {
    return token.replace(/^(i{1,3})\b/i, (m) => String(m.length));
}

function buildBookIndex() {
    _bookIndex = new Map();
    const add = (key, book) => {
        const k = compact(key);
        if (k && !_bookIndex.has(k)) _bookIndex.set(k, book);
    };
    for (const b of bibleState.books) {
        add(b.name, b);
        add(BOOK_ABBR[b.code] || '', b);
        for (const a of (BOOK_ALIASES[b.code] || [])) add(a, b);
    }
}

function resolveBook(rawToken) {
    if (!_bookIndex) buildBookIndex();
    const token = compact(deromanize(normRef(rawToken)));
    if (!token) return null;

    if (_bookIndex.has(token)) return _bookIndex.get(token);

    const prefixHits = bibleState.books.filter(b =>
        compact(b.name).startsWith(token));
    if (prefixHits.length === 1) return prefixHits[0];

    const aliasHits = [...new Set(
        [..._bookIndex.entries()]
            .filter(([k]) => k.startsWith(token))
            .map(([, b]) => b))];
    if (aliasHits.length === 1) return aliasHits[0];

    return null;
}

let _bibleNavStack = [];

const bibleState = {
    view: 'list',
    books: [],
    expandedBook: null,
    openBook: null,
    openChapter: null,
    verses: [],
    searchResults: [],
    searchQuery: '',
    activeVerse: null,
};

async function fetchBibleBooks() {
    const res = await fetch(`${API_URL}/bible/books`);
    if (!res.ok) throw new Error('Failed to load Bible books');
    bibleState.books = await res.json();
    _bookIndex = null;
}

// Reference parsing resolves book names against this list, which is otherwise
// only fetched when the Bible tab is opened. Anything that parses a reference
// from elsewhere (an order-of-service reading) must await this first, or every
// reference fails to resolve until the operator happens to visit the tab.
async function ensureBibleBooks() {
    if (!bibleState.books.length) await fetchBibleBooks();
}

async function fetchBibleChapter(bookCode, chapter) {
    const res = await fetch(`${API_URL}/bible/${encodeURIComponent(bookCode)}/${chapter}`);
    if (!res.ok) throw new Error('Failed to load chapter');
    return res.json();
}

async function fetchBibleSearch(q) {
    const res = await fetch(`${API_URL}/bible/search?q=${encodeURIComponent(q)}&limit=60`);
    if (!res.ok) throw new Error('Bible search failed');
    return res.json();
}

function buildBibleVersesArray() {
    return bibleState.verses.map(v => v.text);
}

function sendBiblePayload(payload) {
    sendSlideToProjector('bible', payload, document.getElementById('biblePreviewFrame'));
}

// `verses`: the text of every verse of the chapter, in order.
function bibleVersePayload(book, bookName, chapter, verse, text, verses) {
    return {
        text,
        label: `${chapter}:${verse}`,
        isBlank: false,
        isBible: true,
        title: `${bookName} ${chapter}:${verse}`,
        author: null,
        musical_key: null,
        songId: `bible-${book}-${chapter}`,
        songNumber: null,
        verses,
        hasPrev: false,
        hasNext: false,
    };
}

async function openBibleTab() {
    showSidebarTab('bibleTabBtn', 'biblePanel');
    if (bibleState.books.length === 0) {
        try {
            await fetchBibleBooks();
            renderBibleAccordion();
        } catch (e) {
            console.error(e);
        }
    } else {
        renderCurrentBibleView();
    }
}

function renderCurrentBibleView() {
    switch (bibleState.view) {
        case 'list':   renderBibleAccordion(); break;
        case 'search': renderBibleSearch();    break;
        default:       renderBibleAccordion(); break;
    }
}

function setBreadcrumb(segments) {
    _bibleNavStack = segments || [];
    const bc = document.getElementById('bibleBreadcrumb');
    const labelEl = document.getElementById('bibleBreadcrumbLabel');
    if (!_bibleNavStack.length) {
        bc.classList.add('hidden');
        return;
    }
    bc.classList.remove('hidden');
    labelEl.innerHTML = _bibleNavStack.map((seg, i) =>
        `<span class="breadcrumb-seg" data-idx="${i}">${escapeHtml(seg.label)}</span>` +
        (i < _bibleNavStack.length - 1 ? '<span class="breadcrumb-sep">›</span>' : '')
    ).join('');
}

function renderBibleAccordion() {
    bibleState.view = 'list';
    setBreadcrumb([]);
    const list = document.getElementById('bibleContentList');
    const scrollTop = list.scrollTop;

    // A book cell, followed by its inline chapter grid when expanded. The
    // chapter grid spans the full row (CSS grid-column: 1/-1) so it reads as
    // an accordion panel dropping out of the books grid.
    const bookCell = (b) => {
        const expanded = bibleState.expandedBook === b.code;
        let html = `
            <div class="bible-book-cell ${expanded ? 'expanded' : ''}"
                 data-code="${escapeHtml(b.code)}" title="${escapeHtml(b.name)}">
                <span class="bible-book-abbr">${escapeHtml(BOOK_ABBR[b.code] || b.name.slice(0,3))}</span>
                <span class="bible-book-name">${escapeHtml(b.name)}</span>
            </div>`;
        if (expanded) {
            html += `<div class="bible-chapter-grid">` +
                Array.from({ length: b.chapters }, (_, i) => i + 1).map(ch => {
                    const selected = bibleState.openBook?.code === b.code &&
                        bibleState.openChapter === ch;
                    return `<div class="bible-chapter-cell ${selected ? 'selected' : ''}"
                                 data-chapter="${ch}">${ch}</div>`;
                }).join('') + `</div>`;
        }
        return html;
    };

    const section = (label, books) =>
        `<div class="bible-section-label">${label}</div>` +
        `<div class="bible-book-grid">${books.map(bookCell).join('')}</div>`;

    const ot = bibleState.books.filter(b => b.code.endsWith('O'));
    const nt = bibleState.books.filter(b => b.code.endsWith('N'));
    list.innerHTML = section('Old Testament', ot) + section('New Testament', nt);
    list.scrollTop = scrollTop;
}

async function openBibleBook(code) {
    if (bibleState.expandedBook === code) {
        bibleState.expandedBook = null;
    } else {
        bibleState.expandedBook = code;
    }
    renderBibleAccordion();
}

async function openBibleChapter(chapter) {
    const code = bibleState.expandedBook;
    if (!code) return;
    const book = bibleState.books.find(b => b.code === code);
    if (!book) return;

    bibleState.openBook = book;
    bibleState.activeVerse = null;
    bibleState.openChapter = chapter;
    try {
        bibleState.verses = await fetchBibleChapter(book.code, chapter);
    } catch (e) {
        console.error(e);
        return;
    }
    renderBibleAccordion();
    renderBibleVerseGrid();
    setContentView('bible');
}

function bibleTextToHtml(text) {
    return text.split(/(\[[^\]]+\])/).map((part, i) => {
        if (i % 2 === 1) {
            const inner = escapeHtml(part.slice(1, -1));
            return `<em>${inner}</em>`;
        }
        return escapeHtml(part);
    }).join('');
}

function bibleTextPlain(text) {
    return text.replace(/\[([^\]]+)\]/g, '$1');
}

// The reference for whatever the Bible view is showing — Book Chapter:Verse
// once a verse is active, Book Chapter while only the chapter is open. Null
// when no chapter is open. Drives both the display title and the
// add-to-collection action, so the two can never disagree.
function currentBibleReference() {
    const book = bibleState.openBook;
    const ch = bibleState.openChapter;
    if (!book || ch == null) return null;
    return bibleState.activeVerse != null
        ? `${book.name} ${ch}:${bibleState.activeVerse}`
        : `${book.name} ${ch}`;
}

function renderBibleVerseGrid() {
    const book = bibleState.openBook;
    const ch = bibleState.openChapter;
    if (!book || ch == null) return;

    const ref = currentBibleReference();
    document.getElementById('bibleDisplayTitle').textContent = ref;

    const grid = document.getElementById('bibleVerseGrid');
    grid.innerHTML = bibleState.verses.map(v => `
        <div class="verse-card bible-verse-card ${bibleState.activeVerse === v.verse ? 'active' : ''}"
             data-verse="${v.verse}">
            <span class="bible-verse-num">${v.verse}</span>
            <span class="verse-card-text">${bibleTextToHtml(v.text)}</span>
        </div>
    `).join('');
}

function renderBibleSearch() {
    bibleState.view = 'search';
    setBreadcrumb([]);
    const list = document.getElementById('bibleContentList');
    if (bibleState.searchResults.length === 0) {
        list.innerHTML = '<div class="empty-state"><p>No results</p></div>';
        return;
    }
    list.innerHTML = bibleState.searchResults.map(h => `
        <div class="bible-search-hit"
             data-book="${escapeHtml(h.book)}" data-chapter="${h.chapter}" data-verse="${h.verse}">
            <span class="bible-search-ref">${escapeHtml(h.reference)}</span>
            <span class="bible-search-text">${bibleTextToHtml(h.text)}</span>
        </div>
    `).join('');
}

function projectBibleVerse(book, bookName, chapter, verse, text) {
    bibleState.activeVerse = verse;

    sendBiblePayload(bibleVersePayload(book, bookName, chapter, verse, text, buildBibleVersesArray()));

    if (bibleState.openChapter != null) renderBibleVerseGrid();
}

// The arrows and the digit keys, with scripture on screen, move within its
// chapter, wherever it was projected from (the Bible view, or a reading in the
// order of service). They used to act on the song open behind it, which put
// the song back on screen in place of the reading.

// Put `verse` of the chapter on screen in place of the verse that is there.
// Nothing happens if the chapter has no such verse. Like a song's verses,
// moving leaves a blanked screen blank. False when no scripture is on screen.
function goToLiveBibleVerse(verse) {
    const live = state.liveSlide;
    if (!live || live.kind !== 'bible') return false;
    const { payload, previewFrame } = live;
    const at = /^(\d+):(\d+)$/.exec(payload.label || '');
    if (!at) return true;
    const from = Number(at[2]);
    // The payload carries its chapter's verses in order, the first at 0.
    const text = verse >= 1 ? payload.verses?.[verse - 1] : null;
    if (text == null || verse === from) return true;
    const label = `${at[1]}:${verse}`;
    const next = {
        ...payload,
        text,
        label,
        title: String(payload.title || '').replace(/\d+:\d+$/, label),
        // A reading in the order of service names its verse here too.
        songId: String(payload.songId || '').replace(new RegExp(`-${at[1]}-${from}$`), `-${at[1]}-${verse}`),
    };
    sendSlideToProjector('bible', next, previewFrame, { keepBlank: true });
    // The Bible view marks the verse on screen, if this is its chapter.
    const inView = previewFrame === document.getElementById('biblePreviewFrame')
        && bibleState.openBook && String(bibleState.openChapter) === at[1]
        && next.title === `${bibleState.openBook.name} ${label}`;
    if (inView) {
        bibleState.activeVerse = verse;
        renderBibleVerseGrid();
    }
    return true;
}

// → / ←: the next or previous verse, stopping at the chapter's ends.
function stepLiveBible(direction) {
    const at = /^\d+:(\d+)$/.exec(state.liveSlide?.kind === 'bible' ? state.liveSlide.payload.label || '' : '');
    return goToLiveBibleVerse(at ? Number(at[1]) + direction : NaN);
}

function parseReference(query) {
    const m = normRef(query).match(REF_RE);
    if (!m) return null;
    const book = resolveBook(m[1]);
    if (!book) return null;
    const chapter = parseInt(m[2], 10);
    if (!chapter || chapter > book.chapters) return null;
    const verse = m[3] ? parseInt(m[3], 10) : null;
    return { book, chapter, verse };
}

async function loadBibleChapterReference({ book, chapter }) {
    await ensureBibleBooks();
    bibleState.expandedBook = book.code;
    bibleState.openBook = book;
    bibleState.activeVerse = null;
    bibleState.openChapter = chapter;
    bibleState.verses = await fetchBibleChapter(book.code, chapter);
    renderBibleAccordion();
    renderBibleVerseGrid();
    setContentView('bible');
}

async function lookupAndProjectReference({ book, chapter, verse }) {
    try {
        await loadBibleChapterReference({ book, chapter });
        const row = bibleState.verses.find(r => r.verse === verse);
        if (!row) return;
        projectBibleVerse(book.code, book.name, chapter, verse, row.text);
    } catch (e) {
        console.error('Reference lookup failed', e);
    }
}

function initBibleListeners() {
    document.getElementById('bibleTabBtn').addEventListener('click', openBibleTab);

    document.getElementById('bibleBreadcrumbBack').addEventListener('click', () => {
        if (_bibleNavStack.length > 0) _bibleNavStack[_bibleNavStack.length - 1].fn();
    });

    document.getElementById('bibleBreadcrumbLabel').addEventListener('click', (e) => {
        const seg = e.target.closest('.breadcrumb-seg');
        if (!seg) return;
        const fn = _bibleNavStack[parseInt(seg.dataset.idx, 10)]?.fn;
        if (fn) fn();
    });

    document.getElementById('bibleContentList').addEventListener('click', async (e) => {
        const bookCell = e.target.closest('.bible-book-cell');
        const chapterCell = e.target.closest('.bible-chapter-cell');
        const searchHit = e.target.closest('.bible-search-hit');

        if (chapterCell) {
            await openBibleChapter(parseInt(chapterCell.dataset.chapter, 10));
            return;
        }
        if (bookCell) {
            await openBibleBook(bookCell.dataset.code);
            return;
        }
        if (searchHit) {
            const book = bibleState.books.find(b => b.code === searchHit.dataset.book);
            const chapter = parseInt(searchHit.dataset.chapter, 10);
            const verse   = parseInt(searchHit.dataset.verse, 10);
            if (!book) return;
            bibleState.expandedBook = book.code;
            bibleState.openBook = book;
            await openBibleChapter(chapter);
            const row = bibleState.verses.find(r => r.verse === verse);
            if (row) projectBibleVerse(book.code, book.name, chapter, verse, row.text);
        }
    });

    document.getElementById('bibleVerseGrid').addEventListener('click', (e) => {
        const card = e.target.closest('.verse-card');
        if (!card) return;
        const v = parseInt(card.dataset.verse, 10);
        const row = bibleState.verses.find(r => r.verse === v);
        if (!row || !bibleState.openBook) return;
        projectBibleVerse(
            bibleState.openBook.code,
            bibleState.openBook.name,
            bibleState.openChapter,
            v,
            row.text
        );
    });

    let searchTimer;
    document.getElementById('bibleSearchInput').addEventListener('input', (e) => {
        const q = e.target.value.trim();
        bibleState.searchQuery = q;
        clearTimeout(searchTimer);
        if (!q) {
            if (bibleState.view === 'search') {
                renderBibleAccordion();
            }
            return;
        }
        const ref = parseReference(q);
        if (ref) {
            searchTimer = setTimeout(async () => {
                try {
                    if (ref.verse != null) {
                        await lookupAndProjectReference(ref);
                    } else {
                        await loadBibleChapterReference(ref);
                    }
                } catch (err) {
                    console.error('Reference lookup failed', err);
                }
            }, 300);
            return;
        }
        searchTimer = setTimeout(async () => {
            try {
                bibleState.searchResults = await fetchBibleSearch(q);
                renderBibleSearch();
            } catch (err) {
                console.error(err);
            }
        }, 300);
    });
}
