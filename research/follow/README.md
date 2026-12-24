# Follow: test bench

Simulates HymnBeam following a recorded service, and scores it. Nothing here ships in the app.

**Never commit recordings, transcripts, song texts or message texts.** They live outside the repo, in the
folder named by `FOLLOW_DATA`: `songs.json` (a library export), `wav/<service>.wav` (16 kHz mono) and `out/`.

| File | What it does |
|---|---|
| `asr.py` | Hears the service as a live follower would: the last few seconds, over and over |
| `big.py` | Slow, much larger model; its word times are the reference until a person's timing replaces it |
| `match.py` | Which song do these misheard words belong to? |
| `follow.py` | Where in the song are we? Word-level tracker with tempo and verse-order priors |
| `drive.py` | The live loop: text in, slide decisions out. Uses only what was heard up to each moment |
| `ref.py`, `score.py` | Reference verse times, and the score |

Scores: *on time* = the right slide is up 1.5 s after a verse's first word. *Wrong slide* = a slide chosen that
is not the one being sung within 3 s either side.

## Services

| Key | Date | Use |
|---|---|---|
| `aug` | 24 Aug 2025 | Tuning |
| `mar` | 15 Mar 2026 | Tuning (20 minutes of singing) |
| `jan` | 18 Jan 2026 | Check only: never tune on it, never read its errors to fix them |
| later services | not received | Final score only |

First result (`mar`, tuned on, 24 Dec 2026): 12 of 34 verses on time, right slide 65% of singing time,
10 wrong slides, 5 of 5 songs found.
