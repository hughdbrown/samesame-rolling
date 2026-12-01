# Brag Plan: samesame: speed

## What is this app?
samesame is a Rust CLI that finds repeated fragments of code across files with a rolling hash, to support refactoring.

## The angle
The scan is so fast the video can show it in real time: an on-screen stopwatch runs for exactly the measured 0.64s while the real output prints.

## Hook
"How much of your repo is the same code twice?"

## Outro
samesame. Find the code you wrote twice.

## User flow worth showing
Type the command, read the report, act on it. Every terminal line on screen is real output.

## Tone
- Preset: default (developer-facing, earnest)
- Creative direction: terminal-native product film; the tool's own output is the hero
- Interpretation: big display type for claims, real mono output for proof, no jokes the tool doesn't earn

## Format: landscape, 1920x1080
## Duration: 22.5s

## Visual identity
No site or stylesheet exists; the look comes from the tool's world (a terminal).
- Background #0e1013, panel #161a20, text #ece9e1, dim #9aa1ab, accent amber #ffb224 (the "duplicate" highlight)
- Display: Archivo Black. Body/code: IBM Plex Mono.

## Grounding
11,767 files, 575 groups, 61,757 duplicated lines and 0.64s were measured on 2026-11-30 with samesame 1.3.1 (three runs: 0.85s, 0.63s, 0.64s). 2.25M lines is the README figure for the same repo.

## Audio direction
- Role: warm bed plus sparse motion-matched accents
- Music: happy-beats-business-moves vol-10 (109.96 BPM), punchy, volume 0.32, fade out under the logo
- Music cue guidance: bundled preset; strong cues 15.82s, 18.55s locked to scene 4 and the logo; stats land every other beat (10.5/11.47/12.56)
- Audio-reactive: subtle; the amber ground glow breathes with the bed's RMS. No waveforms.
- SFX: six soft key ticks on the typed command, a click on Enter, soft impacts on reveals, one bell on the logo
- Restraint: no sound without a visible cause

## Storyboard
### Scene 1
Hook, 0-3.55s: the question, word by word; 'same code twice?' in amber.
Transition: blur swap on one stage (ground never cuts).
### Scene 2
Terminal, 3.55-10.38s: types `samesame -m 25 -g '**/*.ts'`; stopwatch counts 0.00 to 0.64s in real time as the real output prints; 'That was real time.'; the three summary numbers light up one by one. Interaction: typed command with key ticks.
Transition: blur swap on one stage (ground never cuts).
### Scene 3
Stats, 10.38-15.82s: 11,767 files / 2.25M lines of TypeScript / 0.64s wall-clock, one at a time.
Transition: blur swap on one stage (ground never cuts).
### Scene 4
How, 15.82-18.55s: 'Rolling hash. One linear pass.' + 'xxh3 line hashes, parallel I/O with rayon'.
Transition: blur swap on one stage (ground never cuts).
### Scene 5
Outro, 18.55-22.5s: wordmark, tagline, `samesame -d . -m 8`.
Transition: blur swap on one stage (ground never cuts).

## Share copy (draft)
How much of your repo is the same code twice? samesame scanned 11,767 TypeScript files (2.25M lines) in 0.64s and found 575 duplicate groups. Rolling hash, one linear pass, written in Rust.
