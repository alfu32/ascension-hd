# Third-party notices

Ascension HD is built on the public game Ascension — Rise of Man, by the same author, at the
release tag pinned in `Cargo.toml`. The Rust crates, fonts and other third-party components it
uses are listed in that release's `THIRD-PARTY-NOTICES.md`
(`https://github.com/alfu32/ascension`, at the tag), which ships with the HD program.

Components this repository adds are listed below, with their source and licence
(`assets/README.md`).

## Rust crates added by this repository

None. The HD program depends only on the public game's crates.

## Assets

### Sounds (`assets/sound/`, HD-5)

Recordings from Freesound (`https://freesound.org`), each released by its author under
**Creative Commons 0** (CC0 1.0 Universal, public domain dedication,
`https://creativecommons.org/publicdomain/zero/1.0/`), as its own page states. CC0 asks for no
attribution; the authors are named here as a courtesy and as the record of where each sound
came from. The files were cut, levelled and re-encoded for the game (`assets/sound/SOURCES.md`,
`tools/sound/make.py`); `assets/sound/map.txt` names the game sounds each one plays for.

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

