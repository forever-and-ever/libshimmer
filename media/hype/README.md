# Hype reels

A hype reel is at most twenty silent seconds of one shimmer at work, for a social feed: a terminal
card, the transcript of an agent's turn, and under it the status row the shimmer paints.
`media/hype.py` cuts a reel from a reel file kept here. The reel itself goes to `~/programming/projects/demos`
and is never committed.

## Manner

- **The status row is the subject, and the camera does not move.** One frame, hard cuts. Nothing
  zooms, pans or eases; at a cut the row dips for a few frames and everything else holds still.
- **The text is dry.** The transcript is plausible work, written straight: a prompt, tool calls,
  their output, a verdict. It never mentions the shimmer and it describes it exactly: in Belousov's
  reel a pipeline goes red, blue, red while the reaction does. The best line is a number that is also the
  recipe's own: a count, a diff stat, a test total. Explain nothing, and leave no line that is only
  a joke.
- **The caption is the host's**: what an agent would show while it did this work ("Waiting for CI
  to settle"), never the recipe's name.
- **Show the range, one thing a scene.** Brisk work first, held long enough to read the prompt
  under; then what more work does; the one rare moment worth its seconds; last the wait or the
  rest.
- **Get to the point.** A reel runs while its shimmer has something new to show and no longer. A
  recipe with one idea is done in ten seconds; only a story with a rare moment in it earns the
  twenty that `hype.py` allows.
- **Say little.** Eight lines of at most 48 columns keep the type above 50 px, which a phone needs;
  `hype.py` prints the size it found. A line wants a second and a half before the next arrives.
- **The timer tells the afternoon.** `elapsed` going from 47 seconds to two hours between scenes
  is a joke the transcript need not make.

## Finding the moments

A scene replays a reenactment: a seed, a script whose grammar `media/proof/src/lib.rs` owns, and
the seconds of it to show. The proof sheets in `media/proof` list moments beside the seed and the script
that reach them. A caption changes what many recipes do, so look again under the reel's
own:

- `cargo run -q --release --manifest-path media/proof/Cargo.toml --bin probe -- RECIPE SEED SCRIPT
  FROM TO EVERY` prints rows, for a recipe that moves glyphs.
- `media/hype.py scout OUT.png RECIPE SEED SCRIPT FROM TO` charts color against time, for one that
  moves color: a wave is a diagonal, a spark a V.

## A reel file

`<name>.toml` names its `recipe` and lists each `[[scene]]` in the order it is cut:

| key | |
|---|---|
| `seed`, `script` | the reenactment |
| `start`, `span` | the seconds of the script the scene shows |
| `pace` | ticks a frame, 1 unless given: 1 plays a tick a frame, a hair under real time, and 2 is a time-lapse |
| `elapsed` | the host's timer as the scene opens, in seconds; left out, the timer runs on from the scene before |
| `transcript` | the lines said during the scene, each behind the second of the scene it arrives at |

A scene that takes up its reenactment where the scene before left it runs on without a cut, so a
take can change pace midway. The host shows its timer whenever the shimmer is not at rest.

A transcript line is set as it is written. `› ` opens the user's prompt; `• {*Ran} …` is a tool
call, which marks its verb, and `  └ …` its output; `• ` alone opens the agent's own words.
`{+ok}` and `{-FAILED}` color a result.

## Cutting

`media/hype.py NAME.toml stills` writes only the contact sheet, a quarter and three quarters of the
way through each scene: look at it before every full cut. `media/hype.py NAME.toml` writes the
reel beside it. Then watch the reel: a sheet shows that a moment is in frame, not that it reads in
motion.
