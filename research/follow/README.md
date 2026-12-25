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
| `quotes/` | Which paragraph of the imported message library is being read? Prototype, see its README |
| `noise.py` | The score again, 8 times, each run losing a tenth of the passes: how much of a result is luck? |
| `ref.py`, `score.py` | Reference verse times (with a list of corrections by hand, `FIX`), and the score |

Scores: *on time* = the right slide is up 1.5 s after a verse's first word. *Wrong slide* = a slide chosen that
is not the one being sung within 3 s either side.

## Services

| Key | Date | Use |
|---|---|---|
| `aug` | 24 Aug 2025 | Tuning |
| `mar` | 15 Mar 2026 | Tuning (20 minutes of singing) |
| `jan` | 18 Jan 2026 | Check only: never tune on it, never read its errors to fix them. Its blind tests are used up |
| later services | not received | Final score only |

## Whole services, 25 Dec 2026

**These replace the `mar` and `aug` scores below**, which covered only the songs then in `SEG`. A check of the sound that never saw
the follower's output found five more library songs (`mar` 822, 886, 615; `aug` 315, 96), one more slide pair at the end of 738, one
chorus before 520, and that five of eight song ends were wrong; `ref.py` now has them. Rows cover both services almost whole, talk
included (`mar` lacks its first 9 minutes and about 12 more, without songs). App's engine, words only, 1.0 s delay, single runs, on time and wrong slides:

| | Old rules | New rules | Old, order of service | New, order of service |
|---|---|---|---|---|
| base `mar` (54) | 33, 21 | 32, 15 | 37, 22 | 37, 15 |
| base `aug` (59) | 30, 24 | 32, 12 | 32, 25 | 32, 12 |
| tiny `mar` (54) | 29, 16 | 31, 14 | 35, 16 | 34, 15 |
| tiny `aug` (59) | 26, 23 | 24, 18 | 31, 18 | 28, 14 |
| **base, only the five new songs (28)** | 14, 10 | 14, 9 | | |
| **tiny, only the five new songs (28)** | 13, 10 | 11, 10 | | |

With a tenth of the passes lost (8 runs, base, no order of service) the mean number of wrong slides goes from 18.8 to 14.0 on `mar` and
from 23.1 to 11.9 on `aug`; on time from 33.1 to 31.6 and from 31.9 to 31.5.

Nothing had been tuned on the five new songs, and there the retuned rules gain next to nothing. `jan`, also never tuned on, did
gain (11 to 4, songs only). So take the improvement on the tuned songs as partly fitted to them. No slide changed during preaching;
outside songs most wrong slides come as a song is announced or just after it has ended. A new song also shows two weak spots: turning
6 to 9 s early (615), and finding one-slide songs late (886, 315). `jan`'s song ends have not been rechecked.

### Tried and rejected: four more decision rules

Aimed at turns just after a song and songs shown when only announced: (1) a song named at under half the loudness of late is only
announced, unless it stays the clear choice for 10 s; (2) after the last verse a turn back to a verse needs `jump`, not `over`;
(3) after 30 s without singing the song is dropped; (4) no turn on the clock alone once no word of the slide was heard for 30 s.
Chosen on `mar` and `aug` among some 90 settings, then scored once on `jan`, frozen. On time, wrong slides; means of 8 lossy runs:

| base, no order of service | Before | With the four rules |
|---|---|---|
| `mar` (54) | 31.6, 14.0 | 33.2, 9.0 |
| `aug` (59) | 31.5, 11.9 | 32.9, 7.6 |
| `jan` (25), **held out**, single run | 15, 4 | **9, 6** |
| `jan`, mean wrong | 4.5 | 5.9 |

Better on both tuned services, worse on the held-out one, so not adopted. Which rule fails on `jan` was not looked into: that would be
tuning on it. Two services are now too few to choose rules with; try these again when there are more recordings.

### Tried and rejected: the lyric fit on top of the present rules

The fit with a smaller budget (about 5 pieces a pass, 10 at most) and the present decision rules. Settings chosen on `mar` and `aug`, frozen, then scored once
on `jan`. Fixed beforehand: adopt only if `jan` gets no worse and the five new songs gain verses on time without more wrong slides. On time, wrong slides:

