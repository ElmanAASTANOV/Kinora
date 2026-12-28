# Kinora

A small media server for the home network, made for the first Raspberry Pi Zero W. Everybody at home opens a web page and watches. The Pi only stores and sends the files.

![The home page of Kinora](docs/home.jpg)

- **Small.** One program of 4 to 7 MB, written in Rust, with SQLite and the whole web page inside. [Download it](#download-and-run) and run it; it needs nothing else.
- **Little memory.** About 3 MB, also with 1,000 movies, three viewers and an upload at once.
- **Upload in the browser**, with cover, director, genres and story. A broken upload goes on where it stopped.
- **Series.** The parts of a series stand together, and at the end of one Kinora offers the next.
- **Subtitles**, search, and a player that remembers where you stopped.
- **No accounts.** Watching is open to everybody in the network. One password protects uploading, editing and deleting.
- **Your files stay yours.** Movies are plain files in a folder, with `.nfo` files as Kodi writes them.

Kinora never converts a movie, because the Pi is too slow for that. MP4 files with H.264 and AAC play everywhere.

> The memory numbers come from a 64-bit Linux container. All programs in `dist` pass the tests: those for Mac and 64-bit ARM on a real processor, the others on an emulated one. Nobody has measured Kinora on a real Pi yet. [Measure](#measure) shows how to do that.

| | |
|---|---|
| ![A movie with its series](docs/movie.jpg) | ![The player](docs/player.jpg) |
| ![Editing a movie](docs/edit.jpg) | <img src="docs/phone.jpg" alt="The home page on a phone" width="260"> |

## Download and run

The folder [`dist`](dist) holds finished programs. You don't need to build or install anything else. Paste this on the computer that keeps the movies; it picks the right program by itself:

```sh
mkdir -p ~/kinora && cd ~/kinora
curl -fL -o kinora "https://github.com/ElmanAASTANOV/Kinora/raw/main/dist/kinora-$(uname -s)-$(uname -m)"
chmod +x kinora
KINORA_PASSWORD='your password' ./kinora
```

Open `http://localhost:4700` on the same computer, or `http://raspberrypi.local:4700` from another one, with the name or address of yours. Upload a movie there, or copy one into the new folder `~/kinora/movies`. Ctrl+C stops Kinora.

| Computer | Program |
|---|---|
| Raspberry Pi Zero, Zero W, 1 | [`kinora-Linux-armv6l`](dist/kinora-Linux-armv6l) |
| Raspberry Pi Zero 2 W, 3, 4, 5 with a 64-bit system | [`kinora-Linux-aarch64`](dist/kinora-Linux-aarch64) |
| Raspberry Pi 2, and Zero 2 W, 3, 4 with a 32-bit system | [`kinora-Linux-armv7l`](dist/kinora-Linux-armv7l) |
| Linux on a PC, laptop, NAS or server with an Intel or AMD processor | [`kinora-Linux-x86_64`](dist/kinora-Linux-x86_64) |
| Linux on any other 64-bit ARM computer | [`kinora-Linux-aarch64`](dist/kinora-Linux-aarch64) |
| Mac with an M1 or newer, macOS 11 or newer | [`kinora-Darwin-arm64`](dist/kinora-Darwin-arm64) |

If you are not sure, `uname -m` prints the last part of the name. The Linux programs run on every distribution, because they bring all they need. `dist/SHA256SUMS` holds their checksums.

**On a Mac**, download it with `curl` as above. If you download it with a browser, macOS blocks it, because Apple has not checked it; `xattr -d com.apple.quarantine kinora` lifts that.

### Start it with the computer

This is for a Raspberry Pi or another Linux with systemd. It assumes the user `pi`; change the name if yours differs.

Put the password into `/home/pi/kinora/settings`, one line, and let only yourself read it with `chmod 600 settings`:

```sh
KINORA_PASSWORD='your password'
```

Write `/etc/systemd/system/kinora.service`, with `sudo`:

```ini
[Unit]
Description=Kinora
After=network.target

[Service]
User=pi
WorkingDirectory=/home/pi/kinora
EnvironmentFile=/home/pi/kinora/settings
ExecStart=/home/pi/kinora/kinora
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl enable --now kinora
journalctl -u kinora      # what it says
```

To update, download the new program under another name, move it over the old one, and restart:

```sh
cd ~/kinora
curl -fL -o new "https://github.com/ElmanAASTANOV/Kinora/raw/main/dist/kinora-$(uname -s)-$(uname -m)"
chmod +x new && mv new kinora && sudo systemctl restart kinora
```

## Settings

Kinora reads its settings from the environment. With the service above, they go into the file `settings`.

| Setting | What it is | Without it |
|---|---|---|
| `KINORA_PASSWORD` | The password for uploading, editing and deleting | Those are off |
| `KINORA_MOVIES` | Folder with the movies, such as a USB disk. It must exist | `movies`, which Kinora creates |
| `KINORA_DATA` | Folder for the database and the small pictures | `data`, which Kinora creates |
| `PORT` | Where to listen | `4700` |

## Upload

Open **Upload** at the top of the page, enter the password, and drop movies there.

- MP4, M4V, MOV and WebM go up as they are. An MKV becomes an MP4 in your browser on the way, without a loss of quality.
- Browsers can't play AC-3 or DTS sound. The page tells you so, and shows the `ffmpeg` command that converts such a movie on your computer.
- If the connection breaks, the upload goes on by itself. After you close the page, choose the same file again and it goes on from where it was. An MKV starts over.
- Title and year come from the file name, the cover from the movie. You can change them, and add director, genres and story, also while the movie goes up. Director and series open a list of everything that is in Kinora already; type to add a new one.
- **Series:** give movies the same series name, such as `The Dark Knight` or `Alien`, and they stand together. They follow each other by year; a part number changes that. At the end of a movie, Kinora offers the next part.
- Below, the page lists all movies, also those that you copied yourself, with **Edit** and **Delete**. After the login, every movie page has an **Edit** button too.
- You can browse and watch in the meantime, but keep the tab open.

Kinora adds the movie, an `.nfo` and the pictures to the movie folder. It never overwrites a movie, and deletes one only when you press **Delete**; then the movie is gone for good, with its `.nfo`, pictures and subtitles. When you edit one, only the `.nfo` and the pictures next to it change, and what other programs wrote into the `.nfo` stays. Unfinished uploads lie in the hidden folder `.kinora-uploads` inside it. 200 MB of the disk always stay free.

A new password logs everybody out.

## The movie folder

You can also copy movies into it yourself. Subfolders work too. Kinora looks again whenever somebody opens the page, and leaves out an MP4 until it is copied completely.

| File | What it does |
|---|---|
| `Sintel (2010).mp4` | The movie. Title and year come from the name; `Sintel.2010.1080p.x264.mp4` works too |
| `Sintel (2010).jpg` | The cover. JPG, PNG or WebP, wide or tall |
| `Sintel (2010)-fanart.jpg` | A wide picture for the top of the pages |
| `Sintel (2010).en.srt` | Subtitles, with the language in the name. SRT or VTT |
| `Sintel (2010).nfo` | Title, year, story, genres, director and series, as Kodi writes them |

```xml
<movie><title>Sintel</title><year>2010</year><director>Colin Levy</director><genre>Fantasy</genre>
  <set><name>Blender Open Movies</name><part>3</part></set><plot>A young woman looks for a dragon.</plot></movie>
```

Without these files, Kinora takes story, genre and cover from the MP4 itself. If there is no cover at all, it draws a title card.

**MP4 with H.264 and AAC plays everywhere.** Kinora never converts a movie. It also lists MKV, WebM and MOV; whether they play depends on the browser. The page says so if a browser can't play an MP4.

## Measure

```sh
tools/measure.sh http://raspberrypi.local:4700
```

It takes about a minute and shows speed, processor and memory of the Pi with one, two and three viewers. A 1080p movie usually needs 5 to 10 Mbit/s.

## Keys

| Key | Does |
|---|---|
| Space, K | Play, pause |
| Left, Right | 10 seconds back, forward |
| Up, Down | Volume |
| F, M, C | Full screen, mute, subtitles |
| Esc | Back |
| / | Search |

Outside the player the arrow keys walk over the movies.

## How it works

| File | Does |
|---|---|
| `src/server.rs` | HTTP, one thread for each connection. The kernel passes movies from disk to network with `sendfile` |
| `src/library.rs` | Reads the folder, keeps SQLite, writes the zipped list that visitors get |
| `src/upload.rs` | Takes uploads in parts, writes them straight to disk, puts finished movies in their place |
| `src/door.rs` | Checks the password and the login cookie |
| `src/mp4.rs` | Length, size, formats and tags of an MP4, with a few small reads |
| `src/pictures.rs` | Small WebP copies, made in a separate process so that their memory is given back |
| `src/nfo.rs` | Reads and changes the `.nfo` files |
| `tools/cc-zig.sh` | Compiles SQLite and WebP for Linux and the Pi with zig |
| `tools/dist.sh` | Builds the programs in `dist/` |
| `web/` | The page: plain HTML, CSS and JavaScript. `build.rs` packs it into the program |

## Build it yourself

You need [Rust](https://rustup.rs) and a C compiler, on macOS or Linux.

```sh
KINORA_PASSWORD='your password' cargo run --release      # http://localhost:4700
cargo test
cargo clippy --all-targets
```

To build for a Raspberry Pi or another Linux, you also need [zig](https://ziglang.org/download/), which compiles the C parts. The other targets are in `tools/dist.sh`, which builds all programs in `dist/` on a Mac.

```sh
rustup target add arm-unknown-linux-musleabihf
cargo build --release --target arm-unknown-linux-musleabihf      # Raspberry Pi Zero W
```

Use plain `cargo build`, not `cargo zigbuild`: with zig 0.17, the latter adds a memory manager that loses about 5 KB with every connection.

To build `web/vendor/mediabunny.js` again, copy `tools/mediabunny-entry.js` into an empty folder, and there:

```sh
npm install mediabunny@1.66.8
npx esbuild mediabunny-entry.js --bundle --minify --format=iife --legal-comments=inline --outfile=mediabunny.js
```

## Safety

Everybody in the network can watch everything. Don't open the port to the internet.

Kinora speaks plain http, so the password travels unencrypted through your network. Take one that you use nowhere else.

## Thanks

- [Geologica](https://fonts.google.com/specimen/Geologica), the font, under the SIL Open Font License: `web/fonts/LICENSE`.
- [Mediabunny](https://mediabunny.dev) 1.66.8, which turns MKV into MP4 in the browser, under the Mozilla Public License 2.0: `web/vendor/mediabunny-LICENSE`.
- The pictures above show the [Blender open movies](https://studio.blender.org/films/) Elephants Dream, Big Buck Bunny, Sintel, Tears of Steel and Cosmos Laundromat, © Blender Foundation, [CC BY](https://creativecommons.org/licenses/by/3.0/), and The General (1926), which is in the public domain.
