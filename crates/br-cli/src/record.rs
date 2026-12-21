//! `br record`. Only `--dry` exists until encoding lands: it captures, measures
//! the frame cadence and the capture latency, and discards the frames.

use std::process::ExitCode;

use clap::Args;

#[derive(Debug, Args)]
pub(crate) struct RecordArgs {
    /// Capture and measure without writing anything to disk.
    #[arg(long)]
    dry: bool,
    /// Display to capture: its number in `br probe`, its id, or its name.
    /// Defaults to the primary display.
    #[arg(long, conflicts_with = "window")]
    display: Option<String>,
    /// Window to capture, by the id shown in `br probe` (e.g. 0x1a2b3c).
    #[arg(long)]
    window: Option<String>,
    /// Length of the capture, in seconds.
    #[arg(long, default_value_t = 10.0)]
    duration: f64,
    /// Frame rate to guarantee while content moves. Capture runs at the
    /// nearest whole number of display refreshes at or above it.
    #[arg(long, default_value_t = 60)]
    fps: u32,
    /// Capture every display refresh instead (overrides --fps).
    #[arg(long)]
    every_vsync: bool,
    /// Print the final report as JSON.
    #[arg(long)]
    json: bool,
}

pub(crate) fn run(args: &RecordArgs) -> ExitCode {
    if !args.dry {
        eprintln!("br: recording to disk is not implemented yet; use --dry to measure capture");
        return ExitCode::from(2);
    }
    if !(args.duration.is_finite() && args.duration > 0.0 && args.duration <= 86_400.0) {
        eprintln!("br: --duration must be between 0 and 86400 seconds");
        return ExitCode::from(2);
    }
    imp::run_dry(args)
}

#[cfg(not(windows))]
mod imp {
    use super::{ExitCode, RecordArgs};

    pub(super) fn run_dry(_: &RecordArgs) -> ExitCode {
        eprintln!("br: screen capture is not supported on this OS yet [unsupported]");
        ExitCode::FAILURE
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::BTreeSet;
    use std::time::{Duration, Instant};

    use br_capture::wgc::{AdapterSelection, CaptureInfo, D3D11Device, WgcCapture};
    use br_capture::{
        CadenceAnalyzer, CadenceReport, CaptureError, CaptureOptions, CaptureStats, CaptureTarget, EndReason,
        frame_interval,
    };
    use br_core::{DisplayId, PhysicalSize, WindowId};
    use br_platform::{DisplayInfo, list_displays, list_windows};
    use serde::Serialize;
    use std::sync::mpsc::RecvTimeoutError;

    use super::{ExitCode, RecordArgs};

    #[derive(Debug, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct DryRunReport {
        info: CaptureInfo,
        stats: CaptureStats,
        cadence: CadenceReport,
        content_sizes: Vec<PhysicalSize>,
        end_reason: Option<EndReason>,
    }