| `jan`, 25 verses, **held out** | Words only | With the fit |
|---|---|---|
| base | 15, 4 | **13, 7** |
| base, with the order of service | 17, 4 | **15, 9** |
| base, mean wrong of 8 lossy runs | 4.5 | 7.3 |
| tiny | 10, 7 | 10, 4 |
| tiny, with the order of service | 16, 6 | 12, 4 |
| tiny, mean wrong of 8 lossy runs | 6.3 | 4.9 |

On the songs it was tuned on (means of 8) `aug` gained some 9 verses with base and 11 with tiny; `mar` gained none and had 1.4 more wrong slides with base.
On `jan` base got worse in every way, so the fit is not adopted. With tiny it had fewer wrong slides, but lost four verses when
given the order of service. The new songs were not scored: the run was stopped at its time limit, and `jan` had already settled it.
The code here now holds these settings (`--fit`, also in `noise.py`), to try again with more recordings. Without `--fit` nothing changed.
The older fit tables below were made with the code of commit `408d5f7`.

## Decisions retuned on the app's own words, 25 Dec 2026 (later the same day)

Only the decision rules in `drive.py` changed, not the tracker. Tuned on `mar` and `aug` alone. Words only, 1.0 s delay, no order of service; means of 8 runs that each lose a tenth of the passes (`noise.py`),
range in brackets:

| Service | Model | On time before / now | Wrong slides before | Wrong slides now |
|---|---|---|---|---|
| `mar` | base | 23.8 / 23.6 of 33 | 10.9 (9-12) | 5.4 (4-7) |
| `aug` | base | 26.3 / 26.6 of 48 | 19.0 (17-22) | 7.8 (5-11) |
| `mar` | tiny | 19.8 / 21.4 of 33 | 6.8 (4-8) | 5.3 (3-7) |
| `aug` | tiny | 23.1 / 20.9 of 48 | 15.3 (10-20) | 10.3 (7-15) |

* `doubt`, `cap`: the worse the words of the last 5 s or so fit the song (`Track.grip`), the surer a turn must be, up to `cap`.
* `jump=.9` (was .6): a turn to a slide that does not usually come next must be all but certain.
* `plus=1` (was .5): more evidence to leave a song for another.
* `lead=.9` (was .6): look a little further ahead, which wins back some of the time the caution costs.

The price: `aug` with tiny loses two verses, and with faster-whisper's words four. With the sound (`--fit`) only `doubt` differs (`PFIT`).

**Held-out service.** `jan` was scored once afterwards, everything frozen (it had been scored before with the older rules):

| `jan`, 25 verses | On time before / now | Wrong slides before / now | Mean of 8 runs, wrong before / now |
|---|---|---|---|
| base | 15 / 15 | 11 / 4 | 11.1 / 4.5 |
| base, with the order of service | 16 / 17 | 7 / 4 | |
| tiny | 10 / 10 | 6 / 7 | 7.5 / 6.3 |
| tiny, with the order of service | 15 / 16 | 9 / 6 | |

All three services, base, single runs: 65 of 106 on time and 18 wrong (was 63 and 43); with the order of service 69 and 18
(was 69 and 38). That is what the lyric fit gave with the old rules, at no cost in computing. Combined, they failed on `jan` (see above).

## Results with the app's own engine, before that retuning, 25 Dec 2026

**These replace the faster-whisper scores below.** The research rows (`asr.py`) come from faster-whisper; the app
hears through whisper.cpp with a different build of `base.en`, and words the same sound differently. Same follower, same
corrected reference, rows from `../engine` (`bench`), words only, 1.0 s delay, no order of service:

| Service | Model | On time | Real slide changes | Right slide, of singing time | Wrong slides | Wrong, 1 pass in 10 lost: mean (range of 8 runs) |
|---|---|---|---|---|---|---|
| `mar` | base | 24 of 33 | 21 of 30 | 85% | 12 | 10.9 (9-12) |
| `aug` | base | 24 of 48 | 22 of 44 | 76% | 20 | 19.0 (17-22) |
| `jan` | base | 15 of 25 | 5 of 12 | 63% | 11 | 11.1 (8-15) |
| `mar` | tiny | 20 of 33 | 18 of 30 | 77% | 7 | 6.8 (4-8) |
| `aug` | tiny | 21 of 48 | 18 of 44 | 62% | 19 | 15.3 (10-20) |
| `jan` | tiny | 10 of 25 | 5 of 12 | 51% | 6 | 7.5 (4-11) |

