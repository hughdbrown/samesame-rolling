# Brag Plan: samesame: refactor

## What is this app?
samesame is a Rust CLI that finds repeated fragments of code across files with a rolling hash, to support refactoring.

## The angle
The reason to care about duplicates: a bug fixed in one copy survives in the other. Show samesame finding a real 7-line duplicate in its own source, then fold the two copies into one.

## Hook
"You fixed the bug. Did you fix its copy?"

## Outro
samesame. Find it once. Fix it once.

## User flow worth showing
Type the command, read the report, act on it. Every terminal line on screen is real output.

## Tone
- Preset: default (developer-facing, earnest)
- Creative direction: terminal-native product film; the tool's own output is the hero
- Interpretation: big display type for claims, real mono output for proof, no jokes the tool doesn't earn

## Format: landscape, 1920x1080
## Duration: 22.2s

## Visual identity
No site or stylesheet exists; the look comes from the tool's world (a terminal).
- Background #0e1013, panel #161a20, text #ece9e1, dim #9aa1ab, accent amber #ffb224 (the "duplicate" highlight)
- Display: Archivo Black. Body/code: IBM Plex Mono.

## Grounding
All output is from running samesame 1.3.1 on this repo on 2026-11-30. 'Longest first' is the sort order in rolling_hash.rs.

## Audio direction
- Role: warm bed plus sparse motion-matched accents
- Music: happy-beats-business-moves vol-9 (114.84 BPM), mid-energy, volume 0.32, fade out under the logo
- Music cue guidance: bundled preset; strong cues 3.70s, 10.54s, 12.65s locked to the terminal, '7 identical lines' and the merge
- Audio-reactive: subtle; the amber ground glow breathes with the bed's RMS. No waveforms.
- SFX: six soft key ticks on the typed command, a click on Enter, soft impacts on reveals, one bell on the logo
- Restraint: no sound without a visible cause

## Storyboard
### Scene 1
Hook, 0-3.7s: two lines, 'copy?' in amber.
Transition: blur swap on one stage (ground never cuts).
### Scene 2
Terminal, 3.7-8.44s: types `samesame -g "**/*.rs" -m 6 -v`; real output: 15 duplicate groups; 7 lines duplicated, src/rolling_hash.rs lines 656-662 and 984-990.
Transition: blur swap on one stage (ground never cuts).
### Scene 3
Side by side, 8.44-15.28s: both real code blocks; matching rows light up pairwise; '7 identical lines'; the copy folds into the original; 'Extract it once.'
Transition: blur swap on one stage (ground never cuts).
### Scene 4
To-do list, 15.28-18.44s: '15 duplicate groups. 195 duplicated lines. Longest first.'
Transition: blur swap on one stage (ground never cuts).
### Scene 5
Outro, 18.44-22.2s: wordmark, tagline, `samesame -d . -m 6 -v`.
Transition: blur swap on one stage (ground never cuts).

## Share copy (draft)
You fixed the bug. Did you fix its copy? samesame lists every block of code your repo contains more than once, longest first, with file and line ranges. Find it once, fix it once.