    pub(super) fn run_dry(args: &RecordArgs) -> ExitCode {
        if let Err(e) = br_platform::ensure_dpi_awareness() {
            eprintln!("br: {e}");
        }
        match capture(args) {
            Ok(report) => {
                if args.json {
                    match serde_json::to_string_pretty(&report) {
                        Ok(s) => println!("{s}"),
                        Err(e) => eprintln!("br: could not serialize the report: {e}"),
                    }
                } else {
                    print_summary(&report);
                }
                if report.end_reason == Some(EndReason::SourceLost) {
                    let e = CaptureError::SourceLost;
                    eprintln!("br: {e} [{}]", e.code());
                    return ExitCode::FAILURE;
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("br: {e} [{}]", e.code());
                ExitCode::FAILURE
            }
        }
    }

    fn capture(args: &RecordArgs) -> Result<DryRunReport, CaptureError> {
        let displays = list_displays()?;
        let (target, display) = resolve_target(args, &displays)?;
        let selection = display.map_or(AdapterSelection::Default, |d| {
            AdapterSelection::ForDisplay(d.id.clone())
        });
        let device = D3D11Device::create(&selection).or_else(|_| D3D11Device::create(&AdapterSelection::Default))?;

        let refresh_hz = display.and_then(|d| d.refresh_hz);
        let target_fps = (!args.every_vsync).then_some(args.fps);
        let options = CaptureOptions {
            target,
            frame_interval: frame_interval(refresh_hz, target_fps),
        };
        let capture = WgcCapture::start(device, &options)?;
        // Without pacing control the OS default applies: assume every vsync,
        // and let long intervals show up in the report.
        let nominal = if capture.info().frame_interval_applied {
            options.frame_interval
        } else {
            frame_interval(refresh_hz, None)
        };
        if !args.json {
            print_header(capture.info(), refresh_hz, nominal);
        }

        let mut cadence = CadenceAnalyzer::new(nominal);
        let mut sizes = BTreeSet::new();
        let start = Instant::now();
        let deadline = start + Duration::from_secs_f64(args.duration);
        let mut tick = Tick::new(start);
        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let wait = deadline.min(tick.next).saturating_duration_since(now);
            match capture.frames().recv_timeout(wait) {
                Ok(frame) => {
                    cadence.record(frame.timing);
                    tick.frames += 1;
                    sizes.insert((frame.content_size.width, frame.content_size.height));
                    // Dropping the frame returns its buffer: this is the whole "consumer".
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if Instant::now() >= tick.next && !args.json {
                tick.print(&capture.stats(), start);
            }
        }

        Ok(DryRunReport {
            info: capture.info().clone(),
            end_reason: capture.end_reason(),
            stats: capture.stop(),
            cadence: cadence.report(),
            content_sizes: sizes.into_iter().map(|(w, h)| PhysicalSize::new(w, h)).collect(),
        })
    }

    /// The capture target and the display it is shown on (for refresh rate and adapter).
    fn resolve_target<'a>(
        args: &RecordArgs,
        displays: &'a [DisplayInfo],
    ) -> Result<(CaptureTarget, Option<&'a DisplayInfo>), CaptureError> {
        if let Some(raw) = &args.window {
            let id = parse_window_id(raw)
                .ok_or_else(|| CaptureError::TargetNotFound(format!("invalid window id {raw:?}")))?;
            let window = list_windows()?.into_iter().find(|w| w.id == id);
            let display = window
                .and_then(|w| w.display)
                .and_then(|d| displays.iter().find(|x| x.id == d));
            return Ok((CaptureTarget::Window(id), display));
        }
        let display = match &args.display {
            None => displays.iter().find(|d| d.is_primary),
            Some(raw) => match raw.parse::<usize>() {
                Ok(n) => n.checked_sub(1).and_then(|i| displays.get(i)),
                Err(_) => displays
                    .iter()
                    .find(|d| d.id == DisplayId::new(raw.as_str()) || d.name.eq_ignore_ascii_case(raw)),
            },
        };
        let display = display.ok_or_else(|| {
            CaptureError::TargetNotFound(format!("display {}", args.display.as_deref().unwrap_or("primary")))
        })?;
        Ok((CaptureTarget::Display(display.id.clone()), Some(display)))
    }

    fn parse_window_id(raw: &str) -> Option<WindowId> {
        let raw = raw.trim();
        let value = match raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
            Some(hex) => u64::from_str_radix(hex, 16).ok()?,
            None => raw.parse().ok()?,
        };
        Some(WindowId::from_raw(value))
    }

    /// Once-per-second progress line.
    struct Tick {
        next: Instant,
        frames: u64,
        last_dropped: u64,
    }

    impl Tick {
        fn new(start: Instant) -> Self {
            Self {
                next: start + Duration::from_secs(1),
                frames: 0,
                last_dropped: 0,
            }
        }

