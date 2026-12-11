# Building PlayRO

PlayRO is one repository with everything as plain folders:

```
client/    the nostalRE client (Rust/wgpu), Apache-2.0 (client/NOTICE)
server/    rAthena with nostalRE's and PlayRO's changes, GPL-3.0
ios/       the iOS host, plus what every platform shares: ios/scripts (the build scripts), ios/server-data
           (PlayRO's NPC scripts and db imports), ios/servers (the in-process server glue), ios/assets (HUD art, icon)
mac/  windows/  linux/  android/  deck/    the other platforms' hosts and build scripts
cloud/     the optional cloud-save server
data/      your own game files (git-ignored; data/README.md)
```

Every host is a small Rust program that runs rAthena's login, char and map servers in-process (each built as its own
library with its own copy of rAthena's globals) and the client on the main thread. Builds go to `build/`
(git-ignored).

## Be honest about the build machine

- **The build scripts run on macOS on Apple silicon.** Mac and iOS need it anyway; Windows is cross-compiled there
  with mingw-w64, Android with the NDK, and the Linux AppImage in Docker. The scripts also use macOS tools (`sips`,
  `xcrun swift` for the icons, `shasum`, `stat -f`).
- **There is no native Windows or Linux build script.** Building on Windows (MSYS2/MinGW) or natively on Linux should
  be possible from the same sources (the AppImage build is a plain Linux build inside Ubuntu 20.04), but it is not
  scripted or tested here.
- **The native Steam Deck host** builds on the Deck itself (deck/README.md). The AppImage is the easier way to the
  Deck.

## Common prerequisites

- macOS on Apple silicon with Xcode (the scripts use `/Applications/Xcode.app`; set `DEVELOPER_DIR` for another
  copy). The command line tools alone are enough for everything but iOS.
