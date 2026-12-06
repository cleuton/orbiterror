# orbiterror.com

<p>
  <a href="README.pt-BR.md"><img src="https://flagcdn.com/24x18/br.png" width="24" height="18" alt="Português"> Português</a>
  &nbsp;·&nbsp;
  <a href="README.md"><img src="https://flagcdn.com/24x18/us.png" width="24" height="18" alt="English"> English</a>
</p>

<a href="https://youtu.be/FbPs5mvKd98" title="Watch the orbiterror.com teaser">
  <img src="https://img.youtube.com/vi/FbPs5mvKd98/maxresdefault.jpg" width="720" alt="orbiterror.com teaser: click to play">
</a>

▶ [Watch the teaser](https://youtu.be/FbPs5mvKd98)

Version 0.7.0 (Module 7)

A first person game about a dark space station, written in Rust with its own ray
tracer, and a course that teaches how it is built, one module at a time.

## The story

An orbit control error has struck the station, and it is falling toward the
atmosphere. Get through the dark maze of corridors to the shuttle bay before it
burns.

The helmet visor counts down to the moment the station breaks apart. Find the
airlock door with the red lamp and walk into it before the time runs out. If the
countdown reaches zero, the station disintegrates and the run is lost. Every run
builds a new maze, and the time you get comes from that maze, so every run can
be won. In the last minute the figures turn red and blink, the view shakes, heat
creeps in from the edges and the metal creaks more often.

## Before the first step

- Every start of the game opens with a short film, with its own sound and no
  music. **Escape** skips it. Then the menu comes up and the music begins.
- The menu and the help are in **Portuguese** (the first time) or **English**:
  **L** switches, and the choice is kept.
- **H** in the menu opens the help: the story, the goal, the keys, the
  biobots, your tools, the map, the refills and the clock, in seven pages.
- The station itself speaks only English: visor, warnings and end messages are
  the same in both languages.

Module 7 is the last one that adds features to the game. Module 8 takes the
same game to the web browser.

## The ray gun

Your right hand, in the glove of the pressure suit, holds a ray gun.

- A small crosshair marks the middle of the view. Aim with the mouse and fire
  with the left button or Space: one press, one shot.
- A shot flashes, cracks across the corridor, throws sparks and leaves a burn
  mark that stays for the rest of the run.
- The gun holds 6 charges, shown beside the clock. Empty, it only clicks.
- Charge cells hang on some corridor walls, with a small blinking light, and are
  marked on the map. Near one, press E to take 3 charges, up to 6.

## They are still here

The aliens who struck the station never came aboard. Their biological drones
did, as seeds inside micrometeorites, and they have been growing in the dark.
**One touch from any of them kills.**

- **Worms** are pale centipedes as long as an arm. They are blind and feel
  movement: stand still and a worm ignores you. It comes fast, along floor,
  walls and ceiling, and bursts when it reaches you. Only a shot in the head
  stops it. Listen for many small feet.
- **Goo blobs** are lumpy balls that glow lime green and hum like a motor. They
  go after light: your lantern, the flash of a shot, a lit glow stick. Switch
  the lantern off (F3) and they lose you. Before spitting a bolt a blob glows
  much brighter for half a second: move. One good shot kills it.
- **Glow sticks**: you carry 7. The right mouse button throws one. While it
  rolls, worms feel it; while it shines, blobs see it; and either prefers the
  nearer thing.

No chase lasts more than a few seconds, so you can get away without fighting.
The usual maze starts with two of each, never near you. `--no-biobots` leaves
the station empty.

## The game around the maze

- After the film comes a title picture with a menu. Enter starts a run.
- Escape during a run (or switching to another window) pauses it into the same
  menu. Enter resumes it exactly where it stopped, and G gives it up.
- Every run ends with a short message, whether you escaped, the station burned
  or you gave up, and then the menu comes back.
- The maze grows only when you ask: B in the menu makes the next one 4 tiles
  wider, up to 101. Bigger mazes also give a little less spare time per metre.
- Your best escape time for each maze size is kept between starts.

The station's power is failing:

- a few ceiling lamps still work, most flicker or are dead, and the ones along
  the way to the shuttle bay work a little more often;
- dust floats in the beam of your lantern, and the metal shows bare steel
  where the paint has gone and dull rust everywhere else;
- the helmet map needs energy to load. Press F2, wait, and it appears for ten
  seconds with blotches covering parts of it.

The station can be heard. Play with headphones if you can:

- your boots on the grating, the hum of the machines that still run, the buzz
  of failing lamps, wires that crackle, metal that creaks;
- your own breathing inside the helmet, faster in the last minute, and the roar
  when the station breaks apart;
- every sound comes from its place: left or right, near or far, muffled behind
  walls;
- and sometimes, far away, something that is not the station;
- quiet background music in a loop, which M switches off and on.

All the sound effects are synthesised by the game's own code and mixed by its
own mixer. Without an audio device the game logs one line and runs silent.

## Requirements

- A stable Rust toolchain, installed with [rustup](https://rustup.rs)
- A graphics card with a Vulkan, Metal or DirectX 12 driver
- On Linux, the ALSA development files to build (`libasound2-dev` on Debian and
  Ubuntu, `alsa-lib-devel` on Fedora)
- Optional: headphones or speakers
- Keyboard and mouse

## Build and run

```sh
cargo run --release
```

Run the tests with `cargo test --workspace`. The drawing tests need a graphics
adapter; a software one is enough.

## Options

Pass them after two dashes, for example `cargo run --release -- --seed 42`.

| Option | Default | Meaning |
| --- | --- | --- |
| `--seed <number>` | random | Maze of the first run, at whatever size is chosen then; the same number and size give the same maze |
| `--size <tiles>` | 21 | Starting size: tiles per side, odd, 5 to 101. B in the menu grows it from there |
| `--sensitivity <value>` | 1.0 | Mouse speed, above 0 up to 10 |
| `--resolution <w>x<h>` | 640x360 | Internal image, 64x36 to 3840x2160 |
| `--countdown <seconds>` | from the maze | Time before the station burns up, 1 to 86400, for every run |
| `--best-times <path>` | in your data folder | File for the best times |
| `--no-biobots` | off | An empty station: no worms and no goo blobs |
| `--no-cutscene` | off | Start on the menu, without the opening film |
| `--lang <pt\|en>` | the saved one | Language of the menu and help this time; it is not saved |
| `--debug-map` | off | F2 shows the whole map at once, with no loading and no blotches |
| `--version` | | Print the version |
| `--help` | | Print the options |

## Controls

In the menu:

| Input | Action |
| --- | --- |
| Enter | Start or resume |
| B | Harder: bigger maze |
| G | Give up (paused run) |
| H | Help |
| L | Language: Portuguese or English |

In the help:

| Input | Action |
| --- | --- |
| Right, Down, Page Down, Enter | Next page |
| Left, Up, Page Up | Previous page |
| L | Language |
| H, Escape | Back to the menu |

During the opening film only Escape does anything: it skips to the menu.

In a run:

| Input | Action |
| --- | --- |
| W, A, S, D | Move |
| Shift (held) | Run |
| Mouse | Look |
| Left mouse button, Space | Fire |
| Right mouse button | Throw a glow stick |
| E | Pick up a charge cell |
| Tab | Release or grab the mouse |
| Click (mouse released) | Grab the mouse again, without firing |
| F1 | Debug overlay |
| F2 | Map |
| F3 | Lantern on or off (blobs see it) |
| F4 | Dust on or off |

Everywhere:

| Input | Action |
| --- | --- |
| M | Music on or off |
| Escape | Menu (in a run) or quit (in the menu) |

On the message at the end of a run, Enter, Space, Escape or a click go back to
the menu after the first second; after eight seconds it goes back by itself.

The F1 overlay shows the version, frame rate, frame time, seed, position, maze
size, the sound (`audio: off`, or the sample rate, the voices playing and the
music), the gun: charges, sparks, burn marks and refills left, and the
biobots: how many live, sticks left, how many are chasing and the time their
behaviour took. F2 asks for the map: it loads slowly, shows blotches and closes by
itself. With `--debug-map` it is instant, whole and toggled.

## The opening film

The game plays `assets/video/intro.mp4`: an MP4 file with Motion JPEG video
and MP3 sound, read by the game's own code. To use a film of your own, convert
it with [ffmpeg](https://ffmpeg.org), which is needed only for this step:

```sh
ffmpeg -i cutscene-original.mp4 -vf "scale=960:-2,fps=24" -c:v mjpeg -q:v 5 -pix_fmt yuvj420p -c:a libmp3lame -ar 48000 -ac 2 -b:a 160k assets/video/intro.mp4
```

Without the file, or with one the game cannot read, it says why in one line and
opens on the menu.

## Best times and settings

They are a small text file, one line per maze size, such as `21 83.42`:

| System | File |
| --- | --- |
| Linux and other Unix | `$XDG_DATA_HOME/orbiterror/best-times.txt`, or `~/.local/share/orbiterror/best-times.txt` |
| Windows | `%APPDATA%\orbiterror\best-times.txt` |
| macOS | `~/Library/Application Support/orbiterror/best-times.txt` |

If the file cannot be read or written, the game says so in one line and keeps
the times until it is closed.

The chosen language is kept in `settings.txt` in the same folder, as one line,
`language pt` or `language en`.

To listen to each sound on its own, `cargo run --release -p app --example
sounds` writes WAV files into `target/sounds/` and redraws the waveform pictures
of the Module 3 handout. `cargo run --release -p game-core --example brain`
measures the time the biobots take to think. `cargo run --release -p app --example screens` draws
the menu and the help in both
languages, the visor, the gun and the end screens without a window, `--example
curves` redraws the plots of the Module 4 and 5 handouts, and `--example timing`
measures how long the graphics card takes for a frame.

## License

The code is under the Apache License 2.0. See [LICENSE](LICENSE).

The background music, "Station X" by Cleuton Sampaio, is not covered by that
licence: all rights are reserved by the author. See
[assets/music/README.md](assets/music/README.md).

Neither is the title picture, by Cleuton Sampaio. See
[assets/images/README.md](assets/images/README.md).

Nor is the opening film, supplied by Cleuton Sampaio. See
[assets/video/README.md](assets/video/README.md).
