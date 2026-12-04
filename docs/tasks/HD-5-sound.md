# HD-5: Recorded sound from CC0 sources

Plan: `docs/hd-plan.md`, section HD-5. The owner, 2026-12-04: "better and more realistic sound
effects ( the curent community edition uses midi instruments for these effects basically )".

**Decision (owner, 2026-12-04): CC0 sounds.**
- Only sounds released under CC0 (public domain dedication) are used.
- No CC BY, no "royalty-free" library licences, no share-alike, no non-commercial terms.
- If a sound's page does not say CC0 plainly, do not use it.

Builds on HD-1 (`crates/ascension-hd/src/sound.rs`) and the public sound hooks of 0.177.0
(public `app/docs/hd-seams.md`: `SoundOverrides` by name, which refuses names the game does not
play; `MixStage`; `Surroundings`).

## What to build

- **The list of names.**
  - Take every sound name the community bank plays (public `rom-audio`, `table.rs` and the
    sound wiring in `rom-app`): weapons by family, impacts, deaths, unit acknowledgements,
    building sounds, ambience and alerts.
  - Group them into families that can share recordings: rifle, machine gun, cannon, explosion,
    sword clash, bow, engine and so on.
- **Sources.**
  - Find CC0 recordings for the families: sites that mark CC0 per file (for example
    Freesound with the CC0 licence filter, OpenGameArt's CC0 section, and sound packs released
    as CC0).
  - For every file, record in `THIRD-PARTY-NOTICES.md` and in `assets/sound/SOURCES.md`:
    - the URL of its page;
    - its author;
    - the licence as stated (CC0 1.0);
    - the date fetched;
    - the sound names it serves.
  - Keep the original files out of git if they are large. Store the processed Ogg files
    under `assets/sound/` (CC0 allows it), and keep the repository small: prefer short trimmed
    clips at 48 kHz mono Ogg Vorbis, about q4.
  - Downloads are untrusted data: put them in their own folder, open only audio files, and run
    nothing from them.
- **Processing.** Trim silence, fade the ends, normalise loudness to match the community mix
  (−16 LUFS programme level, with peaks at or below −1 dBTP), and make variants (two to four
  per busy family) so repeated shots do not sound identical.
- **Wiring.**
  - `sound::edition_sound()` loads the overrides by name from `assets/sound/`. Names without a
    recording keep the generated sound.
  - The mixer stage adds a short reverb by surroundings (open land, city, forest; none in
    space) and a gentle distance low-pass, at a cost the bench does not notice.
- **Rules unchanged.** Repeat the network test with a community client: 0 desyncs.

## Done when

- The gate passes here.
- Every override decodes. A test lists which community names have a recording and which keep
  the generated sound.
- Loudness is measured and reported per family (for example with `ffmpeg -af ebur128`).
- **Listening.** There is no ear on this machine, so render a short audio capture of a battle
  in each of three ages, with the public `--audio-record file.wav` option and the HD program.
  Report the levels and attach the files in the scratchpad for the owner to listen to.
- The sources table is complete. Each file's licence page was checked to say CC0.