The follower was tuned on faster-whisper's words, so part of the gap is tuning to the wrong engine: tune on these rows from
now on. Single wrong-slide counts are fragile (faster-whisper's 5 on `aug` averages 11 with a tenth of the passes lost);
quote the mean as well. `jan` was scored for the record, not to choose anything.

Over the whole of `aug` and `mar` with base: 5 slides changed during labelled talk or prayer, none of them in the 1.7 h of
preaching, and 10 more in the last minutes of the services, which have no labels.

Bible verses on the same rows, `aug` and `mar` together: read aloud 77 of 79 with base, 73 of 79 with tiny; false verses
3 and 4 in 2.8 h; announced verse numbers 21 of 21 with both.

### Lyric fit with the app's own engine

On time, wrong slides; same rows, frozen follower, words and fit by the same model. `jan` was not used to choose anything,
but had been scored before with other rows, so this is a repeat on held-out data, not a first look.

| Model | Order of service | Setting | `mar` (33) | `aug` (48) | `jan` (25) | All (106) |
|---|---|---|---|---|---|---|
| base | no | words only | 24, 12 | 24, 20 | 15, 11 | 63, 43 |
| base | no | `guess=.5` | 22, 8 | 33, 9 | 14, 8 | 69, 25 |
| base | no | `guess=.7` | 16, 7 | 23, 6 | 15, 4 | 54, 17 |
| base | yes | words only | 27, 11 | 26, 20 | 16, 7 | 69, 38 |
| base | yes | `guess=.5` | 23, 7 | 33, 9 | 15, 2 | 71, 18 |
| base | yes | `guess=.7` | 17, 5 | 23, 4 | 16, 1 | 56, 10 |
| tiny | no | words only | 20, 7 | 21, 19 | 10, 6 | 51, 32 |
| tiny | no | `guess=.5` | 20, 3 | 31, 11 | 10, 6 | 61, 20 |
| tiny | no | `guess=.7` | 14, 2 | 16, 8 | 10, 5 | 40, 15 |

With base the fit cuts wrong slides on all three services, `jan` included, for about the same number on time; with tiny it
does nothing for `jan`, where only 3 of 7 songs are found. This reverses the verdict further down, which rests on
faster-whisper's words. Single runs: no lost-pass means yet for the fit.

## Results with faster-whisper's words, 24 Dec 2026

Slide up 1.0 s after the decision, corrected reference (`FIX` in `ref.py`), no order of service given.

| Service | Status | On time | Real slide changes on time | Right slide, of singing time | Wrong slides |
|---|---|---|---|---|---|
| `mar` | tuned on | 25 of 33 | 22 of 30 | 84% | 6 |
| `aug` | tuned on | 27 of 48 | 24 of 44 | 80% | 5 |
| `jan` | **untouched, first run** | **16 of 25** | **5 of 12** | **65%** | **5** |

*Real slide changes* leaves out a verse sung again while its slide is already up, which cannot be missed. `jan`'s
verse times were corrected from the big-model transcript alone, before the follower had been run on it.

**Reference corrected late on 24 Dec.** A separate check of the sound, by words and by tune and without seeing the
follower's output, found that the reference ended two songs too early: `mar` lacked a verse and a chorus (19:50 to
20:53), `aug` a chorus (11:24) and a verse that has no slide. Six verse starts picked at random agreed within 0.8 s. The missing part
of `mar` had not been played to the follower either; now it has. Before, `mar` had 24 of 31 and 9 wrong, `aug` 26 of 47
and 5. Other song ends have not been checked.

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

The sound now does three things: it follows the song, it must agree before a new song is shown (and may start one before
the words do), and it tells a turn that was *heard* from one that is only *foreseen*. An old computer must keep up, so a
pass scores at most 15 pieces (8 to 10 on average): the likeliest first, the others in turn.

One setting says how careful to be: `guess`, how sure a turn must be before the new slide has been heard
(`check.py --fit guess=.7`). No order of service, 1.0 s delay, words by `base.en`, 24 Dec 2026. *Seen* = right slide up
within 4 s of the first word. Both services were used for tuning. This table is from before the reference was corrected:

