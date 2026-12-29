# Aegean Rally

This Susuki starter game runs from a fresh clone. For browser play, use the [shared web build](#browser).

![Aegean Rally on the Bozburun coast](../../docs/viraj.png)

From the repository root, run the tests or let the autopilot drive every stage, both without a window, or start the desktop game.

```sh
cargo test --locked --release --example viraj
cargo run --locked --release --example viraj -- --bench
cargo run --locked --release --example viraj
```

`--bench` prints PASS or FAIL for each stage and saves a picture of it in `out/viraj/`. Add `--stage 7` for a single stage, or `--wav out/rally.wav` to record what a player would hear (not on macOS). `--help` lists the options.

To experiment with handling, change one car in [physics.rs](physics.rs) and run `cargo test --locked --release --example viraj physics::`. The 240 Hz simulation runs in `Car::step` and `Ride::step`. [track.rs](track.rs) supplies road heights and grip, [game.rs](game.rs) handles race inputs and [contact.rs](contact.rs) resolves collisions. [world.rs](world.rs) streams road tiles and [race_art.rs](race_art.rs) updates the car sprites.

## Stages

Each timed run starts and finishes in different places. Cross seven intermediate gates in order and the eighth at the finish. If you miss a gate, turn back or come to a complete stop and press R for manual recovery. You can drive onto the verge. At the stage boundary or shoreline, outward motion slows to a stop. Turn or reverse away, or stop and press R. There is no automatic recovery. The garage and race maps mark the start in mint and the finish in red. Each stage keeps its own best time until the app closes.

| Stage | Distance | Driving notes |
| --- | --- | --- |
| 01 Datca | 1.37 km | Dry gravel, rolling crests and a fast run west to the line |
| 02 Datca Reverse | 1.37 km | The same road in reverse, with rain and reduced grip |
| 03 Bozburun | 1.41 km | Coastal straights and open bends around the headlands |
| 04 Kazdagi | 1.50 km | Wet forest switchbacks with standing water |
| 05 Saklikent | 1.58 km | Red gravel and a series of alternating canyon bends |
| 06 Cappadocia | 3.70 km | 15 jumps, twin crests and a valley of volcanic spires |
| 07 Uludag | 4.33 km | 18 jumps with snow banks, forest hairpins and less grip |
| 08 Kas | 5.67 km | Dry coastal asphalt, long straights and six crests |
| 09 Bolu | 7.16 km | Wet forest asphalt, yellow centre line and six crests |
| 10 Toros | 7.09 km | Dry mountain asphalt, striped shoulders and eleven crests |

These fictional roads take inspiration from locations in Türkiye. Use `?stage=3` on the web build to enter the garage with Bozburun selected. Try `?stage=6&car=13` for the Takio Blaze at Cappadocia or `?stage=7&car=14` for the Saron Wave at Uludag.

## Launch and collisions

During the three-second countdown, tap W or Up to rev the engine. Land in the yellow band at GO with the brakes released, then stay on the throttle for up to 1.35 seconds of extra traction. Holding the key from the beginning puts you above the band. Braking, pulling the handbrake or taking a hit cancels the bonus.

Bodywork shows damage on the side that took the hit. Hard impacts scatter pieces of glass, lights and bumpers. Recovery keeps the damage. Restarting the stage repairs the car.

Each stage has two to four service bays. Mint P markers on the map match the boards beside the road. Hold E between the boards for 2.5 seconds to repair all four panels. The crew parks the car while the timer and rivals continue. Releasing E early cancels service. Each bay can complete one repair per run. Pink, blue and lime track individual rivals throughout the race. Nearby rivals share a striped marker on the route. The gold ring marks your car.

## Controls

| Key | Action |
| --- | --- |
| A / D or left / right | Select a car in the garage, steer on the road |
| W / S or up / down | Change stage in the garage, accelerate or brake on the road. Hold brake at rest to reverse |
| B or Tab | Cycle through Classic, Group B, Modern, 2000s and Legends. You can also click the collection name |
| L | Switch between day and night in the garage or on the road |
| H | Switch high and low beams during a night stage |
| V | Switch between three moving rivals and a solo time trial in the garage |
| Enter | Start, choose the highlighted pause action or retry |
| Up / Down, C | In pause, select an action or switch between driving controls and the audio mixer |
| O / P | Previous or next song. Left / Right also work in pause |
| E | Hold to repair inside a marked service bay |
| Space | Handbrake |
| T | Show suspension travel, tire contact and air time |
| R | When stopped with wheels on the ground, recover on the road with a two-second penalty. Restart if paused |
| Esc, G | Pause or resume, return to garage from pause or finish |
| F | Toggle full screen |

## Audio

The mixer shows the shortcuts in the second column. The number keys adjust each channel in steps of five percentage points. You can also drag the faders in the garage or pause menu.

| Channel | Mixer shortcut | Lower / raise |
| --- | --- | --- |
| Engine | **I** cycles Low (54%), Off and Full | **1 / 2** |
| Music | **J** toggles music | **3 / 4** |
| Copilot | **N** toggles spoken calls | **5 / 6** |

On the results screen **N** advances to the next stage when available. **K** toggles stage effects and **M** mutes all sound.

The [sound credits](art/engine-credits.txt) list the original engine recordings, authors, sources, edits and licences, including eight CC BY 3.0 recordings and one CC0 idle sample. It also lists all ten tracks made with Suno by `arda_sem` and the voices used for the co-driver. The engine sample licences cover only those recordings. Keep the credits with the audio when distributing a build.

The radio shuffles all ten tracks on launch and each time it completes a set. No consecutive sets share a track at the boundary. Automatic changes blend over five seconds. O returns to the previous selection and P moves forward. The playlist includes Arcade Rally, French Riviera Drive, Headlights in the Fog, Wet-Road Midnight, French Riviera Drive Alt, Hypnotic Seventh Chords, Elastic Bassline, Hollow Organ Groove, Hypnotic Three-Note Hook and the full recording of Where the Road Bends. The two Riviera recordings are separate mixes. Playback continues between the garage, stage and pause menu. Use the arrow buttons on the radio to change tracks or click the title to toggle music. Web playback starts after a click or key press. K toggles stage effects independently of the engine, co-driver and music.

## Engine recordings

Mixer settings hold across stages until you close the game. The six loops per car last 2.4 seconds each.

The 26 cars use individual mixes made from seven families of recordings. Each mix has its own intake and exhaust resonances, reflections and overrun levels. The four driven RPM anchors and two lower-load layers crossfade as you rev, lift and change gear. The recorded loops are shared by the browser, Mac game and video renderer. Each car has its own idle and limiter tuning. J isolates the stage audio by muting the music.

## Racing teams

Race numbers on the roof and doors follow the garage illustrations. Each car uses a combination of twelve fictional sponsors. Tyres include RUVEX, GRYX, TYRQ and KORD. AXOIL, ORVY, ZYNQ and LUBR supply oils. VYLT, ZAVK, NYXO and KYZU are energy drinks. The exporter filters small lettering and saves a separate thumbnail atlas for the garage. Edit the stamps and the per-car placement table in `livery.rs`. Rebuild both the portrait and directional sheets after changes.

Each vehicle uses a fictional make and model. The same wordmarks appear in the garage portraits and the driving sheets. The real vehicles listed below are art references only. The build ships the baked sheets, while the blank portrait masters live in `design/paint`. Edit the make and model in `physics.rs` and the decals in `livery.rs`. Regenerate the portraits and cars together.

Click a portrait, stage or start button to select it in the garage. Black and yellow posts and striped shoulders mark rough sections. BUMPS counts down to the first ridge. CREST and JUMP call out the next summit. Stay straight on takeoff and allow space to land before braking. AIR TIME appears once all four tires have been off the ground for 0.14 seconds. The results show the longest horizontal distance from takeoff to first tire contact. On gravel, accelerate over the first bumps, then ease off before the crest to set up for the right turn. The number beside the speed is the automatic gear. The coloured segments show engine revs.

The desktop and browser titles read Aegean Rally. Existing launch paths and build commands still use Viraj.

## Tire spray and headlamps

All four cars emit tyre spray on contact. Clean dry asphalt only produces smoke when sliding. Loose shoulders throw dust. Plumes thin near visible cars to keep the race readable. Dry gravel throws up a low layer of grit and a taller, slower cloud. Both originate at the loaded rear tires. Sliding widens the wake, wet roads produce mist, and snow produces powder. The 64 px plume sprite is generated by `art.js`. Run `--preview --dust` for moving-car examples on four surfaces.

The lamp contours are baked directly onto the nose and fenders in both directional sheets. If a lamp moves, update its night anchor in `world.rs` and run the mirrored headlight test before baking the sheets.

## Night stages

All ten stages support night driving. At night, spectators carry steady lanterns and animated torches. Their hand positions follow the same running frames as the crowd. Click the day/night switch or press L. High beams reach farther along the racing line. Low beams light a wider area near the car. Light sources follow each car's heading and suspension. Front damage dims the headlights and braking brightens the tail lamps. Use `?car=19&night=1` in the browser to open the Ember IX garage with night selected.

## Legends

Press B three times from the opening Group B page. Use A or D to choose a car, or click either wide card.

| Car | Design reference | In-game setup |
| --- | --- | --- |
| Bravik Memo | BMW E30 M3 | RWD, four round lamps, gold wheels, 118 mm suspension travel |
| Renva Sahara | Porsche 959 Safari | AWD, raised arches, integrated bridge spoiler, 205 mm travel |

The [garage sheet](art/sprites/legends.png) uses [original artwork](design/paint/legends.png) created with built-in ImageGen and this [prompt](design/paint/legends-prompt.txt). Team lettering uses the same exporter as other cars. Try `?car=25&stage=7` or `?car=26&stage=5`. Append `&preview=turns` for the solo driving demo. Run `--preview --legends` to capture both cars and the snow canopy tests.

Foreground scenery now occludes both the body and wheels. A small direction marker tracks the player when branches or rocks hide most of the cabin. It is omitted from footage captured without the HUD.

## Graded turns

Each stage has a fixed set of left and right calls. The grade runs from 1 (tightest) to 6 (fastest). Peak heading change over 20 metres determines the grade. Speed affects how early you see it, from 42 to 100 metres in advance. INTO links nearby opposite bends. A red number marks grades 1–2, yellow 3–4 and mint 5–6. On the reverse stage the direction swaps and the grade stays the same. Use `--preview --notes` to capture a sequence with the English HUD.

The [clip list](pace_bank.rs) includes sample offsets and lengths. The web and macOS builds include the same 76 British English intercom clips for the countdown, linked turns, surface hazards, service and finish calls. They were synthesised offline with Kokoro-82M v1.0 using the George and Daniel voices and processed for radio playback. Crests, bumps, jumps and the finish include the distance along the stage, rounded to the nearest ten metres. Short calls take over when there is too little time for a distance. The music and effects dip briefly during each call. See the [Rust intercom and engine bakers](../../tools/foley/README.md#regenerate-example-assets) for regeneration. Visual cues remain available with speech turned off.

## 2000s

Press B twice from the opening Group B garage. These six designs take inspiration from the [2006 Monte Carlo entry list](https://www.juwra.com/monte_carlo_2006_entries.html). Team names, decals and tuning are fictional.

| In game | Design reference |
| --- | --- |
| Kenro Ember IX | Mitsubishi Lancer Evolution IX |
| Kenro Gale 06 | Subaru Impreza WRC |
| Velko Flow | Ford Focus RS WRC |
| Saron Arrow | Citroën Xsara WRC |
| Orvet Surge | Peugeot 307 WRC |
| Renva Pine | Škoda Fabia WRC |

The [2000s garage sheet](art/sprites/millennium.png) uses built-in ImageGen with the [modern sheet as a reference](design/paint/modern.png) and the [saved prompt](design/paint/millennium-prompt.txt). The grille artwork in the source sheet is unbranded. The exporter adds fictional badges and sponsor plates.

## Modern

Press B once from the opening Group B garage to see the modern cars. All six have their own AWD tuning, spring rates, damper settings and original sprite liveries. Both the garage cards and the main preview use individual illustrated portraits. The numbers and stats are gameplay choices.

| Car and visual reference | Sprite details |
| --- | --- |
| [Toyota GR Yaris Rally1](https://toyotagazooracing.com/wrc/cars/2023/) | White and red slashes, twin rear blades |
| [Hyundai i20 N Rally1](https://motorsport.hyundai.com/manufacturer-programmes/wrc) | Angled orange and blue panels, wide side scoops |
| [Ford Puma Rally1](https://www.m-sport.co.uk/post/m-sport-crews-bid-farewell-to-rally1-cars-on-rally-italia-sardegna) | Rounded nose, purple and pink livery |
| [Škoda Fabia RS Rally2](https://www.skoda-motorsport.com/en/swedish-erc-round-royal-rally-of-scandinavia-three-skoda-fabia-rs-rally2-crews-on-the-podium/) | Green flares, black roof |
| [Citroën C3 Rally2](https://www.media.stellantis.com/em-en/citroen-racing/press/the-c3-r5-becomes-the-c3-rally2-with-a-new-visual-identity-and-a-package-of-upgrades) | Split lamps, red wing and white roof |
| [Volkswagen Polo GTI R5](https://www.volkswagen-newsroom.com/en/images/detail/volkswagen-polo-gti-r5-83767) | Short overhangs, narrow red and blue stripes |

## Group B and collision damage

The garage opens on the Varzi North. Press B four times for the classic selection, including the Delta HF Integrale. The Varzi Summit uses the [Integrale Evo rally hatch](https://collectingcars.com/for-sale/1992-lancia-delta-hf-integrale-evo) as a reference. The Varzi Cyclone follows the [Group B Delta S4](https://silodrome.com/lancia-delta-s4-group-b/) with its exposed rear mechanicals and raised wing. See the [MotorTrend Group B comparison](https://www.motortrend.com/features/group-b-rally-cars-a-look-back) and the [period rally car collection](https://www.motorsport-magazin.com/mehr-rallyes/news-269114-rallye-gruppe-b-autos-im-millionenwert-werden-versteigert/) used as visual references.

| Group B selection | Distinguishing details |
| --- | --- |
| Lancia Rally 037 Evo 2 | Low nose, four lamps and a raked rear spoiler |
| Audi Sport quattro S1 E2 | Deep chin spoiler, yellow end plates and box flares |
| Peugeot 205 Turbo 16 Evo 2 | Short hatch, multicolour bands, auxiliary lights and side scoops |
| Lancia Delta S4 | High roof intake and twin side ducts |
| Ford RS200 | Rounded nose, blue belt and rear arch |
| MG Metro 6R4 | Upright cabin and deep front and rear aero |

Three rivals start on a staggered grid and use the same suspension and tire physics as your car. They plan braking before turns and jumps, adapt to grip, and move laterally to overtake. POS tracks the order through the finish. An impact transfers momentum to both cars. An off-centre hit can spin either car. Rocks, tree trunks and towers stop or deflect you. Wall sections buckle. Tape and signs break away, and shrubs flatten. Spectators scatter from approaching cars, jostle and lean into each other, then return when the road clears. Anyone pushed into the sea swims back to shore. Watch the crowd on the left at the Bozburun start.

Impacts above a small threshold damage the panel facing the obstacle. The damage meter shows the combined percentage capped at 100 and the last affected panel. The damage diagram faces forward with the nose up. Damaged panels change from yellow through orange to red. Wheels and drivetrain provide orientation. Pause to see the four individual percentages. Front and rear damage cut power. Side damage affects tire grip and steering. Heavy damage produces smoke. R puts you back on the road with the damage retained. Restart the stage to repair the car. A heavily damaged car can still finish.

## Build from the Susuki root

The desktop game and web build share the lossless car and road sheets in [art/race](art/race/). Running the Rust game requires no JavaScript or WebAssembly. A locally baked car or route PNG overrides the corresponding shared sheet. For example, `VIRAJ_BAKE_IDS=0 cargo test --release --example viraj bake_cars -- --ignored` rebuilds the first car. Move its generated `art/sprites/drive/car00.png` aside to restore the shared version.

Only regenerate the artwork after editing its source. The offline car and terrain exporters compile exclusively into the test target. The terrain exporter requires a GPU. To regenerate all the sheets, run these commands before building.

```sh
cargo test --release --example viraj bake_portraits -- --ignored
cargo test --release --example viraj bake_cars -- --ignored
cargo test --release --example viraj bake_wheels -- --ignored
cargo test --release --example viraj bake_tiles -- --ignored
node examples/viraj/art.js
```

```sh
bash examples/viraj/package-mac.sh
```

The macOS script produces an ad hoc signed app in out. If a cloud provider adds Finder metadata that prevents strict signature validation, run packaging from a local checkout outside cloud storage. Sound uses NSSound and AudioToolbox on macOS, rodio on Windows and Linux, and Web Audio in the browser.

The packer uses ffmpeg to convert any locally edited race sheets into lossless .vra files. Desktop builds keep the soundtrack offline and use the audio banks embedded in the executable. The developer-only `--field` exporter uses the original rotation PNGs from the source checkout.

### Browser

Install the `wasm32-unknown-unknown` target and the version of `wasm-bindgen-cli` matching `Cargo.lock`. Build and serve the site from the repository root with the same commands as Field.

```sh
node tools/build-web.js
node tools/serve-web.js
```

Open [Aegean Rally](http://localhost:8080/play.html?game=viraj) in a WebGPU browser. Press **Enter** to race. To start with a particular garage selection, try [stage 7 at night with car 14](http://localhost:8080/play.html?game=viraj&stage=7&night=1&car=14).

The build generates WebAssembly and JavaScript in `web/pkg/` and the garage, race sheets, soundtrack and credits in `web/pkg/viraj/`. The browser fetches the selected route, cars and engine audio before the countdown. Music loads one track at a time. To check the packed sheets after building, run `cargo test --release --example viraj packaged_pixels_match_source -- --ignored`.

### Previews

Run `--preview --night` for garage portraits, day and night driving, both beam ranges and rear views. Run `--preview --launch` for the starting grid, boost, both rear views and a barrier strike. Run `--preview --stages` to capture a garage, driving, finish gate and results image for each route. The desktop executable accepts `--smoke` for a short window test and `--preview` for stills in out/viraj. Append `--reel` for a scripted drive with sound or `--motion` for a silent close-up of steering and wheel rotation. Use `--preview --modern` for the six new cars on both long stages, saved as `out/viraj/Modern.mp4`. Video modes require ffmpeg.

## Implementation

- Susuki draws flat RGBA sprites with an empty stack manifest. Each of the 26 cars has 320 driving angles and a fixed garage portrait. A build-time exporter projects shaped body sections into transparent PNGs. Race bodies and tires retain single-pixel silhouettes, trim, lamps and wheel arches. Low-contrast areas use 2×2 blocks to fit the surroundings. Garage sprites retain full detail. The running game only loads the resulting sprites. A four-sheet cache feeds one live body frame per car to the GPU. Susuki sprite strips follow suspension tilt and damage. Tires use their own vertical travel. Trees, people, props, debris, dust, the garage and the road tiles are also sprites. The ten stages share a 4×4 GPU tile cache. Only the active route is decoded. The engine provides weather, shadows and the HUD. The lighting pass applies colour grading, speed blur and impact feedback.
- The default garage portraits in [classics.png](art/sprites/classics.png), [groupb.png](art/sprites/groupb.png) and [modern.png](art/sprites/modern.png) were illustrated with built-in ImageGen using the [Porsche study](design/porsche-953-v2.png) and the [original](design/prompts.txt) and [modern](design/modern-prompt.txt) prompts. The portrait exporter applies the fictional liveries. The race and rotation exporters sample those marks in vehicle coordinates.
- Each tire sprite has 128 directions and 32 rotation frames per speed range. The steering geometry turns the inside wheel further than the outside wheel. Turn the steering during the countdown to see it at rest. Rim rotation follows each wheel's forward velocity, including reversing and cornering. The rear wheels stop under the handbrake. Airborne wheels coast.
- Five automatic gears use separate upshift and downshift thresholds. Steering, engine pitch, dust, camera lead and peripheral motion blur respond to speed. Dry flat-road top speeds range from 158 to 194 km/h.
- The 240 Hz model integrates sprung heave, pitch and roll, four unsprung masses, tire deflection, asymmetric damping, progressive stops and anti-roll coupling. Each tire receives a normal load and a limited longitudinal and lateral force. Airborne wheels cannot steer or propel the car.
- The 26 setups use gameplay tuning. Road heights are sampled at the wheel positions on a local tangent plane. Pitch and roll transform the chassis independently of each wheel. The Renva Dune uses a 40% front drive setting for gameplay. Three overlapping circles approximate each vehicle for collisions. Damage uses compressed sprite strips, a panel-specific WGSL shader and bouncing fragment sprites. The game has no rollover model.
- Automated tests check static load, an asymmetric bump, settling, free fall, slow and fast crest crossings, menus, pause, recovery and a complete solo drive with every car on each of the ten stages. Every jump in Cappadocia and Uludag must produce an airborne interval on every car. The pilot sends driving inputs to the same physics as the player.

## Rally photo references

The drawings use simplified markings and palettes. The reference photographs stay on the linked sites.

| Car | Details studied |
| --- | --- |
| [Lancia Stratos HF](https://www.footmanjames.co.uk/blog/lancia-stratos-hf-rally-legend) | Wedge nose, wraparound glazing, lamp pods and [louvred tail](https://www.rs65photos.com/home/classic-days-schloss-dyck-2016/lancia-stratos-hf/) |
| [Mitsubishi Lancer Evolution VI](https://web.motormagazine.co.jp/_ct/17245454) | Mäkinen red, white rocker panels, twin vents and tall wing |
| [Subaru Impreza WRC98](https://www.autosport.com/wrc/news/autosport-70-colin-mcraes-biggest-wrc-decision-4980341/4980341/) | Blue two-door body, yellow graphics, bonnet scoop and gold rims |
| [Toyota Celica GT-Four ST205](https://www.inveltcollection.com/toyota-celica-gt-four-st205-gr-a/p-98/) | Paired round lights, red and green bands, rear glass and bridge wing |
| [Porsche 911 4×4 Paris-Dakar, type 953](https://www.porsche.com/stories/innovation/how-a-porsche-911-won-the-1984-paris-dakar-rally/) | [Museum view](https://commons.wikimedia.org/wiki/File:Porsche_953_front-left_Porsche_Museum.jpg) of the raised fenders, bonnet lights, side stripes and white wheels |
| [Lancia Delta HF Integrale](https://www.fahrzeugbilder.de/bild/Motorsport~Rallyefahrzeuge~Lancia/157295/lancia-delta-hf-integrale-urspruenglich-gefahren.html) | Steep tailgate, flared arches, roof lip and striped white body |

Run the desktop build with `--preview` for `out/viraj/group-b.png`, `lineup.png`, `modern.png`, `millennium.png`, `legends.png`, `stage0.png` through `stage25.png`, plus `impact.png` and `front-damage.png`. The latter starts the car facing the verge for a controlled impact test. The 36-second 60 fps reel includes the six Group B cars, a roadside impact, a two-car impact and a run through the tape. The last two shots start from controlled positions and use the normal simulation.

### Rear lighting reference gallery

The rear panels, turn indicators, reflector strips and pillar lights are drawn in vehicle coordinates. The night renderer uses the same lamp centres as the sprite exporter. The artwork simplifies lens subdivisions at racing scale. Run `--preview --field` for rear comparisons, sponsor previews and crowd lighting. It writes five `rear-*.png` sheets with the reference and race views side by side.

| Garage slot | Reference photos |
| --- | --- |
| 01 | [Lancia Stratos HF](https://silodrome.com/lancia-stratos-hf-car/) |
| 02 | [Mitsubishi Lancer evo VI Tommi Makinen](https://www.iconicauctioneers.com/2000-mitsubishi-lancer-evo-vi-tommi-makinen-rec16475-1-stoneleigh-0226) |
| 03 | [Subaru Impreza WRC 1998](https://girardo.com/car/1998-subaru-impreza-wrc98-3/) |
| 04 | [Toyota Celica GT Four ST205](https://www.inveltcollection.com/toyota-celica-gt-four-st205-gr-a/p-98/) |
| 05 | [Porsche 911 953 Dakar](https://espirituracer.com/noticias/una-unidad-historica-del-porsche-911-safari-sera-subastada-en-monterrey/) |
| 06 | [Lancia Delta HF Integrale EVO](https://collectingcars.com/for-sale/1992-lancia-delta-hf-integrale-evoluzione-3) |
| 07 | [Lancia 037 Group B](https://girardo.com/car/1984-lancia-037-rally-evo-2-group-b-9/) |
| 08 | [Audi sport quattro S1 E2](https://girardo.com/car/1985-audi-sport-quattro-s1-e2-group-b-3/) |
| 09 | [Peugeot 205 T16 Evo 2](https://www.mad4wheels.com/peugeot/205-t16-evo2-rally-1986/car-wallpaper-700320) |
| 10 | [Lancia Delta S4 Martini](https://silodrome.com/lancia-delta-s4-group-b/) |
| 11 | [Ford RS200 Group B](https://www.classicandsportscar.com/news/super-low-mile-ford-rs200-set-race-retro-sale) |
| 12 | [MG Metro 6R4](https://www.iconicauctioneers.com/1986-mg-metro-6r4-rec13657-1-silverston-0824) |
| 13 | [Toyota GR Yaris Rally1](https://toyotagazooracing.com/jp/eventexhibition/tokyoautosalon/lineup/) |
| 14 | [Hyundai i20 N Rally1](https://www.carexpert.com.au/car-news/hyundai-motorsport-reveals-hybrid-i20-n-rally1-wrc-racer) |
| 15 | [Ford Puma Rally1](https://www.go4speed.lv/lv/news/wrc/13422-martins-sesks-un-renars-francis-wrc-sezonai-pieskir-jaudu-ar-jaunu-auto-dizainu/) |
| 16 | [Skoda Fabia RS Rally2](https://www.skoda-motorsport.com/en/skoda-motorsport-celebrates-125-years-of-success-fabia-rs-rally2-to-receive-additional-equipment/) |
| 17 | [Citroen C3 Rally2](https://toranzowrc.com/el-citroen-c3-rally2-de-alejandro-cachon-a-punto-para-su-debut-en-el-rally-monte-carlo/) |
| 18 | [VW Polo GTI R5](https://www.ir7.at/content/fotos_brr_test_072020_thurnundtaxis_herczig_baumschlager.html) |
| 19 | [Mitsubishi Evo IX](https://www.classic-trader.com/de/automobile/inserat/mitsubishi/lancer/lancer-evolution-ix/2007/448395) |
| 20 | [Subaru Impreza WRC 2006](https://www.iconicauctioneers.com/2006-subaru-impreza-wrc-rec09402-1-0220) |
| 21 | [Ford Focus WRC 2007](https://collectingcars.com/for-sale/2007-ford-focus-wrc) |
| 22 | [Citroen Xsara WRC](https://poa.tv/citroen/2023/ce-que-vous-ne-savez-pas-sur-la-citroen-xsara-wrc) |
| 23 | [Peugeot 307 WRC](https://girardo.com/car/2004-peugeot-307-wrc-1/) |
| 24 | [Skoda Fabia WRC 2005](https://racecarsdirect.com/Advert/Details/140181/mcrae-skoda-fabia-wrc) |
| 25 | [BMW M3 E30](https://collectingcars.com/for-sale/1990-bmw-e30-m3-1) |
| 26 | [Porsche 959 Paris Dakar](https://uncrate.com/1985-porsche-959-paris-dakar-rally-car/) |

### Vertical footage

Run the Mac executable with `--preview --short` from the repository root with ffmpeg on PATH. It writes a square, HUD-free camera master at 60 fps to `out/viraj/short-camera.mp4` and synchronized 48 kHz mono float32 engine audio to `out/viraj/short-engine.f32`. The shots use staged starting positions and normal simulation ticks, including a Peugeot to Toyota transition at 12 seconds on the same Cappadocia crest. Keep the middle 9:16 region for a portrait cut.

Wheels now follow the projected wheel arch plus the suspension stroke at the corresponding chassis corner. Long jumps retain takeoff rotation with airborne damping. A high-speed damper and hydraulic bump stop reduce rebound. Spectator cameras glint near fast passes. Hard landings kick up gravel, spray or powder from the tires making contact.
