# Following a quotation read from the message library (prototype)

`quotes.py` hears the live rows (words of the last 6 s, once a second) and says which paragraph of the library is being read.

    lib=Messages('messages.db'); f=Quotes(lib)
    f.update(t,text,gate)   # -> events; gate=True while they sing
    f.current(t)            # the paragraph to show now, or None (20 s after its last words)
    Screen(lib,bible,bible_follower).update(t,text,gate)   # with the Bible follower: ('verse',ref), ('par',id) or None

Not in the app yet, and never tried on a real message: every score here uses Bible passages read aloud, with the King James text standing in as
"messages". No message text is kept here. `QUOTE_DATA` is a private folder holding `full/d.{base,tiny}/out` (live rows), `data/labels` and `quote/`
(gate files). Make the stand-in libraries outside the repository. Seconds of work are for a cloud machine.

**How.** Pairs of heard words are looked up in the library file's own full-text index, so nothing is built or stored beside it. The few
paragraphs that share most pairs are lined up with the last 20 s word by word (sound-alikes count half). Out of the blue a paragraph needs 10 matched words,
four in a row, 60 % of the words in between, a score of 36, and a lead of 8 over every other paragraph explaining the same words. The next paragraph
needs only 5 words, from near its beginning. Two pieces of one paragraph with an explanation between them add up. A paragraph printed twice
(85 % the same words) is not its own rival. An announced title or number only lowers the bar; nothing is shown before it is read.

| File | |
|---|---|
| `quotes.py` | the follower (`Messages`, `Quotes`), and `Screen`, which shares the screen with the Bible follower |
| `standin.py` | builds a stand-in library: `small.db` (KJV only), `full.db` (300,000 paragraphs), `nokjv.db` (sermons quoting the verses, no KJV) |
| `score.py` | real rows of `mar` and `aug`: `python score.py -v full.db mar,aug base open=30` |
| `sweep.py`, `noise.py`, `arms.py` | many settings; chance scores; false announcements in ordinary preaching |
| `sim.py` | made-up readings with made-up mishearings and announcements |
| `both.py` | Bible and quotations together on the real rows, library without the KJV chapters |
| `gate.py`, `wer.py`, `trace.py` | singing gate for the rows; measured mishearing rate; what it thinks second by second |

## Results, 25 Dec 2026

Real rows, `base` engine. The "quotations" are Bible passages read aloud, against libraries in which the KJV stands as messages.
33 paragraphs were read, many only in part (15 to 50 words); 17 of them for 50 words or more. 2.85 h of speech.

| Library | Service | Found | of those 50+ words | Delay median / 9 of 10 | Right paragraph up while reading | Wrong paragraphs |
|---|---|---|---|---|---|---|
| full, 300,000 | `mar` | 11 of 16 | 8 of 9 | 13.5 / 91.5 s | 227 of 427 s | 0 |
| full, 300,000 | `aug` | 10 of 17 | 7 of 8 | 12.8 / 49.7 s | 190 of 425 s | 0 |
| KJV only, 8,364 | `mar` | 13 of 16 | 9 of 9 | 12.5 / 73.5 s | 245 of 427 s | 1 (0.8 an hour) |
| KJV only, 8,364 | `aug` | 13 of 17 | 8 of 8 | 12.8 / 49.7 s | 218 of 425 s | 0 |
| full, `tiny` engine | `mar` | 10 of 16 | 8 of 9 | 17.9 / 91.5 s | 207 of 427 s | 0 |
| full, `tiny` engine | `aug` | 8 of 17 | 7 of 8 | 11.0 / 59.5 s | 117 of 425 s | 0 |

During readings a wrong paragraph (mostly the one before or its parallel) was up 7 s in `mar` and 4 s in `aug`, full library. The wrong one in the table is 2 Chronicles 9 for 1 Kings 10, nearly the same words. With the KJV-only library `mar` also has 2 showings of the right paragraph
when the preacher went back to a phrase after the reading; they are counted apart. The longest delays are readers who stop to explain
after a few words, and passages of which the library holds a second copy: it waits until only one fits.

Tuned on one, scored on the other (full library, 8 settings; fewest wrong or merely alluded to, then most seconds right):

| Tuned on | Setting | Other service | Found | Right | Wrong |
|---|---|---|---|---|---|
| `mar` | open 36, 10 words, margin 6 | `aug` | 10 of 17 | 191 of 425 s | 0 |
| `aug` | open 24, 8 words, margin 6 | `mar` | 13 of 16 | 235 of 427 s | 1 (0.8 an hour) |

