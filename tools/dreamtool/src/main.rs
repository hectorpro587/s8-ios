//! dreamtool: one debug entry point for the Galaxy S8 (dreamlte) iOS port.
//!
//! It wraps the existing Rust CLIs instead of reimplementing them:
//! - `op10tool` (akshaynexus/iOSPlus10) for the USB command server and boot log tooling;
//! - `oneios-tool` (akshaynexus/OneiOS) for panic symbolization and adb staging.
//!
//! The parts neither CLI covers (reading the S8's USB serial console, pulling
//! `/proc/last_kmsg` from TWRP) are done here directly.

use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command as Proc;
use std::time::{Duration, Instant};

const OP10TOOL_INSTALL: &str = "cargo install --git https://github.com/akshaynexus/iOSPlus10 op10tool";
const ONEIOS_TOOL_INSTALL: &str = "cargo install --git https://github.com/akshaynexus/OneiOS oneios-tool";

#[derive(Parser)]
#[command(
    name = "dreamtool",
    version,
    about = "Debug entry point for the Galaxy S8 (dreamlte) iOS port",
    long_about = "Boot log, panic, live USB console, ctl and adb staging for the S8 port, \
                  wrapping op10tool and oneios-tool."
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Capture the boot log (USB console, or /proc/last_kmsg over adb in TWRP)
    BootLog(BootLog),
    /// Fetch the last panic and symbolize it
    Panic(Panic),
    /// Stream or dump the live console
    Log(Log),
    /// Send a command to the USB command server (wraps `op10tool ctl`)
    Ctl(Passthrough),
    /// Stage and check images over adb (wraps `oneios-tool phone`)
    Phone(Passthrough),
}

#[derive(clap::Args)]
struct BootLog {
    /// Read /proc/last_kmsg over adb instead of the USB console
    #[arg(long)]
    adb: bool,
    /// USB serial port (default: first of /dev/ttyACM0, /dev/ttyUSB0 that exists)
    #[arg(long)]
    serial: Option<String>,
    /// Serial baud rate
    #[arg(long, default_value_t = 115200)]
    baud: u32,
    /// Capture for this many seconds (serial mode)
    #[arg(long, default_value_t = 30)]
    secs: u64,
    /// Write the captured log here
    #[arg(long)]
    out: Option<PathBuf>,
    /// Symbolize the captured kernel log with `oneios-tool sym kernel`
    #[arg(long)]
    decode: bool,
}

#[derive(clap::Args)]
struct Panic {
    /// Where to save the panic log
    #[arg(long, default_value = "panic.log")]
    out: PathBuf,
    /// Do not run `oneios-tool sym kernel`
    #[arg(long)]
    no_sym: bool,
}

#[derive(clap::Args)]
struct Log {
    /// Dump `dmesg` over adb (one snapshot) instead of the USB console
    #[arg(long)]
    adb: bool,
    /// USB serial port
    #[arg(long)]
    serial: Option<String>,
    /// Serial baud rate
    #[arg(long, default_value_t = 115200)]
    baud: u32,
    /// Keep reading the serial console until interrupted
    #[arg(long)]
    follow: bool,
    /// Tee the output here
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(clap::Args)]
struct Passthrough {
    /// Arguments passed to the wrapped CLI
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Cmd::BootLog(a) => boot_log(a),
        Cmd::Panic(a) => panic_log(a),
        Cmd::Log(a) => log(a),
        Cmd::Ctl(a) => passthrough("op10tool", &["ctl"], &a.args, OP10TOOL_INSTALL),
        Cmd::Phone(a) => passthrough("oneios-tool", &["phone"], &a.args, ONEIOS_TOOL_INSTALL),
    }
}

fn boot_log(a: BootLog) -> Result<()> {
    let bytes = if a.adb {
        let bytes = last_kernel_log()?;
        if let Some(out) = a.out.as_ref() {
            std::fs::write(out, &bytes).with_context(|| format!("writing {}", out.display()))?;
        } else {
            std::io::stdout().write_all(&bytes)?;
        }
        bytes
    } else {
        let port = a.serial.unwrap_or_else(default_serial_port);
        read_serial(&port, a.baud, Some(a.secs), a.out.as_ref())?
    };
    if a.decode {
        decode(&bytes, a.out.as_ref())?;
    }
    Ok(())
}

