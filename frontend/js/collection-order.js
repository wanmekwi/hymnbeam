// Changing the order of the open collection: dragging an item to its new
// place, the up and down buttons, and saving the order. And keeping the
// service's place in it while its items are moved and removed.
//
// The drag is made of pointer events rather than the browser's own drag and
// drop, which looks and behaves differently in the two webviews and has no
// touch. With a mouse a row is dragged by any part of it; with a finger by
// its grip alone, so that a finger anywhere else still scrolls the list.

const ORDER_DRAG_START_PX = 5;          // a click may wander this far and still be a click
const ORDER_DRAG_EDGE_PX = 40;          // this near the list's end, it scrolls
const ORDER_DRAG_SCROLL_PX_S = 700;     // as fast as this, at the very end

// The drag under way: {entryId, pointerId, startX, startY, y, started, slot,
// frame, frameAt}. `slot` is the gap it would drop into: 0 is above the first
// item, and the number of items is below the last.
let orderDrag = null;
// The browser may send a click when a drag ends. It is not one: it must not
// project the item that was dropped, or the one it was dropped on.
let orderDragEnded = false;

const orderList = () => document.getElementById('collectionSongItems');
const orderRows = () => [...orderList().querySelectorAll('.collection-song-item')];


function startOrderDrag(e) {
    orderDragEnded = false;
    if (orderDrag || e.button !== 0 || !state.openCollection) return;
    const row = e.target.closest('.collection-song-item');
    if (!row || e.target.closest('.collection-song-controls')) return;
    if (e.pointerType === 'touch' && !e.target.closest('.collection-song-grip')) return;
    orderDrag = {
        entryId: Number(row.dataset.entryId), pointerId: e.pointerId,
        startX: e.clientX, startY: e.clientY, y: e.clientY, started: false, slot: null,
    };
    window.addEventListener('pointermove', moveOrderDrag);
    window.addEventListener('pointerup', dropOrderDrag);
    window.addEventListener('pointercancel', cancelOrderDrag);
    // Before the operator shortcuts see it: Escape puts the item back, and
    // must not clear the display as well.
    window.addEventListener('keydown', escapeOrderDrag, true);
}


function moveOrderDrag(e) {
    if (!orderDrag || e.pointerId !== orderDrag.pointerId) return;
    // Let go somewhere this window was not told about.
    if (e.buttons === 0) { endOrderDrag(); return; }
    orderDrag.y = e.clientY;
    if (!orderDrag.started) {
        if (Math.hypot(e.clientX - orderDrag.startX, e.clientY - orderDrag.startY) < ORDER_DRAG_START_PX) return;
        orderDrag.started = true;
        // The list, not the row: the row is replaced whenever the list is drawn.
        orderList().setPointerCapture?.(orderDrag.pointerId);
        orderDrag.frame = requestAnimationFrame(scrollOrderDrag);
    }
    drawOrderDrag();
}


// Near the top or bottom of a list longer than the sidebar, keep it moving.
function scrollOrderDrag(now) {
    if (!orderDrag) return;
    const seconds = Math.min(0.05, (now - (orderDrag.frameAt ?? now)) / 1000);
    orderDrag.frameAt = now;
    const list = orderList();
    const box = list.getBoundingClientRect();
    const above = box.top + ORDER_DRAG_EDGE_PX - orderDrag.y;
    const below = orderDrag.y - (box.bottom - ORDER_DRAG_EDGE_PX);
    const pull = above > 0 ? -above : below > 0 ? below : 0;
    if (pull) {
        const share = Math.max(-1, Math.min(1, pull / ORDER_DRAG_EDGE_PX));
        const was = list.scrollTop;
        list.scrollTop += share * ORDER_DRAG_SCROLL_PX_S * seconds;
        if (list.scrollTop !== was) drawOrderDrag();
    }
    orderDrag.frame = requestAnimationFrame(scrollOrderDrag);
}


// Mark the item being dragged and the gap it would drop into. Also called
// when the list is drawn afresh under a drag, as the remote can cause.
function drawOrderDrag() {
    const rows = orderRows();
    const from = orderDrag?.started ? rows.findIndex(r => Number(r.dataset.entryId) === orderDrag.entryId) : -1;
    let slot = null;
    if (from !== -1) {
        slot = rows.filter(r => {
            const box = r.getBoundingClientRect();
            return orderDrag.y > box.top + box.height / 2;
        }).length;
        // The gaps on either side of it are where it already is.
        if (slot === from || slot === from + 1) slot = null;
        orderDrag.slot = slot;
    }
    orderList().classList.toggle('reordering', from !== -1);
    rows.forEach((row, i) => {
        row.classList.toggle('dragging', i === from);
        row.classList.toggle('drop-before', i === slot);
        row.classList.toggle('drop-after', slot === rows.length && i === rows.length - 1);
    });
}


