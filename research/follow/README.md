# Follow: test bench

Simulates HymnBeam following a recorded service, and scores it. Nothing here ships in the app.

**Never commit recordings, transcripts, song texts or message texts.** They live outside the repo, in the
folder named by `FOLLOW_DATA`: `songs.json` (a library export), `wav/<service>.wav` (16 kHz mono) and `out/`.

| File | What it does |
|---|---|
| `asr.py` | Hears the service as a live follower would: the last few seconds, over and over |
| `big.py` | Slow, much larger model; its word times are the reference until a person's timing replaces it |
| `match.py` | Which song do these misheard words belong to? |
| `follow.py` | Where in the song are we? Belief over slide, place in slide and verse length, with a slide-order prior |
| `drive.py` | The live loop: text in, slide decisions out. Uses only what was heard up to each moment |
| `lyricfit.py` | How well do the known lyrics fit the sound itself? Extra evidence for `follow.py`; off unless asked for |
| `sing.py` | Are people singing? Song slides change only while they are |
| `bible.py` | Which Bible verse was announced or is being read? |
| `ref.py`, `score.py` | Reference verse times (with a list of corrections by hand, `FIX`), and the score |

Scores: *on time* = the right slide is up 1.5 s after a verse's first word. *Wrong slide* = a slide chosen that
is not the one being sung within 3 s either side.

## Services

| Key | Date | Use |
|---|---|---|
| `aug` | 24 Aug 2025 | Tuning |
| `mar` | 15 Mar 2026 | Tuning (20 minutes of singing) |
| `jan` | 18 Jan 2026 | Check only: never tune on it, never read its errors to fix them |
| later services | not received | Final score only |

## Results, 24 Dec 2026

Slide up 1.0 s after the decision, corrected reference (`FIX` in `ref.py`), no order of service given.

| Service | Status | On time | Real slide changes on time | Right slide, of singing time | Wrong slides |
|---|---|---|---|---|---|
| `mar` | tuned on | 24 of 31 | 21 of 28 | 81% | 9 |
| `aug` | tuned on | 26 of 47 | 24 of 44 | 80% | 5 |
| `jan` | **untouched, first run** | **16 of 25** | **5 of 12** | **65%** | **5** |

*Real slide changes* leaves out a verse sung again while its slide is already up, which cannot be missed. `jan`'s
verse times were corrected from the big-model transcript alone, before the follower had been run on it.

Earlier: the first tracker had 10 of 31 on `mar` and 18 of 47 on `aug`; the second had 24 of 31 and, before it had been
tuned on `aug` at all, 21 of 47 there. Slides changed while nobody was singing, over whole services: 66 and 57 before
the singing gate, 1 and 5 with it. No setting yet gets below one wrong slide a service.

## Known lyrics against the sound (`check.py --fit`)

Text asks Whisper which words it heard. `lyricfit.py` asks how likely each two-line piece of the song's lyrics is, given
the sound, minus the same for unrelated singing. It needs `FIT_BIN` (see `../engine/fit`) and `FIT_MODEL`.

Same windows of 6 s, singing only, right slide of the song (chance is 14-50%):

| | `mar` | `aug` |
|---|---|---|
| Words heard, matched to the lyrics | 55% | 46% |
| Lyrics against the sound | 80% | 80% |
| New slide recognised 2 s after its first word: words / sound | 36% / 68% | 30% / 85% |

Follower, no order of service, 1.0 s delay. `mar` and `aug` were both used to choose the settings:

| | On time | Real slide changes | Right slide, of singing time | Wrong slides |
|---|---|---|---|---|
| `mar`, words only | 24 of 31 | 21 of 28 | 81% | 9 |
| `mar`, with `--fit` | 23 of 31 | 20 of 28 | 83% | 10 |
| `aug`, words only | 26 of 47 | 24 of 44 | 80% | 5 |
| `aug`, with `--fit` | 37 of 47 | 34 of 44 | 87% | 6 |

With settings chosen on `mar` alone, `aug` had 33 on time, 88% right and 14 wrong slides. Not yet run on `jan`.