The rules themselves were shaped while looking at both services, so this is kinder than a new service would be. The default is 36 / 10 / 8.

Made-up readings (25, two or three paragraphs each, full library, 0.45 h; mishearings invented too; the engine got 71 % of the words of the real readings right, `tiny` 64 %):

| Words misheard | Before it | First paragraph found | after median / 9 of 10 | Next paragraph after | Right / wrong while reading |
|---|---|---|---|---|---|
| 20 % | nothing | 25 of 25 | 12.0 / 16.0 s | 3.4 s | 86 % / 0 |
| 30 % | nothing | 24 of 25 | 14.0 / 21.0 s | 4.5 s | 82 % / 0 |
| 40 % | nothing | 25 of 25 | 16.0 / 25.0 s | 5.2 s | 80 % / 0 |
| 30 % | title | 25 of 25 | 12.4 / 15.9 s | 4.4 s | 84 % / 0 |
| 30 % | title and number | 25 of 25 | 12.5 / 17.1 s | 4.2 s | 85 % / 0 |
| 30 % | title of another message | 25 of 25 | 12.9 / 20.4 s | 4.2 s | 83 % / 0 |
| 30 %, KJV paragraphs | nothing | 25 of 25 | 19.0 / 27.0 s | 5.1 s | 71 % / 2 % |
| 30 %, setting 24 / 8 / 6 | nothing | 25 of 25 | 10.0 / 12.0 s | 4.5 s | 87 % / 0 |

Titles were misheard at the same rate and made out only 9 times in 25. For those 9 the first paragraph came after 8.4 s with the title
and 4.6 s with title and number. In 2.85 h of real speech nothing was taken for an announcement of a (made-up) title.

Work per second of sound at 300,000 paragraphs, this Python, one core of a busy machine: mean 14 to 18 ms, 99 of 100 under 80 ms, worst 160 ms (made-up
readings: 30 and 236 ms). Memory 84 MB, half a second to open. Not measured: a real two-core 4 GB computer, or a slow disk just after starting.

**With the Bible follower** (`Screen`). A paragraph takes the screen only with words of its own that no Bible verse explains; a verse the
paragraph itself holds or names does not take the screen from it; any other verse does. Library without the KJV but with sermons quoting every verse
read: quotations alone would have been up 286 s (`mar`) and 188 s (`aug`); with `Screen` no paragraph was, and every second of the Bible
follower's verses stayed. The last two rules of `Screen` were made to remove one 4 s mistake on each of these services, so this is no blind result.
Made-up quotations with a whole verse inside: 24 of 25 found (25 without `Screen`), after 17.0 s (15.0), right 77 % (80 %), a verse up instead 6 % of the time.

## What the stand-in cannot tell

- Real quotations: nobody's reading of a real message paragraph has been tested. Both services hold some whose text is not here.
- A preacher who talks like the library. These two were measured against the KJV and text cut from it, not against the phrases they really borrow. Wrong
  paragraphs per hour can only be known with the real file. This is the biggest open question.
- How often the real speaker tells the same story in the same words. The stand-in has 3 to 4 half-copies of every KJV paragraph, probably harsher; its new text is
  spliced every few words and makes no sense, so its phrases repeat but its stories do not. All its words are KJV words (12,457; a real library has more).
- Modern spoken English should be heard better than the KJV. Real titles are longer and fewer share a word.

## When the real library file is here

1. `python score.py -v real.db`: it holds no KJV, so give it an empty `real.db.json` (`{"at":{}}`); the found and missed counts then mean nothing. Every paragraph it shows is to be judged by hand: a real quotation, or wrong.
2. Real quotations seem to begin near these moments; label them by ear first: `mar` 4204, 7065; `aug` 3897, 4240, 4744, 5213 s.
3. `noise.py real.db`: chance scores must stay well under 36 (here at most 22). If the preacher's own phrases go higher, raise `open` and `words`.
4. Speed, memory, words too common to look up (`common`, 3,000 paragraphs), and the first seconds after a cold start, on the smallest computer.
5. Paragraph lengths and numbers: very short paragraphs (under 10 words) can only be reached from the one before. Repeated or missing numbers. Several editions of one message (`twin`).
6. `arms.py real.db`: titles that are everyday words. Then tune on one service, score on the other, and freeze before a new recording.
