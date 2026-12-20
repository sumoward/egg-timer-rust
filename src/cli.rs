//! Shared entry point for the egg-timer and egg-exactly binaries.

use crate::{format_mm_ss, EggTimer, Preset, TimerStatus, ICE_BATH_DURATION};
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const HELP: &str = "Egg, exactly. — terminal egg timer

Usage:
  egg-timer [OPTIONS] <soft|medium|hard>
  egg-timer [OPTIONS] start <soft|medium|hard>
  egg-timer presets

Options:
  --plain       Print one line per second change; disable interactive controls
  --no-bell     Disable the terminal bell
  -h, --help    Show help
  -V, --version Show version

In a terminal, type p (pause/resume), r (restart), c (start ice bath),
or q (quit), then press Enter. Press Enter on an empty line to acknowledge.
egg-exactly is an alias for egg-timer.
";
const CONTROLS: &str = "Type p (pause/resume), r (restart), c (ice bath), or q (quit), then Enter.";
const REFRESH_INTERVAL: Duration = Duration::from_millis(100);
const BELL_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Debug, Eq, PartialEq)]
enum Command {
    Help,
    Version,
    Presets,
    Start(Preset),
}

#[derive(Debug, Eq, PartialEq)]
struct Options {
    command: Command,
    plain: bool,
    no_bell: bool,
}

fn parse_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<Options, String> {
    let mut plain = false;
    let mut no_bell = false;
    let mut request = None;
    let mut operands = Vec::new();
    for arg in args {
        match arg {
            "--plain" => plain = true,
            "--no-bell" => no_bell = true,
            "-h" | "--help" => request = Some(Command::Help),
            "-V" | "--version" => request = Some(Command::Version),
            option if option.starts_with('-') => return Err(format!("unknown option '{option}'")),
            operand => operands.push(operand),
        }
    }
    let command = if let Some(request) = request {
        request
    } else {
        match operands.as_slice() {
            [] => Command::Help,
            ["presets"] => Command::Presets,
            ["start"] => return Err("start requires a preset: soft, medium, or hard".into()),
            ["start", preset] | [preset] => {
                Command::Start(preset.parse().map_err(|err| format!("'{preset}': {err}"))?)
            }
            _ => return Err("expected one command or preset".into()),
        }
    };
    Ok(Options {
        command,
        plain,
        no_bell,
    })
}

/// Runs the CLI with the process's arguments and standard streams.
///
/// Returns exit code 2 for invalid arguments or 1 for a runtime error.
pub fn run() -> ExitCode {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| "arguments must be valid Unicode".to_owned())
        })
        .collect::<Result<Vec<_>, _>>();
    let options = match args.and_then(|args| parse_args(args.iter().map(String::as_str))) {
        Ok(options) => options,
        Err(err) => {
            eprintln!("egg-timer: {err}\nTry 'egg-timer --help' for usage.");
            return ExitCode::from(2);
        }
    };
    match execute(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("egg-timer: {err}");
            ExitCode::FAILURE
        }
    }
}

fn execute(options: Options) -> io::Result<()> {
    let stdout = io::stdout();
    let interactive = !options.plain && stdout.is_terminal() && io::stdin().is_terminal();
    let mut out = stdout.lock();
    match options.command {
        Command::Help => write!(out, "{HELP}"),
        Command::Version => writeln!(out, "egg-timer {}", env!("CARGO_PKG_VERSION")),
        Command::Presets => {
            for preset in Preset::ALL {
                writeln!(
                    out,
                    "{:<6} {} ({} s)",
                    preset.as_str(),
                    format_mm_ss(preset.duration()),
                    preset.duration().as_secs()
                )?;
            }
            writeln!(
                out,
                "Ice bath {} ({} s), started separately after cooking",
                format_mm_ss(ICE_BATH_DURATION),
                ICE_BATH_DURATION.as_secs()
            )
        }
        Command::Start(preset) => countdown(preset, interactive, options.no_bell, &mut out),
    }?;
    out.flush()
}

fn read_commands() -> io::Result<mpsc::Receiver<io::Result<String>>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("egg-timer-input".into())
        .spawn(move || {
            for line in io::stdin().lock().lines() {
                let failed = line.is_err();
                if sender.send(line).is_err() || failed {
                    break;
                }
            }
        })?;
    Ok(receiver)
}

