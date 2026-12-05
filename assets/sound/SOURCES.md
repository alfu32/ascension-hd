# HD recordings: sources

The recorded sounds of the HD edition (HD-5). **Owner, 2026-12-04: CC0 sounds only.** Every
file here comes from a sound whose own page states the Creative Commons 0 licence (CC0 1.0, the
public domain dedication). No CC BY, no share-alike, no "royalty-free" or non-commercial terms.

## How each licence was checked

- Each sound's page on Freesound was fetched on 2026-12-05. Its licence box reads
  "Creative Commons 0" and links to `http://creativecommons.org/publicdomain/zero/1.0/`
  ("You can copy, modify, distribute and perform the sound, even for commercial purposes, all
  without the need of asking permission to the author").
- Each page's description was read too. None says the sound was taken from another work under
  other terms. Several by qubodup and one by Mozfoo say they were extracted from U.S. Government
  videos (public domain works) and released as CC0 by the uploader.
- Candidates that were not used are listed at the end, with the reason.

## The files

- The source of each recording is the page's "HQ" Ogg preview
  (`cdn.freesound.org/previews/…-hq.ogg`): the same sound as the uploaded original, lossy.
  The downloads are not kept in git.
- `tools/sound/make.py` makes every `.ogg` here from them: it cuts, fades and loops each one,
  brings it to the level of the generated sounds it replaces and encodes it as Ogg Vorbis at
  48 kHz (mono q4; the ambience beds stereo q3). It also writes `map.txt`.
- `map.txt` names, for each of the 371 game sounds replaced, the recording that plays in its
  place. Every other game sound keeps the generated one (the test
  `sound::recordings::tests::recorded_and_generated` lists them).

## Sources

The last column is the families of game sounds the recordings serve: the public sound plan's
recipe (`fire.rifle` is every rifle shot, `move.footsteps` every footstep loop) or the sound
name itself. The exact names are in `map.txt`.

| Freesound id | Page | Author | Title | Licence as stated on the page | Fetched | Recordings | Game sounds served |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 46655 | https://freesound.org/people/cognito%20perceptu/sounds/46655/ | cognito perceptu | carbine single.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `rifle.3` | `fire.rifle` |
| 118513 | https://freesound.org/people/thefsoundman/sounds/118513/ | thefsoundman | Punch_02.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `club.1`, `club.2` | `fight.club_blow` |
| 128160 | https://freesound.org/people/ibirdfilm/sounds/128160/ | ibirdfilm | Diesel Truck Idling Front.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `truck.1` | `move.engine_wheeled` |
| 129678 | https://freesound.org/people/FreethinkerAnon/sounds/129678/ | FreethinkerAnon | crickets | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `crickets` | `ambient.crickets` |
| 163453 | https://freesound.org/people/LeMudCrab/sounds/163453/ | LeMudCrab | Crossbow Shot | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `crossbow.1` | `fire.crossbow` |
| 175356 | https://freesound.org/people/Max_Headroom/sounds/175356/ | Max_Headroom | Horse Galloping.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `hooves.1` | `move.hoofbeats` |
| 179222 | https://freesound.org/people/Mixedupmoviestuff/sounds/179222/ | Mixedupmoviestuff | Knife Stab.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `stab.1`, `stab.2` | `fight.bayonet`, `fight.spear_thrust` |
| 182429 | https://freesound.org/people/qubodup/sounds/182429/ | qubodup | Explosion | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `bomb.1`, `explosion.1` | `act.drop_impact`, `fire.bomb_drop` |
| 182504 | https://freesound.org/people/swiftoid/sounds/182504/ | swiftoid | Horse Clip Clopping Downhill (stereo) | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `hooves.2` | `move.hoofbeats` |
| 182794 | https://freesound.org/people/qubodup/sounds/182794/ | qubodup | Rocket Launch.flac | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `rocket.2` | `fire.missile`, `fire.rocket` |
| 184274 | https://freesound.org/people/qubodup/sounds/184274/ | qubodup | Launching Anti-Tank Missiles.flac | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `rocket.1` | `fire.missile`, `fire.rocket` |
| 187119 | https://freesound.org/people/unfa/sounds/187119/ | unfa | unfa's Laser Weapon Sounds | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `laser.1`, `laser.2`, `laser.3` | `fire.laser` |
| 187564 | https://freesound.org/people/qubodup/sounds/187564/ | qubodup | Truck Engine Idle Loops.flac | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `truck.2` | `move.engine_wheeled` |
| 187767 | https://freesound.org/people/qubodup/sounds/187767/ | qubodup | Cannon Shot | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `cannon.1`, `cannon.2` | `fire.cannon` |
| 189446 | https://freesound.org/people/qubodup/sounds/189446/ | qubodup | Jet Plane Flyby.flac | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `jet` | `move.jet` |
| 193427 | https://freesound.org/people/unfa/sounds/193427/ | unfa | Projectile Shoot | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `plasma.3` | `fire.plasma` |
| 195193 | https://freesound.org/people/PimFeijen/sounds/195193/ | PimFeijen | LargeWoodenShip.mp3 | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `sail` | `move.ship_sail` |
| 204946 | https://freesound.org/people/CapsLok/sounds/204946/ | CapsLok | Hammering_Wood.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `hammer.1`, `hammer.2`, `hammer.3` | `act.hammer_wood` |
| 234869 | https://freesound.org/people/mlsulli/sounds/234869/ | mlsulli | Musket Shot.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `musket.1` | `fire.musket` |
| 239135 | https://freesound.org/people/qubodup/sounds/239135/ | qubodup | Tank Shots | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `tank_gun.1`, `tank_gun.2` | `fire.tank_gun` |
| 239137 | https://freesound.org/people/qubodup/sounds/239137/ | qubodup | Artillery Gunfire | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `artillery.1`, `artillery.3` | `fire.artillery` |
| 239138 | https://freesound.org/people/qubodup/sounds/239138/ | qubodup | 50 Cal MG | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `machine_gun.2`, `machine_gun.3` | `fire.machine_gun` |
| 240914 | https://freesound.org/people/bdvictor/sounds/240914/ | bdvictor | Wheat in the Wind | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `field` | `ambient.field_rustle` |
| 241824 | https://freesound.org/people/haldigital97/sounds/241824/ | haldigital97 | waves_1.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `waves` | `ambient.waves` |
| 249707 | https://freesound.org/people/brunoboselli/sounds/249707/ | brunoboselli | Paddles rowing on a calm water stream | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `oars` | `move.ship_oars` |
| 249810 | https://freesound.org/people/spookymodem/sounds/249810/ | spookymodem | Crossbow Shot.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `crossbow.2` | `fire.crossbow` |
| 264864 | https://freesound.org/people/AugustSandberg/sounds/264864/ | AugustSandberg | Marine diesel engine | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `ship_engine` | `move.ship_engine` |
| 274175 | https://freesound.org/people/Mafon2/sounds/274175/ | Mafon2 | Park ambience - mostly birds | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `birds` | `ambient.birds` |
| 329800 | https://freesound.org/people/greatmganga/sounds/329800/ | greatmganga | t26_moving_01.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `tracks.1` | `move.engine_tracked` |
| 348991 | https://freesound.org/people/bzamecnik/sounds/348991/ | bzamecnik | Powerful helicopter sound Bell 407 OK-ALB | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `rotor` | `move.rotor` |
| 352870 | https://freesound.org/people/PotatokingXII/sounds/352870/ | PotatokingXII | Footsteps Dirt Gravel | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `footsteps.1` | `move.footsteps` |
| 384917 | https://freesound.org/people/Ali_6868/sounds/384917/ | Ali_6868 | Bow Release (Bow and Arrow) 4 | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `bow.2` | `fire.bow` |
| 385280 | https://freesound.org/people/bajko/sounds/385280/ | bajko | sfx_amb_forest_spring_afternoon-01.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `forest` | `ambient.forest` |
| 386842 | https://freesound.org/people/nioczkus/sounds/386842/ | nioczkus | M1 Garand Rifle | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `rifle.2` | `fire.rifle` |
| 394179 | https://freesound.org/people/saturdaysoundguy/sounds/394179/ | saturdaysoundguy | Longbow Release 2.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `bow.1` | `fire.bow` |
| 410552 | https://freesound.org/people/straget/sounds/410552/ | straget | Rifle kaliber 6.5-55 compressed the spike by 12 dB.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `rifle.1` | `fire.rifle` |
| 437085 | https://freesound.org/people/craigsmith/sounds/437085/ | craigsmith | G52-16-Buckboard Creaking.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `wagon.1` | `move.wheels_earth` |
| 438121 | https://freesound.org/people/craigsmith/sounds/438121/ | craigsmith | G15-25-M-4 Tank Slow Drive By.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `tracks.2` | `move.engine_tracked` |
| 438693 | https://freesound.org/people/craigsmith/sounds/438693/ | craigsmith | G43-14-25 Distant Explosions.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `bomb.2`, `explosion.2` | `act.drop_impact`, `fire.bomb_drop` |
| 457318 | https://freesound.org/people/Stek59/sounds/457318/ | Stek59 | Autumn wind and dry leaves.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `wind` | `ambient.wind` |
| 471095 | https://freesound.org/people/spycrah/sounds/471095/ | spycrah | Sword clash 1.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `sword.1` | `fight.cavalry_charge`, `fight.sword_clash` |
| 479924 | https://freesound.org/people/craigsmith/sounds/479924/ | craigsmith | R12-27-Falling Bombs Whistle.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `bomb.1`, `bomb.2` | `fire.bomb_drop` |
| 480872 | https://freesound.org/people/C3Sabertooth/sounds/480872/ | C3Sabertooth | BLASTER (multiple) | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `plasma.1`, `plasma.2` | `fire.plasma` |
| 482122 | https://freesound.org/people/qubodup/sounds/482122/ | qubodup | Clean Machine Gun Burst | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `machine_gun.1` | `fire.machine_gun` |
| 521377 | https://freesound.org/people/Jarusca/sounds/521377/ | Jarusca | Rocket Launch | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `rocket.3` | `fire.missile` |
| 521587 | https://freesound.org/people/Fission9/sounds/521587/ | Fission9 | Hiking Boot Footsteps on Grass | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `footsteps.2` | `move.footsteps` |
| 529239 | https://freesound.org/people/Mozfoo/sounds/529239/ | Mozfoo | Mortar | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `artillery.2` | `fire.artillery` |
| 538795 | https://freesound.org/people/bruno.auzet/sounds/538795/ | bruno.auzet | old musket bang.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `musket.2` | `fire.musket` |
| 568790 | https://freesound.org/people/Fenodyrie/sounds/568790/ | Fenodyrie | sword against sword.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `sword.2`, `sword.3` | `fight.cavalry_charge`, `fight.sword_clash` |
| 648720 | https://freesound.org/people/itinerantmonk108/sounds/648720/ | itinerantmonk108 | Bi-plane flyby.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `propeller` | `move.propeller` |
| 653091 | https://freesound.org/people/chuckeazay22/sounds/653091/ | chuckeazay22 | Horse and Carriage.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `wagon.2` | `move.wheels_earth` |
| 675617 | https://freesound.org/people/craigsmith/sounds/675617/ | craigsmith | S20-32 Flintlock fire.wav | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `musket.3` | `fire.musket` |
| 854186 | https://freesound.org/people/qubodup/sounds/854186/ | qubodup | Autocannon Three Shot Burst | Creative Commons 0 (CC0 1.0, creativecommons.org/publicdomain/zero/1.0) | 2026-12-05 | `autocannon.1`, `autocannon.2` | `fire.autocannon`, `fire.flak` |

## Levels

`make.py` brings each recording to the median level of the generated sounds it replaces, by the
public `tools/sounds/level.py` measure (K-weighted, ungated; one-shots by their loudest 400 ms,
loops by their mean), with peaks under -4.5 dBFS before encoding. Short clicks (bows,
crossbows, blows, hammering) and some loops reach their level through a short limiter, or stay
up to 4 dB under it where their peaks rule: HD is never louder than the community mix.

Measured afterwards with `ffmpeg -af apad=pad_dur=3,ebur128=peak=true` (LUFS, true peak in
dBFS; medians over a family's files, highest true peak), the HD files against the community
files they replace:

| Family | Files | HD max momentary | Community max momentary | HD integrated | Community integrated | HD true peak | Community true peak |
| --- | --- | --- | --- | --- | --- | --- | --- |
| artillery | 3 HD / 11 community | -23.1 | -23.0 | -27.2 | -31.2 | -7.8 | -4.3 |
| autocannon | 2 HD / 13 community | -23.1 | -22.9 | -26.0 | -27.0 | -8.8 | -6.1 |
| birds | 1 HD / 1 community | -22.7 | -18.0 | -26.4 | -24.3 | -12.9 | -11.3 |
| bomb | 2 HD / 8 community | -23.1 | -22.9 | -26.8 | -28.5 | -9.7 | -5.5 |
| bow | 2 HD / 12 community | -26.4 | -22.9 | -26.4 | -25.5 | -4.3 | -6.1 |
| cannon | 2 HD / 12 community | -23.1 | -23.0 | -28.3 | -31.9 | -8.0 | -4.6 |
| club | 2 HD / 3 community | -26.0 | -23.1 | -27.3 | -24.1 | -4.2 | -4.4 |
| crickets | 1 HD / 1 community | -25.7 | -24.9 | -26.6 | -26.2 | -17.8 | -17.1 |
| crossbow | 2 HD / 3 community | -26.3 | -23.4 | -26.8 | -26.1 | -4.1 | -4.9 |
| explosion | 2 HD / 2 community | -23.1 | -22.9 | -26.6 | -29.4 | -9.7 | -6.4 |
| field | 1 HD / 1 community | -22.3 | -20.2 | -26.1 | -25.4 | -9.0 | -10.8 |
| footsteps | 2 HD / 44 community | -24.1 | -25.2 | -27.5 | -27.1 | -4.4 | -3.3 |
| forest | 1 HD / 1 community | -20.1 | -20.4 | -25.9 | -25.9 | -10.9 | -9.5 |
| hammer | 3 HD / 3 community | -29.1 | -25.9 | -29.1 | -25.9 | -4.4 | -4.5 |
| hooves | 2 HD / 8 community | -24.6 | -24.4 | -28.8 | -26.4 | -4.2 | -4.3 |
| jet | 1 HD / 5 community | -24.7 | -25.4 | -26.5 | -26.2 | -17.2 | -12.5 |
| laser | 3 HD / 22 community | -23.9 | -23.3 | -26.4 | -26.0 | -5.2 | -7.4 |
| machine_gun | 3 HD / 18 community | -25.1 | -24.8 | -27.2 | -26.4 | -10.0 | -4.2 |
| musket | 3 HD / 18 community | -23.1 | -22.9 | -24.6 | -26.9 | -4.7 | -5.7 |
| oars | 1 HD / 1 community | -20.8 | -24.2 | -26.5 | -26.2 | -4.5 | -13.3 |
| plasma | 3 HD / 34 community | -23.2 | -22.9 | -27.1 | -25.5 | -4.5 | -9.1 |
| propeller | 1 HD / 3 community | -23.8 | -25.9 | -26.4 | -26.2 | -11.0 | -13.4 |
| rifle | 3 HD / 30 community | -27.4 | -27.1 | -33.4 | -31.6 | -10.6 | -3.9 |
| rocket | 3 HD / 27 community | -23.3 | -23.0 | -26.2 | -26.0 | -7.9 | -4.5 |
| rotor | 1 HD / 3 community | -20.9 | -25.4 | -26.4 | -26.2 | -4.9 | -10.1 |
| sail | 1 HD / 6 community | -21.4 | -23.8 | -25.9 | -26.2 | -6.0 | -10.2 |
| ship_engine | 1 HD / 8 community | -25.2 | -24.6 | -26.2 | -26.2 | -11.0 | -8.0 |
| stab | 2 HD / 21 community | -24.6 | -24.2 | -26.9 | -24.5 | -6.2 | -4.1 |
| sword | 3 HD / 19 community | -23.2 | -22.8 | -25.3 | -25.6 | -10.4 | -8.7 |
| tank_gun | 2 HD / 8 community | -23.1 | -23.0 | -28.1 | -30.6 | -10.9 | -4.4 |
| tracks | 2 HD / 5 community | -24.5 | -25.8 | -26.4 | -26.2 | -12.1 | -8.4 |
| truck | 2 HD / 11 community | -25.9 | -25.9 | -26.4 | -26.2 | -11.1 | -11.5 |
| wagon | 2 HD / 7 community | -23.0 | -25.1 | -26.4 | -26.3 | -6.1 | -9.9 |
| waves | 1 HD / 1 community | -17.9 | -21.9 | -25.9 | -26.1 | -8.1 | -7.0 |
| wind | 1 HD / 1 community | -24.4 | -20.1 | -26.1 | -26.0 | -11.4 | -11.7 |

## What keeps the generated sound

- Spoken lines (`voice.`, the announcer) and building cues (`bld.*.select`, `build_done`,
  `train_done`, `research_done`): speech and music, made for the game.
- The interface (`ui.`) and the space hum (`ambient.space`).
- Weapons without a real recording: slings, catapults and trebuchets, railguns, drone strikes,
  starship weapons, energy blades and power fists.
- Moving loops of machines that do not exist: drones, hover and grav vehicles, robots, orbital
  craft, starships; and the shields, energy fields and drop-pod falls.
- Sounds in the bank that the game does not play (`bld.*.active`, `act.explosion_*`,
  `act.axe_wood` and the other work sounds except `act.hammer_wood`).

## Candidates not used

| Freesound id | Why not |
| --- | --- |
| 240732 (marching loop) | made from another sound licensed CC BY 3.0 |
| 466867, 214990 (energy weapon shots) | their pages say they imitate a film's sound |
| 155790 ("railgun") | mixed from other sounds whose licences are not given |
| 151858 (missile) | made for a modification of a commercial game |
| 421928, 421929 ("chopping wood") | knuckles on a cardboard box, not wood |
| 448002 (cannon) | a mix of other uploads; the plain cannon recording (187767) is used instead |
| 262436 (explosions and shots) | a recording of a real attack |
