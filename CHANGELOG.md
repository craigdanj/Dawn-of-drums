# Changelog

## Unreleased

- Added twelve hand-written jam tracks to play along to, under a new Jam genre: Last Call (slow blues), Stay on the One (funk vamp), Salt Air (bossa nova), Dusty Crates (boom bap), Lean Into It (half-time shuffle), Sunday Best (Motown soul), Mirrorball (disco), Boxcar (country train), Parade Route (second line), Paper Boats (jazz waltz), Concrete (half-time heavy) and Odd One Out (easy 7/8). Each starts with a count-in.
- Added eight more hand-written songs: Slow Honey (neo soul), Long Division (math rock), The Lighthouse Keeper and Glass Machinery (progressive), Shade Tree (reggae), Lagos After Dark (Afrobeats), Chrome and Neon (80s rock) and Leave the Porch Light On (ballad).
- Renamed the six songs to suit their beats: Hold Your Breath, Kick the Door In, Orbit in Seven, Late for Dinner, Quarter Past Midnight and Mud on My Boots.
- Fixed swing, shuffle and triplet grooves in the library playing almost straight: their swung hits now sit on the triplet.
- Clicking the logo in the header opens an About box: the logo large, the name, and the version, author and year.
- The macOS app icon is now the drum logo on a dark rounded square, so the Dock shows it without a grey tile.
- Added six hand-written songs (pop, rock, progressive, funk, jazz, blues), played from a new SONGS tab in the browser. Each song carries its own patterns, written bar by bar as drum tab in `src/songs.rs`: no bar comes twice running, ghost notes and accents use the kit's soft and hard recordings, each song's drummer sits slightly off the grid in their own way, and swing and shuffle are written on a true triplet grid. Loading one replaces the patterns and song arrangement and keeps the kit and mix. These replace an earlier set of 57 songs generated from the groove library.
- Renamed the app Dawn of Drums (crate and program `dawn-of-drums`), with a sun-drum logo in the header and a macOS app icon. Project files, their format and the autosave folder are unchanged, so Iron Room projects and autosaves still open.
- Moved from Soniclaw to the Ichos framework. Playback runs as an Ichos instrument in an Ichos standalone session; voices use the Ichos sampler (Catmull-Rom interpolation instead of Soniclaw's sinc), the effects use Ichos DSP (a different room reverb algorithm, and the limiter now looks ahead 1 ms), and WAV/MIDI files go through ichos-io. MIDI export is byte-identical; WAV renders match the Soniclaw build to within about 0.2 dB on average. The vendored Soniclaw source is removed.
- Redrew the interface with ichos-vello on the GPU, replacing eframe and crug, with the same pages and controls. The drum grid fits its rows to the page and scrolls with the wheel (Shift for across).
- Reskinned the desktop UI with crug's skeuomorphic controls: machined modules, a backlit transport readout, skinned performance pads with strike-height velocity, a colour-coded drum grid, meter-faders in the mixer, and EQ/dynamics/tone modules with a compressor curve in Channel FX.
- Kit tab: a playable overhead picture of the kit (`assets/kit/overhead.png`) with clickable zones mapped onto it (default view, pads one click away). Snare rim and shell, hi-hat edge/middle/bell and pedal, and ride bell have their own articulations; pieces light up on hits and during playback. Quick trackpad taps on the kit and pads now always register.
- Updated eframe to 0.38 (required by crug). crug is a path dependency at `../crug`.

## 0.1.0 — 2026-11-21

First native Rust/Soniclaw edition: original factory content and groove library, sample playback, native pads/editor/song/mixer, MIDI input/overdub, portable projects, custom recording imports and shared-engine WAV/MIDI exports. This standalone edition is separate from the JUCE version. See [release notes](docs/releases/v0.1.0.md) for compatibility and validation scope.
