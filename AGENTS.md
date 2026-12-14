# S8-iOS (`dreamlte` / SM-G950F)

iOS port for the Samsung Galaxy S8 (Exynos 8895, `SM-G950F`, `dreamlte`, Mali-G71 MP20), based on `Scion-Project/scion-kernel` (`main`) and referencing `Scion-Project/scion-starlte` and `danstronics/ios-s9plus-exynos`.

## iOSOnAnd tracker

This port's per-phone status is on the iOSOnAnd tracker (https://hackios.appaiproxy.com/device/s8), repo `hectorpro587/s8-ios`, phone `s8`.
Follow the `iosonand-tracker` skill (`.claude/skills/iosonand-tracker/SKILL.md`; latest at https://hackios.appaiproxy.com/SKILL.md):
- keep `cli.mjs` outside the repo (`~/.local/share/iosonand/cli.mjs`) and read/verify its sha256 before running;
- ask the user once how tracker updates and release posts should go (`auto`, `ask`, `off` in `~/.config/iosonand/agent-prefs.json`) and update after a phone boot or release as they chose;
- always ask and show the file and caption before uploading any image or video (`--photo`, `media-upload`, `update` with files), even when updates are set to `auto`;
- never include personal data, vendor files or keys, and only claim what a log, capture or pushed doc shows.

## Languages and crates

Do not rewrite logic that already exists in popular Rust libraries or in crates from reference repos (`akshaynexus/OneiOS`, `akshaynexus/iOSPlus10`).
- Import existing crates via Cargo first (`oneios-image`, `oneios-imagebuild`, `oneios-tweaks`, `oneios-ios`, `oneios-sym`, `oneios-ksym`, `oneios-log`, `oneios-ioslog`, `oneios-a64`, `oneios-prelink`, `oneios-kernel`, `oneios-phone`, `onebridges`, etc. from `https://github.com/akshaynexus/OneiOS`), and use popular crates.io libraries for standard formats (`uefi`, `android-sparse`, `lzfse_rust`, `lzma-rs`, `flate2`, `zip`, `plist`, `object`, `goblin`, `clap`, etc.).
- Install and call existing Rust CLIs via Cargo (`op10tool` from `akshaynexus/iOSPlus10`, `oneios-tool` from `akshaynexus/OneiOS`) instead of reimplementing them.
- Only write new code in **Rust** when nothing above covers it (boot tools, loaders, UEFI apps, host/flashing tools, daemons, driver logic behind a thin C/C++ shim).
- Use **C or C++** only where Rust cannot go: XNU itself, IOKit C++ interfaces, patches to existing C/C++ code, and vendor ABIs.
- No Python in anything that ships or runs on the device; Python is only for small dev scripts.
