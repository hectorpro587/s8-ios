# Kernel debug channel for the S8 port

Source: [`akshaynexus/iOSPlus10`](https://github.com/akshaynexus/iOSPlus10) at
`146e889430bab755329dde7104cc0fa002f44bfb`, MIT (Copyright (c) 2026 iOSPlus10 contributors).
The files in `incoming/` are copied verbatim as references; they are **not yet applied** to this
port's XNU tree. Nothing here is claimed to work on dreamlte.

## What each file does

| File | What it gives us |
|---|---|
| `0367-negroni-bootlog.patch` | Keeps the console of the last 8 boots on the phone's own userdata (a 36 MiB area at the end of the partition, slot per boot, 4 MiB ring each, flush thread, panic write). `negronilog=0` turns it off. This is the "a boot that hangs or loses USB is still readable" channel. |
| `0360-negroni-panic-usb.patch` | Keeps the USB link alive after a panic: the panic log goes to the live console, the ctl server still answers `ping`, `log`, `reboot`, `bootloader`, `recovery`, `poweroff`, and `negronipanic=N` resets after N seconds. |
| `README-bootlog.md`, `README-panic.md`, `README-usb.md` | The design, the area layout, the review conditions and the dependencies of the two patches. |
| `usblog.sh` | Host side: captures the kernel console streamed to UDP 5140 over the USB Ethernet gadget. |
| `usb-network.md` | Host side: the USB network setup that carries that stream (and ctl on UDP 5141). |

## Why they do not apply as they are

Both patches say "NEGRONI machine config only", and their numbers are from another patch series
(they sit after 0353/0366 there, on top of 0047/0069/0121 and 0210-0214/0234/0244/0282). This port's
XNU is the fork pinned in `profiles/*.conf` (`fork_commit`), with dreamlte drivers layered from
`drivers/` and `xnu/apply.sh`. The Exynos 8895 USB controller (DWC3), UFS layout and platform
expert are different, so the patches must be rebased, not applied blindly.

## Plan for the first image

1. Rebase 0360's panic-mode USB service onto the dreamlte DWC3 console (`drivers/core/hakios.dwc3.c`
   here), keeping the USB link alive after a panic and exposing the existing `usb>` command set.
2. Rebase 0367's persisted console ring onto the Exynos 8895 UFS driver, with the boot-log area at
   the end of USERDATA (the partition this port already uses for `/private/var`), bounds-checked
   against the HFS+ volume end exactly like the original.
3. Keep the port's existing TWRP warm reset and `/proc/last_kmsg` path as fallbacks.
4. Use `tools/dreamtool` to read it all: `dreamtool boot-log --adb` (TWRP `/proc/last_kmsg`),
   `dreamtool log --follow --serial /dev/ttyACM0` (live USB console), `dreamtool panic`
   (`oneios-tool sym kernel`).

Only after a dreamlte boot shows a log from the phone do these patches count as wired in; until
then the tracker stays `in-progress`/`unknown` for that work.