fn panic_log(a: Panic) -> Result<()> {
    let bytes = last_kernel_log().context("fetching the last kernel log over adb (TWRP)")?;
    std::fs::write(&a.out, &bytes).with_context(|| format!("writing {}", a.out.display()))?;
    eprintln!("saved {} bytes to {}", bytes.len(), a.out.display());
    if !a.no_sym {
        passthrough(
            "oneios-tool",
            &["sym", "kernel"],
            &[a.out.display().to_string()],
            ONEIOS_TOOL_INSTALL,
        )?;
    }
    Ok(())
}

fn log(a: Log) -> Result<()> {
    if a.adb {
        let bytes = adb_shell(&["dmesg"])?;
        std::io::stdout().write_all(&bytes)?;
        if let Some(out) = a.out.as_ref() {
            std::fs::write(out, &bytes).with_context(|| format!("writing {}", out.display()))?;
        }
        if a.follow {
            eprintln!("note: --follow needs the USB serial console; adb gave one dmesg snapshot");
        }
        return Ok(());
    }
    let port = a.serial.unwrap_or_else(default_serial_port);
    let secs = if a.follow { None } else { Some(5) };
    read_serial(&port, a.baud, secs, a.out.as_ref())?;
    Ok(())
}

/// Read the USB serial console (the S8's `usb>` console) for `secs` (None: until EOF/Ctrl-C).
fn read_serial(port_name: &str, baud: u32, secs: Option<u64>, out: Option<&PathBuf>) -> Result<Vec<u8>> {
    let mut port = serialport::new(port_name, baud)
        .timeout(Duration::from_millis(250))
        .open()
        .map_err(|e| anyhow!("opening {port_name} at {baud} baud: {e} (is the USB console connected?)"))?;
    let mut file = out.map(File::create).transpose()?;
    let mut captured = Vec::new();
    let mut stdout = std::io::stdout();
    let start = Instant::now();
    let mut buf = [0u8; 4096];
    loop {
        if let Some(s) = secs {
            if start.elapsed() >= Duration::from_secs(s) {
                break;
            }
        }
        match port.read(&mut buf) {
            Ok(0) => {}
            Ok(n) => {
                stdout.write_all(&buf[..n])?;
                stdout.flush()?;
                if let Some(f) = file.as_mut() {
                    f.write_all(&buf[..n])?;
                }
                captured.extend_from_slice(&buf[..n]);
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) => {}
            Err(e) => return Err(e).context("reading the serial port"),
        }
    }
    Ok(captured)
}

/// The kernel log kept by the last boot: /proc/last_kmsg, else pstore.
fn last_kernel_log() -> Result<Vec<u8>> {
    let mut last: Option<anyhow::Error> = None;
    for path in ["/proc/last_kmsg", "/sys/fs/pstore/console-ramoops"] {
        match adb_cat(path) {
            Ok(b) if !b.is_empty() => return Ok(b),
            Ok(_) => {}
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("no kernel log found over adb (is the phone in TWRP?)")))
}

fn adb_cat(path: &str) -> Result<Vec<u8>> {
    adb_shell(&["cat", path])
}

fn adb_shell(args: &[&str]) -> Result<Vec<u8>> {
    let out = Proc::new("adb")
        .arg("shell")
        .args(args)
        .output()
        .context("running adb (is it installed and the phone connected?)")?;
    if !out.status.success() {
        bail!(
            "adb shell {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.stdout)
}

/// Run an installed CLI with fixed leading arguments and the user's arguments.
fn passthrough(program: &str, prefix: &[&str], args: &[String], install: &str) -> Result<()> {
    let status = Proc::new(program)
        .args(prefix)
        .args(args)
        .status()
        .with_context(|| format!("running {program}: install it with `{install}`"))?;
    if !status.success() {
        bail!("{program} exited with {status}");
    }
    Ok(())
}

/// Symbolize a captured kernel log, writing it to `out` (or boot.log) first.
fn decode(bytes: &[u8], out: Option<&PathBuf>) -> Result<()> {
    let path = out
        .cloned()
        .unwrap_or_else(|| PathBuf::from("boot.log"));
    std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
    passthrough(
        "oneios-tool",
        &["sym", "kernel"],
        &[path.display().to_string()],
        ONEIOS_TOOL_INSTALL,
    )
}

fn default_serial_port() -> String {
    for p in ["/dev/ttyACM0", "/dev/ttyUSB0"] {
        if std::path::Path::new(p).exists() {
            return p.to_string();
        }
    }
    "/dev/ttyACM0".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn serial_default_is_a_path() {
        assert!(default_serial_port().starts_with("/dev/tty"));
    }
}