function dropOrderDrag(e) {
    if (!orderDrag || e.pointerId !== orderDrag.pointerId) return;
    if (orderDrag.started) {
        orderDrag.y = e.clientY;
        drawOrderDrag();
    }
    const { entryId, started, slot } = orderDrag;
    endOrderDrag();
    if (!started || slot === null) return;
    const from = state.openCollection?.songs.findIndex(s => s.id === entryId) ?? -1;
    // Taking it out closes its own gap up, so every later one is a place less.
    if (from !== -1) moveCollectionEntry(entryId, slot > from ? slot - 1 : slot);
}


function cancelOrderDrag(e) {
    if (orderDrag && e.pointerId === orderDrag.pointerId) endOrderDrag();
}


function escapeOrderDrag(e) {
    if (e.key !== 'Escape' || !orderDrag?.started) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    endOrderDrag({ released: false });
}


// `released`: the button is up, so the click, if there is one, comes at once.
// After Escape it comes whenever the button is let go.
function endOrderDrag({ released = true } = {}) {
    cancelAnimationFrame(orderDrag.frame);
    orderDragEnded = orderDrag.started;
    if (released) setTimeout(() => { orderDragEnded = false; }, 50);
    orderDrag = null;
    window.removeEventListener('pointermove', moveOrderDrag);
    window.removeEventListener('pointerup', dropOrderDrag);
    window.removeEventListener('pointercancel', cancelOrderDrag);
    window.removeEventListener('keydown', escapeOrderDrag, true);
    drawOrderDrag();
}


function initCollectionOrder() {
    orderList().addEventListener('pointerdown', startOrderDrag);
    orderList().addEventListener('click', (e) => {
        if (!orderDragEnded) return;
        orderDragEnded = false;
        e.preventDefault();
        e.stopPropagation();
    }, true);
}


// The up and down buttons.
async function moveCollectionSong(entryId, direction) {
    const from = state.openCollection?.songs.findIndex(s => s.id === entryId) ?? -1;
    if (from !== -1) await moveCollectionEntry(entryId, from + direction);
}


// Put an item of the open collection at another place in it. The list shows
// it at once; what is on screen, and the service's place, stay with the item
// they were on.
async function moveCollectionEntry(entryId, to) {
    const open = state.openCollection;
    if (!open) return;
    const from = open.songs.findIndex(s => s.id === entryId);
    if (from === -1 || to === from || to < 0 || to >= open.songs.length) return;

    const currentId = open.songs[state.collectionPosition]?.id;
    const songs = [...open.songs];
    songs.splice(to, 0, ...songs.splice(from, 1));
    open.songs = songs;
    if (state.collectionGap !== null) {
        if (from < state.collectionGap) state.collectionGap--;
        if (to < state.collectionGap) state.collectionGap++;
    }
    keepCollectionPosition(currentId);
    renderCollectionDetail({ reveal: entryId });

    const saved = await saveCollectionOrder(open.id, songs.map(s => s.id));
    if (saved) return;
    updateStatus('Could not move the item');
    await reloadOpenCollection(open.id);    // the order as it is stored
}


// Show a collection as it is stored, if it is still the one open, with the
// service's place staying with the item it is on. If that item has been taken
// out, the service goes on from the gap it left, not from the first item.
async function reloadOpenCollection(collectionId) {
    if (!sameCollectionId(state.openCollection?.id, collectionId)) return;
    const was = state.collectionPosition;
    const currentId = state.openCollection.songs[was]?.id;
    await openCollectionDetail(collectionId, { showView: false });
    if (currentId == null || !sameCollectionId(state.openCollection?.id, collectionId)) return;
    keepCollectionPosition(currentId);
    if (state.collectionPosition === -1) state.collectionGap = was;
    renderCollectionDetail();
}


// The item Next (1) or Previous (-1) goes to, or -1 if there is none.
function collectionStepTarget(direction) {
    const { openCollection, collectionPosition: pos, collectionGap: gap } = state;
    const to = pos === -1 && gap !== null ? (direction > 0 ? gap : gap - 1) : pos + direction;
    return to >= 0 && to < (openCollection?.songs.length ?? 0) ? to : -1;
}


function keepCollectionPosition(entryId) {
    state.collectionPosition = entryId == null ? -1 : state.openCollection.songs.findIndex(s => s.id === entryId);
}


// Each save carries the whole order, so they go one at a time: of two quick
// moves, the second must be the one that stands. Resolves to whether the order
// is stored, which a later save settles for the ones before it.
let collectionOrderSaves = Promise.resolve(true);
function saveCollectionOrder(collectionId, order) {
    const save = collectionOrderSaves.then(async () => {
        try {
            const response = await fetch(`${API_URL}/collections/${collectionId}/reorder`, {
                method: 'PUT',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ order })
            });
            if (!response.ok) throw new Error(`${response.status}`);
            return true;
        } catch (e) {
            console.error('saveCollectionOrder:', e);
            return save !== collectionOrderSaves;
        }
    });
    collectionOrderSaves = save;
    return save;
}