        fn print(&mut self, stats: &CaptureStats, start: Instant) {
            let dropped = stats.dropped_backpressure - self.last_dropped;
            println!(
                "  {:>4.0} s  {:>5} frames  {:>4} dropped  {} x {}",
                (Instant::now() - start).as_secs_f64(),
                self.frames,
                dropped,
                stats.last_content_size.width,
                stats.last_content_size.height,
            );
            self.last_dropped = stats.dropped_backpressure;
            self.frames = 0;
            self.next += Duration::from_secs(1);
        }
    }

    fn print_header(info: &CaptureInfo, refresh_hz: Option<f64>, nominal: Duration) {
        let a = &info.adapter;
        println!(
            "Source     {} ({} x {})",
            info.source_name, info.initial_size.width, info.initial_size.height
        );
        println!(
            "Adapter    {}  LUID {}  video support: {}",
            a.name,
            a.luid,
            if a.video_support { "yes" } else { "no" }
        );
        println!(
            "Cursor     {}   Border {:?}",
            if info.cursor_excluded {
                "excluded"
            } else {
                "INCLUDED (Windows too old)"
            },
            info.border,
        );
        let refresh = refresh_hz.map_or_else(|| "unknown refresh".to_owned(), |hz| format!("{hz:.2} Hz display"));
        if info.frame_interval_applied {
            println!(
                "Pacing     one frame every {:.2} ms at most ({:.1} fps, {refresh})",
                info.frame_interval_ms,
                1e3 / info.frame_interval_ms
            );
        } else {
            println!(
                "Pacing     NOT APPLIED (needs Windows 11 24H2): OS default, expecting {:.2} ms ({refresh})",
                nominal.as_secs_f64() * 1e3
            );
        }
        println!();
    }

    fn print_summary(r: &DryRunReport) {
        let c = &r.cadence;
        let s = &r.stats;
        println!();
        println!(
            "Delivered        {} frames over {:.2} s ({:.1} fps average)",
            c.frames,
            c.span_ms / 1e3,
            c.average_fps
        );
        if let Some(i) = c.interval_ms {
            println!(
                "Intervals        p50 {:.2}  p95 {:.2}  p99 {:.2}  max {:.2} ms",
                i.p50, i.p95, i.p99, i.max
            );
        }
        println!(
            "Idle gaps        {:>4}  static content, not a problem ({:.0} ms in total, longest {:.0} ms)",
            c.idle_gaps.count, c.idle_gaps.total_ms, c.idle_gaps.longest_ms
        );
        println!(
            "Pipeline stalls  {:>4}  frames held up ({:.0} ms lost, longest {:.0} ms)",
            c.stalls.count, c.stalls.total_ms, c.stalls.longest_ms
        );
        println!(
            "  late frames    {:>4}  (arrived more than {:.1} ms after composition)",
            c.late_frames, c.late_threshold_ms
        );
        println!(
            "  dropped        {:>4}  (consumer behind, frame returned to the pool)",
            s.dropped_backpressure
        );
        println!(
            "  starvations    {:>4}  (every pool buffer held at once)",
            s.pool_starvations
        );
        if let Some(l) = c.latency_ms {
            println!(
                "Latency          min {:.3}  p50 {:.3}  p99 {:.3}  max {:.3} ms   (arrival - pts)",
                l.min, l.p50, l.p99, l.max
            );
        }
        let clocks_ok = c.clock_mismatches == 0 && c.out_of_order == 0;
        println!(
            "Clock check      {}  ({} mismatches, {} out-of-order pts; {} frames arrived ahead of their vsync pts, expected)",
            if clocks_ok {
                "OK, capture timestamps share our clock"
            } else {
                "MISMATCH"
            },
            c.clock_mismatches,
            c.out_of_order,
            c.ahead_of_pts
        );
        let sizes: Vec<String> = r
            .content_sizes
            .iter()
            .map(|z| format!("{} x {}", z.width, z.height))
            .collect();
        println!("Resizes          {:>4}  sizes seen: {}", s.resizes, sizes.join(", "));
        if s.callback_errors > 0 {
            println!("Callback errors  {:>4}  (see log)", s.callback_errors);
        }
    }
}