fn countdown(
    preset: Preset,
    interactive: bool,
    no_bell: bool,
    out: &mut impl Write,
) -> io::Result<()> {
    let commands = if interactive {
        writeln!(out, "{CONTROLS}")?;
        Some(read_commands()?)
    } else {
        None
    };
    let clock = Instant::now();
    let mut timer = EggTimer::new();
    timer
        .start(preset, Duration::ZERO)
        .map_err(io::Error::other)?;
    let mut last_line = String::new();
    let mut last_bell = None;
    loop {
        let now = clock.elapsed();
        let status = timer.tick(now);
        let line = status_line(&timer, preset, now, interactive);
        if line != last_line {
            if interactive {
                write!(out, "\r\x1b[2K{line}")?;
            } else {
                writeln!(out, "{line}")?;
            }
            last_line = line;
        }
        if bell_due(!no_bell && timer.is_alerting(), now, &mut last_bell) {
            write!(out, "\x07")?;
        }
        out.flush()?;

        if let Some(commands) = &commands {
            match commands.recv_timeout(REFRESH_INTERVAL) {
                Ok(line) => {
                    if !apply_control(&line?, &mut timer, preset, clock.elapsed())? {
                        break;
                    }
                    last_line.clear();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            if status == TimerStatus::CookDone {
                break;
            }
            thread::sleep(REFRESH_INTERVAL);
        }
    }
    if interactive {
        writeln!(out)?;
    }
    Ok(())
}

fn apply_control(
    line: &str,
    timer: &mut EggTimer,
    preset: Preset,
    now: Duration,
) -> io::Result<bool> {
    let status = timer.tick(now);
    match line.trim() {
        "p" => match status {
            TimerStatus::Cooking | TimerStatus::Cooling => timer.pause(now),
            TimerStatus::CookPaused | TimerStatus::CoolPaused => timer.resume(now),
            _ => Ok(()),
        },
        "r" => {
            timer.reset();
            timer.start(preset, now)
        }
        "c" if status == TimerStatus::CookDone => timer.start_ice_bath(now),
        "" => {
            if timer.acknowledge() && status == TimerStatus::CoolDone {
                return Ok(false);
            }
            Ok(())
        }
        "q" => return Ok(false),
        _ => Ok(()),
    }
    .map_err(io::Error::other)?;
    Ok(true)
}

fn bell_due(alerting: bool, now: Duration, last_bell: &mut Option<Duration>) -> bool {
    if !alerting {
        *last_bell = None;
        return false;
    }
    if last_bell.map_or(true, |last| now.saturating_sub(last) >= BELL_INTERVAL) {
        *last_bell = Some(now);
        return true;
    }
    false
}

fn status_line(timer: &EggTimer, preset: Preset, now: Duration, interactive: bool) -> String {
    let remaining = format_mm_ss(timer.remaining(now));
    match timer.status() {
        TimerStatus::Idle => "Ready.".into(),
        TimerStatus::Cooking => format!("Cooking {preset} eggs: {remaining}"),
        TimerStatus::CookPaused => format!("Cooking paused: {remaining}"),
        TimerStatus::Cooling => format!("Ice bath: {remaining}"),
        TimerStatus::CoolPaused => format!("Ice bath paused: {remaining}"),
        TimerStatus::CookDone if interactive && timer.is_alerting() => {
            "Cooking done! Enter silences the alarm; c + Enter starts cooling.".into()
        }
        TimerStatus::CookDone if interactive => {
            "Cooking done! Move eggs to ice water, then type c + Enter.".into()
        }
        TimerStatus::CookDone => "Cooking done! Transfer eggs to ice water for 2 minutes.".into(),
        TimerStatus::CoolDone => "Ice bath done! Press Enter to acknowledge.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shorthand_and_explicit_start_with_flags() {
        assert_eq!(
            parse_args(["soft"]),
            Ok(Options {
                command: Command::Start(Preset::Soft),
                plain: false,
                no_bell: false,
            })
        );
        assert_eq!(
            parse_args(["--plain", "start", "hard", "--no-bell"]),
            Ok(Options {
                command: Command::Start(Preset::Hard),
                plain: true,
                no_bell: true,
            })
        );
    }

    #[test]
    fn parses_information_commands_and_defaults_to_help() {
        for (args, expected) in [
            (&[][..], Command::Help),
            (&["-h"][..], Command::Help),
            (&["--version"][..], Command::Version),
            (&["presets"][..], Command::Presets),
        ] {
            assert_eq!(parse_args(args.iter().copied()).unwrap().command, expected);
        }
    }

    #[test]
    fn rejects_bad_presets_options_and_extra_operands() {
        assert!(parse_args(["start"]).is_err());
        assert!(parse_args(["start", "raw"]).is_err());
        assert!(parse_args(["soft", "--silent"]).is_err());
        assert!(parse_args(["presets", "hard"]).is_err());
    }

    #[test]
    fn line_controls_keep_the_alert_until_acknowledged_or_cooling_begins() {
        let mut timer = EggTimer::new();
        let preset = Preset::Soft;
        let now = Duration::ZERO;
        timer.start(preset, now).unwrap();
        assert!(apply_control("c\r\n", &mut timer, preset, now).unwrap());
        assert_eq!(timer.status(), TimerStatus::Cooking);
        apply_control("p\n", &mut timer, preset, now).unwrap();
        assert_eq!(timer.status(), TimerStatus::CookPaused);
        apply_control("p\n", &mut timer, preset, now).unwrap();
        let done = preset.duration();
        apply_control("unknown\n", &mut timer, preset, done).unwrap();
        assert!(timer.is_alerting());
        apply_control("\r\n", &mut timer, preset, done).unwrap();
        assert!(!timer.is_alerting());
        apply_control("c\r\n", &mut timer, preset, done).unwrap();
        assert_eq!(timer.status(), TimerStatus::Cooling);
        assert!(!apply_control("\n", &mut timer, preset, done + ICE_BATH_DURATION).unwrap());
        let cooled = done + ICE_BATH_DURATION;
        apply_control("r\n", &mut timer, preset, cooled).unwrap();
        assert_eq!(timer.remaining(cooled), preset.duration());
        assert!(!apply_control("q\n", &mut timer, preset, cooled).unwrap());
    }

    #[test]
    fn bell_repeats_every_two_seconds_only_while_alerting() {
        let mut last_bell = None;
        assert!(!bell_due(false, Duration::ZERO, &mut last_bell));
        assert!(bell_due(true, Duration::ZERO, &mut last_bell));
        assert!(!bell_due(true, Duration::from_secs(1), &mut last_bell));
        assert!(bell_due(true, Duration::from_secs(2), &mut last_bell));
        assert!(!bell_due(false, Duration::from_secs(3), &mut last_bell));
        assert!(bell_due(true, Duration::from_secs(3), &mut last_bell));
    }
}