| | `mar` on time (of 31) | seen (of 34) | wrong slides | `aug` on time (of 47) | seen (of 49) | wrong slides |
|---|---|---|---|---|---|---|
| Words only | 24 | | 9 | 26 | | 5 |
| `guess=0` | 22 | 23 | 5 | 37 | 39 | 12 |
| `guess=.5` (default) | 21 | 23 | 5 | 36 | 39 | 9 |
| `guess=.6` | 16 | 22 | 4 | 29 | 36 | 7 |
| `guess=.7` | 15 | 22 | 3 | 23 | 35 | 4 |
| `guess=.75` | 12 | 21 | 2 | 16 | 34 | 3 |
| `guess=.8` | 12 | 21 | 1 | 10 | 33 | 2 |

Against the corrected reference, on time and wrong slides:

| | `mar` (of 33) | `aug` (of 48) |
|---|---|---|
| Words only | 25, 6 | 27, 5 |
| `guess=.5` | 22, 5 | 36, 8 |
| `guess=.7` | 16, 3 | 24, 4 |

Settings chosen on one service, scored on the other: `mar` to `aug` 36 on time, 11 wrong; `aug` to `mar` 21 on time,
5 wrong. Fit with `tiny.en`: 35 and 12, 22 and 4.

**Untouched service.** `jan` was then run once, with everything frozen at the state above and the two `guess` values
chosen beforehand. *Same words* does not count a slide as wrong when it shows the same words as the right one:

| `jan`, no order of service | On time (of 25) | Real slide changes (of 12) | Wrong slides | Wrong, same words | Songs found (of 7) |
|---|---|---|---|---|---|
| Words only | 16 | 5 | 5 | 5 | 4 |
| `guess=.5` | 12 | 4 | 5 | 4 | 4 |
| `guess=.7` | 16 | 5 | 2 | 1 | 4 |

So the gain on `aug` did not carry over: at `guess=.5` the fit was no better than words alone, and worse on time. The
careful setting kept the words' timing with fewer wrong slides, but it was late on both tuning services, and 25 verses
cannot settle it. Over all three services (106 verses, corrected reference): words 68 on time and 16 wrong, `.5` 70 and 18, `.7` 56 and 9.
With the order of service given, `.5` had 12 and 3, `.7` 16 and 2, words 16 and 5. The fit therefore stays out of the
app for now. `jan` is used up as a blind test for songs too; the next one needs new recordings.

## Bible verses (`bible.py`), 24 Dec 2026

Fed the live rows (last 6 s, once a second, `gate()` on), `Follower` joins the overlapping windows into one running text
of the last 18 s, parses references in the last 10 s, and lines the words up with the verses. A number that is the
last thing heard waits for the next window ("chapter twenty" may become twenty-one). Once a verse is up, other verses
are judged only by words said since it began, and going back within a chapter needs full proof.

| Service, live rows | Speech | Verses read aloud found | False verses per hour | Delay after the number, median / worst | Delay after the first words, no number, median / worst |
|---|---|---|---|---|---|
| `aug` before | 1.53 h | 40 of 44 | 1.3 | 0.4 / 2.5 s | 3.0 / 43.7 s |
| `aug` now | 1.53 h | **44 of 44** | **0** | 1.4 / 4.5 s | 3.0 / 43.7 s |
| `mar` before | 1.26 h | 27 of 35 | 4.0 | 0.4 / 24.3 s | 2.9 / 14.5 s |
| `mar` now | 1.26 h | **33 of 35** | **2.4** | 1.3 / 8.0 s | 2.9 / 14.5 s |

Both services were tuned on. Words can only be placed to about a second, and decoding time is not included. No verse
was put up in 36 minutes of hymns, gate on or off; but with perfectly heard lyrics and no gate 30 of 375 library songs
would have put one up, so the gate must stay. The verse labels come from transcripts; nobody has checked them by ear.

**Untouched service.** `jan` (1.49 h of speech) was then run once, with everything frozen, against labels made beforehand
by someone who had not seen the detector's output: 34 of 34 verses read aloud, 18 of 18 announced verses, 3 of 4 chapters
announced alone, 2 false verses (1.3 an hour), none during singing. Verses quoted from memory: 3 of 13. The readings
cluster in a few passages, so 34 of 34 says less than it seems to. `jan` is now used up as a blind test for verses.