- [rustup](https://rustup.rs). The hosts pin Rust **1.97.1** (`*/host/rust-toolchain.toml`) with their targets; the
  scripts keep rustup and cargo state inside the repository (`.rustup/`, `.cargo/`, git-ignored) and install the
  toolchain there on first use. Set `RUSTUP_HOME` / `CARGO_HOME` to use your own instead.
- Homebrew: `brew install cmake`. Python 3 and `sqlite3` (macOS has both).
- `git`: the packaging steps take rAthena's data from the repository's tracked files (`git ls-files server/conf
  server/db server/npc`), so build from a git clone, not from a zip of the source.
- Your game files in `data/` (data/README.md).

### English text (recommended, once)

```sh
pip3 install pyyaml
ios/scripts/build-english.sh        # -> build/english/game-data/data (about 90 MB, needs network)
```

Every platform's package step picks it up when it exists. Without it the game shows kRO's Korean names.

### Optional: the game-data zip

```sh
ios/scripts/build/gamedata.py make   # data/client as build/gamedata/cache/g<N>/PlayRO-gamedata-g<N>.zip
```

One `PlayRO/` folder with a `DATA-VERSION` file: extract it where the platform looks (data/README.md, "Per
platform"). Handy for Windows, Android and Linux devices.

## Mac (Apple silicon)

```sh
mac/build.sh             # servers (~1-2 min) + host (cargo, ~6 min cold) + package -> build/mac/PlayRO.app
mac/build.sh install     # copies it to ~/Applications/PlayRO.app (NOSTALRE_MAC_INSTALL: another folder)
mac/build.sh game        # optional: fills ~/Library/Application Support/nostalRE/game with APFS clones of data/client
```

The first launch also fills the game folder from `data/client` (the path is baked in at build time). Signing is ad
hoc; `NOSTALRE_MAC_SIGN="Apple Development: ..."` signs with a keychain identity, `PLAYRO_MAC_BUNDLE_ID` sets the
bundle id. Run it from `~/Applications`: an app reading files in `~/Downloads` or `~/Documents` gets macOS's
file-access prompt. More: mac/README.md.

## iOS (iPhone, iOS 16+), with your own signing team

You need a paid or free Apple developer account in Xcode, an "Apple Development" signing identity in your keychain,
and a development provisioning profile that covers your bundle id (a wildcard team profile, or the one Xcode makes
when you build any app with that bundle id for your device). Pick a bundle id your team can sign:

```sh
export PLAYRO_BUNDLE_ID=com.yourname.playro
export NOSTALRE_PROFILE="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles/<your profile>.mobileprovision"

ios/scripts/build-servers.sh device   # rAthena as NostalreLogin/Char/Map + RASQLite frameworks
ios/scripts/build-client.sh device    # the app's executable (aarch64-apple-ios)
ios/scripts/package.sh device         # build/app-device/nostalRE.app (unsigned)
ios/scripts/sign-device.sh            # signs it with your identity and profile (only what the profile grants)
```

Install and give it the game files (the phone must be paired with Xcode and in Developer Mode):

```sh
export NOSTALRE_DEVICE_NAME="<your iPhone's name or UDID>"   # xcrun devicectl list devices
ios/scripts/run-device.sh install
ios/scripts/run-device.sh launch first 30    # once, so the app makes its folders and logs its free space
ios/scripts/run-device.sh game               # copies data/client into the app's Documents/nostalRE (~4.8 GB)
ios/scripts/run-device.sh english            # copies build/english into the game folder's data/
```

Or copy the game folder by hand: Finder › your iPhone › Files › PlayRO, into `nostalRE`. A free developer account's
apps expire after 7 days (rebuild and reinstall; the save stays).

**Simulator**: `build-servers.sh sim`, `build-client.sh sim`, `package.sh sim` (signed ad hoc), then
`xcrun simctl install booted build/app-sim/nostalRE.app` and copy your game files into the app's
`Documents/nostalRE` (`xcrun simctl get_app_container booted $PLAYRO_BUNDLE_ID data`).

## Windows (x86_64), cross-compiled on the Mac

```sh
brew install mingw-w64 cmake
windows/build.sh         # servers (DLLs) + host (PlayRO.exe) + package + zip
```

Output: `build/windows/PlayRO/` (PlayRO.exe, the server DLLs, server data, HUD art, English text, README.txt) and
`build/windows/PlayRO-windows.zip`. No game files are inside: on the PC, put the contents of `data/client` (or the
game-data zip's `PlayRO` folder) beside `PlayRO.exe`, or let the app ask for the folder once. Windows 10/11 x64; the
build is not code-signed, so SmartScreen warns on first run.

## Linux / Steam Deck (AppImage)

Needs Docker Desktop (the compiles run in an Ubuntu 20.04 linux/amd64 image, under emulation on Apple silicon, so the
program needs glibc 2.31 at most).

```sh
linux/build.sh           # image + servers + host + package + appimage + check -> build/linux/PlayRO-x86_64.AppImage
linux/build.sh test      # optional: in an Arch Linux container, the AppImage's server test with data/client
```

On the PC or Deck: put the game files in `~/Games/PlayRO` (or beside the AppImage), `chmod +x` the AppImage and run
it. On the Deck, add it to Steam as a non-Steam game and play it from Game Mode or the library (Steam Input then
reaches the game). The first cold build is slow under emulation (expect 30+ minutes); later builds reuse the Docker
volume `playro-linux-<hash>`.

## Steam Deck (native host)

Built on the Deck in a Steam Runtime distrobox: deck/README.md.

## Android (arm64, Android 12+)

Needs, outside the repository:

- the Android SDK at `~/Library/Android/sdk` (or `ANDROID_HOME`) with `platform-tools`, `build-tools`,
  `platforms;android-36` and an `ndk;...` (Android Studio's SDK Manager or `sdkmanager`);
- a JDK (`brew install openjdk@21`, or `JAVA_HOME`);
- `cargo-ndk`: `CARGO_HOME=$PWD/.cargo cargo install cargo-ndk --locked` (the scripts look in the repository's
  `.cargo/bin`).

```sh
android/build.sh                  # servers + host + package -> build/android/PlayRO-dev-android.apk
adb install -r build/android/PlayRO-dev-android.apk
android/push-game.sh [-s SERIAL]  # copies data/client into the app's Android/data/<package>/files/game over adb
```

Or extract the game-data zip in the phone's `Download` folder (it makes `Download/PlayRO`); the app asks for All
files access when it finds them there. The APK is signed with a local keystore made on first use
(`~/Library/Android/playro-keystore/playro.jks`, its password beside it; `PLAYRO_ANDROID_KEYSTORE` points
elsewhere). Keep it: an update installs over an earlier APK only with the same key. `PLAYRO_BUILD=<name>` names the
APK and its version.

## Just the server

rAthena builds on its own with CMake, as upstream does (server/README.md). The PlayRO builds add `-DRA_EMBEDDED`
(no process-wide signal handlers, a per-server log file) and build each server as a library; see
`mac/servers/build-servers.sh` for the shortest example:

```sh
cmake -S server -B build/server -DENABLE_SQLITE=ON -DENABLE_WEB_SERVER=OFF -DWITH_PCRE=OFF -DPACKETVER=20250716
make -C build/server -j8 login-server char-server map-server
```

## Tools

`ios/scripts/*.py` are the generators and checks behind PlayRO's server data (warper destinations, era NPCs, item
quests, quest objects, map caches, the client's navigation tables). Each says in its header what it reads and
writes; several read `data/client/data.grf`.

## Where things end up

| Platform | Output | Save |
| --- | --- | --- |
| Mac | `build/mac/PlayRO.app` | `~/Library/Application Support/nostalRE/save/ragnarok.db` |
| iOS | `build/app-device/nostalRE.app` | the app's `Library/Application Support/nostalRE/save/` |
| Windows | `build/windows/PlayRO/`, `PlayRO-windows.zip` | `%APPDATA%\nostalRE\save\` |
| Linux / Deck | `build/linux/PlayRO-x86_64.AppImage` | `~/.local/share/nostalRE/save/` |
| Android | `build/android/PlayRO-<name>-android.apk` | the app's internal storage |

Any save plays on any platform (the same `player` account): Settings › Gameplay › Save data exports and imports it.
