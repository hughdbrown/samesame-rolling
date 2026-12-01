# Brag Plan: samesame: CI gate

## What is this app?
samesame is a Rust CLI that finds repeated fragments of code across files with a rolling hash, to support refactoring.

## The angle
samesame is scriptable: exit code 1 when duplicates exist, JSON output, regex filter. That makes it a build gate, not just a report.

## Hook
"Copy-paste lands one pull request at a time."

## Outro
samesame. Fail the build before the copy ships.

## User flow worth showing
Type the command, read the report, act on it. Every terminal line on screen is real output.

## Tone
- Preset: default (developer-facing, earnest)
- Creative direction: terminal-native product film; the tool's own output is the hero
- Interpretation: big display type for claims, real mono output for proof, no jokes the tool doesn't earn

## Format: landscape, 1920x1080
## Duration: 21.6s

## Visual identity
No site or stylesheet exists; the look comes from the tool's world (a terminal).
- Background #0e1013, panel #161a20, text #ece9e1, dim #9aa1ab, accent amber #ffb224 (the "duplicate" highlight)
- Display: Archivo Black. Body/code: IBM Plex Mono.

## Grounding
Exit codes and flag descriptions are from CLAUDE.md and `samesame --help`; the summary, exit status and JSON are real output from this repo on 2026-11-30.

## Audio direction
- Role: warm bed plus sparse motion-matched accents
- Music: happy-beats-business-moves vol-12 (109.96 BPM), steady and clean, volume 0.32, fade out under the logo
- Music cue guidance: bundled preset; strong cues 8.74s, 13.11s, 17.47s locked to exit codes, JSON panel and the logo; exit-code cards every other beat
- Audio-reactive: subtle; the amber ground glow breathes with the bed's RMS. No waveforms.
- SFX: six soft key ticks on the typed command, a click on Enter, soft impacts on reveals, one bell on the logo
- Restraint: no sound without a visible cause

## Storyboard
### Scene 1
Hook, 0-3.27s.
Transition: blur swap on one stage (ground never cuts).
### Scene 2
Terminal, 3.27-8.74s: types `samesame -d . -m 6 -q; echo $?`; real summary line, then `1`; 'Exit 1: duplicates found.'
Transition: blur swap on one stage (ground never cuts).
### Scene 3
Exit codes, 8.74-13.11s: cards one by one: 0 No duplicates found / 1 Duplicates found / 2 Error occurred.
Transition: blur swap on one stage (ground never cuts).
### Scene 4
Flags, 13.11-17.47s: real `-f json` output beside `-f json` (Structured JSON output) and `-r <regex>` (only matches whose first line matches).
Transition: blur swap on one stage (ground never cuts).
### Scene 5
Outro, 17.47-21.6s: wordmark, tagline, `samesame -d . -m 6 -q`.
Transition: blur swap on one stage (ground never cuts).

## Share copy (draft)
Copy-paste lands one pull request at a time. samesame exits 1 when it finds duplicated code, speaks JSON, and takes about a second on 10K files. Put it in CI and fail the build before the copy ships.
