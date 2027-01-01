//! Metric widgets (§21.14; C32, D49): `@hist` rings behind a docked sparkline pane — cpu, mem and
//! disk io — sampled at 1 Hz only while a widget is open (NFR27), with the three views (`hist`,
//! `gauge`, `list`), the `sampling…` first second, and the sampler cost measured in µs.

use crate::glyphs::{GlyphProfile, fold_ascii};
use crate::hist::HistRing;

/// The three metric families of this order (§21.14 "3 metric widgets").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    Cpu,
    Mem,
    DiskIo,
}

impl MetricKind {
    /// Parse a widget name (`cpu`, `mem`, `disk` / `disk io`).
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "cpu" => Some(MetricKind::Cpu),
            "mem" | "memory" => Some(MetricKind::Mem),
            "disk" | "diskio" | "disk_io" | "disk io" => Some(MetricKind::DiskIo),
            _ => None,
        }
    }

    /// The widget's title (`cpu`, `mem`, `disk io`).
    pub fn title(self) -> &'static str {
        match self {
            MetricKind::Cpu => "cpu",
            MetricKind::Mem => "mem",
            MetricKind::DiskIo => "disk io",
        }
    }

    /// The source cell the series backs (`sys.cpu`, `sys.mem`, `sys.disk`).
    pub fn source(self) -> &'static str {
        match self {
            MetricKind::Cpu => "sys.cpu",
            MetricKind::Mem => "sys.mem",
            MetricKind::DiskIo => "sys.disk",
        }
    }
}

/// The three views, one key (`Space` cycles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricView {
    /// A braille sparkline-area (the default).
    Hist,
    /// The current value, its peak and a hairline fill bar.
    Gauge,
    /// One row per core / per series (the activity-monitor view).
    List,
}

impl MetricView {
    /// The next view on `Space`.
    pub fn next(self) -> Self {
        match self {
            MetricView::Hist => MetricView::Gauge,
            MetricView::Gauge => MetricView::List,
            MetricView::List => MetricView::Hist,
        }
    }

    /// The view name.
    pub fn name(self) -> &'static str {
        match self {
            MetricView::Hist => "hist",
            MetricView::Gauge => "gauge",
            MetricView::List => "list",
        }
    }
}

/// One sample the sampler produced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    /// Per-core CPU percents (total = mean) and the global value.
    pub cpu_total: Option<f32>,
    pub cpu_cores: Vec<f32>,
    /// Memory used and total bytes.
    pub mem_used: Option<u64>,
    pub mem_total: Option<u64>,
    /// Disk read and written bytes since the last sample.
    pub disk_read: Option<u64>,
    pub disk_written: Option<u64>,
}

/// Which series the open widgets need: a sampler does only the work asked for, so a cpu widget
/// never pays for the disk io counters (NFR27).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Want {
    pub cpu: bool,
    pub mem: bool,
    pub disk: bool,
}

impl Want {
    /// The series needed for `kind`.
    pub fn for_kind(kind: MetricKind) -> Self {
        match kind {
            MetricKind::Cpu => Want {
                cpu: true,
                mem: false,
                disk: false,
            },
            MetricKind::Mem => Want {
                cpu: true,
                mem: true,
                disk: false,
            },
            MetricKind::DiskIo => Want {
                cpu: false,
                mem: false,
                disk: true,
            },
        }
    }

    /// The union of two wants.
    pub fn union(self, other: Want) -> Want {
        Want {
            cpu: self.cpu || other.cpu,
            mem: self.mem || other.mem,
            disk: self.disk || other.disk,
        }
    }
}

/// A source of metric samples. The production sampler is [`SysSampler`]; tests use a scripted
/// one.
pub trait Sampler {
    /// Take one sample for the requested series (the cost the 1 Hz budget pays).
    fn sample(&mut self, want: Want) -> Sample;
    /// The sampler's name for records.
    fn name(&self) -> &'static str;
}

/// A metric widget docked in the workspace: the ring for its series, per-core rings for the
/// list view, the view, and `sampling…` state.
#[derive(Debug, Clone)]
pub struct MetricWidget {
    pub kind: MetricKind,
    pub view: MetricView,
    /// The main ring (percent; for disk io the read+write throughput percent of the observed peak).
    pub ring: HistRing,
    /// Per-core rings (cpu).
    pub cores: Vec<HistRing>,
    /// Memory used/total GB text (mem).
    pub detail: String,
    /// The read and write rings (disk io).
    pub read_ring: HistRing,
    pub write_ring: HistRing,
    /// Pinned into the layout file.
    pub pinned: bool,
    /// Sample count taken while this widget was open.
    pub samples: u64,
    /// The time (ms) of this widget's last sample.
    pub last_sample_ms: Option<u64>,
    /// The sampling interval of this widget's series (ms). cpu and mem are the 1 Hz class; disk
    /// io is sampled every 5 s because the platform IO counters cost ~5–12 ms per refresh
    /// through `sysinfo` on macOS (measured), which at 1 Hz would be ~0.5–1.2% of a core.
    pub interval_ms: u64,
}

impl MetricWidget {
    /// A widget for `kind` with the default rings.
    pub fn new(kind: MetricKind) -> Self {
        Self {
            kind,
            view: MetricView::Hist,
            ring: HistRing::default_ring(),
            cores: Vec::new(),
            detail: String::new(),
            read_ring: HistRing::default_ring().with_ceiling(100),
            write_ring: HistRing::default_ring().with_ceiling(100),
            pinned: false,
            samples: 0,
            last_sample_ms: None,
            interval_ms: match kind {
                MetricKind::Cpu | MetricKind::Mem => 1000,
                MetricKind::DiskIo => 5000,
            },
        }
    }

    /// The header: `cpu` and, once a value exists, `▸ 34%`.
    pub fn header(&self) -> String {
        self.header_for(GlyphProfile::Unicode)
    }

    /// The header in a glyph profile (`▸` vs `>`).
    pub fn header_for(&self, profile: GlyphProfile) -> String {
        match self.ring.last() {
            Some(_) if self.ring.has_rate() => {
                format!("{}  {}", self.kind.title(), self.headline(profile))
            }
            _ => self.kind.title().to_string(),
        }
    }

    fn headline(&self, profile: GlyphProfile) -> String {
        let cursor = profile.select();
        let ascii = profile == GlyphProfile::Ascii;
        match self.kind {
            MetricKind::Cpu => {
                let value = self.ring.last().unwrap_or(0);
                format!("{cursor} {value}%")
            }
            MetricKind::Mem => {
                if self.detail.is_empty() {
                    format!("{cursor} {}", self.ring.summary_for(ascii))
                } else {
                    format!("{cursor} {}", fold_ascii(&self.detail))
                }
            }
            MetricKind::DiskIo => {
                format!(
                    "r {} w {}",
                    self.read_ring.last().unwrap_or(0),
                    self.write_ring.last().unwrap_or(0)
                )
            }
        }
    }

    /// Apply one sample at `ts_ms`.
    pub fn apply(&mut self, sample: &Sample, ts_ms: u64) {
        self.samples += 1;
        match self.kind {
            MetricKind::Cpu => {
                if let Some(total) = sample.cpu_total {
                    self.ring.push(total, ts_ms);
                    if self.cores.len() < sample.cpu_cores.len() {
                        while self.cores.len() < sample.cpu_cores.len() {
                            self.cores.push(HistRing::default_ring());
                        }
                    }
                    for (index, value) in sample.cpu_cores.iter().enumerate() {
                        if let Some(ring) = self.cores.get_mut(index) {
                            ring.push(*value, ts_ms);
                        }
                    }
                }
            }
            MetricKind::Mem => {
                if let (Some(used), Some(total)) = (sample.mem_used, sample.mem_total)
                    && total > 0
                {
                    let percent = used as f32 / total as f32 * 100.0;
                    self.ring.push(percent, ts_ms);
                    self.detail = format!(
                        "{percent:.0}% · {:.1}/{:.0}G",
                        used as f64 / 1_073_741_824.0,
                        total as f64 / 1_073_741_824.0
                    );
                }
            }
            MetricKind::DiskIo => {
                if let (Some(read), Some(written)) = (sample.disk_read, sample.disk_written) {
                    // normalise to a percent of the observed peak (per-second bytes → MB/s of 100)
                    let read_mb = read as f32 / 1_048_576.0;
                    let write_mb = written as f32 / 1_048_576.0;
                    let scaled = |mb: f32| (mb * 10.0).min(100.0);
                    self.read_ring.push(scaled(read_mb), ts_ms);
                    self.write_ring.push(scaled(write_mb), ts_ms);
                }
            }
        }
    }

    /// The widget's lines for a dock of `width` columns: header handled by the frame, then the
    /// sparkline and the summary (or the list rows / gauge).
    pub fn lines(&self, width: usize, profile: GlyphProfile) -> Vec<String> {
        let inner = width.saturating_sub(2).max(4);
        let ready = match self.kind {
            MetricKind::DiskIo => self.read_ring.has_rate() || self.write_ring.has_rate(),
            MetricKind::Cpu | MetricKind::Mem => {
                self.ring.has_rate() || self.cores.iter().any(|ring| ring.has_rate())
            }
        };
        let ascii = profile == GlyphProfile::Ascii;
        if !ready {
            return vec![if ascii {
                "sampling...".to_string()
            } else {
                "sampling…".to_string()
            }];
        }
        match self.view {
            MetricView::Hist => match self.kind {
                MetricKind::Cpu => {
                    vec![
                        self.ring.sparkline_for(inner, profile),
                        self.ring.summary_for(ascii),
                    ]
                }
                MetricKind::Mem => vec![
                    fold_ascii(&self.detail_or_ring("")),
                    self.ring.sparkline_for(inner, profile),
                ],
                MetricKind::DiskIo => vec![
                    format!(
                        "r {}",
                        self.read_ring
                            .sparkline_for(inner.saturating_sub(2), profile)
                    ),
                    format!(
                        "w {}",
                        self.write_ring
                            .sparkline_for(inner.saturating_sub(2), profile)
                    ),
                ],
            },
            MetricView::Gauge => vec![
                self.ring.gauge(inner, profile),
                self.ring.summary_for(ascii),
            ],
            MetricView::List => {
                if self.kind == MetricKind::Cpu && !self.cores.is_empty() {
                    self.cores
                        .iter()
                        .enumerate()
                        .map(|(index, ring)| {
                            format!(
                                "c{index:<2} {:>3}% {}",
                                ring.last().unwrap_or(0),
                                ring.sparkline_for(inner.saturating_sub(8), profile)
                            )
                        })
                        .collect()
                } else {
                    vec![self.ring.summary_for(ascii)]
                }
            }
        }
    }

    fn detail_or_ring(&self, fallback: &str) -> String {
        if self.detail.is_empty() {
            fallback.to_string()
        } else {
            self.detail.clone()
        }
    }
}

/// The set of open widgets and the sampling policy: **no widget open → no sampling at all**
/// (NFR27).
#[derive(Debug, Clone, Default)]
pub struct MetricSet {
    pub widgets: Vec<MetricWidget>,
    /// Total samples taken (for the cost record).
    pub samples: u64,
    /// The time of the last sample pass (ms).
    pub last_ms: Option<u64>,
}

impl MetricSet {
    /// An empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attach a widget (a second attach of the same kind is a no-op).
    pub fn attach(&mut self, kind: MetricKind) -> bool {
        if self.widgets.iter().any(|widget| widget.kind == kind) {
            return false;
        }
        self.widgets.push(MetricWidget::new(kind));
        true
    }

    /// Close the widget at `index` (and its ring — rings are not persisted).
    pub fn close(&mut self, index: usize) {
        if index < self.widgets.len() {
            self.widgets.remove(index);
        }
    }

    /// Cycle the view of the widget at `index` (`Space`).
    pub fn cycle_view(&mut self, index: usize) {
        if let Some(widget) = self.widgets.get_mut(index) {
            widget.view = widget.view.next();
        }
    }

    /// Pin the widget at `index` (`p`).
    pub fn pin(&mut self, index: usize) {
        if let Some(widget) = self.widgets.get_mut(index) {
            widget.pinned = true;
        }
    }

    /// The widgets due at `now_ms`: each one's own interval has elapsed since its own last
    /// sample.
    fn due_indices(&self, now_ms: u64) -> Vec<usize> {
        self.widgets
            .iter()
            .enumerate()
            .filter(|(_, widget)| match widget.last_sample_ms {
                None => true,
                Some(last) => now_ms.saturating_sub(last) >= widget.interval_ms,
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Whether a sample pass is due at `now_ms`: only when at least one widget is open and its
    /// interval has elapsed.
    pub fn sample_due(&self, now_ms: u64, _last_ms: Option<u64>) -> bool {
        if self.widgets.is_empty() {
            return false;
        }
        !self.due_indices(now_ms).is_empty()
    }

    /// The series the open widgets need.
    pub fn want(&self) -> Want {
        let mut want = Want::default();
        for widget in &self.widgets {
            want = want.union(Want::for_kind(widget.kind));
        }
        want
    }

    /// Sample the widgets due at `ts_ms` from `sampler`, asking only for the series they need.
    /// Nothing is sampled when no widget is open (NFR27).
    pub fn sample(&mut self, sampler: &mut dyn Sampler, ts_ms: u64) {
        if self.widgets.is_empty() {
            return;
        }
        let due = self.due_indices(ts_ms);
        if due.is_empty() {
            return;
        }
        let mut want = Want::default();
        for index in &due {
            want = want.union(Want::for_kind(self.widgets[*index].kind));
        }
        let sample = sampler.sample(want);
        for index in &due {
            self.widgets[*index].apply(&sample, ts_ms);
            self.widgets[*index].last_sample_ms = Some(ts_ms);
        }
        self.last_ms = Some(ts_ms);
        self.samples += 1;
    }
}

/// The production sampler on `sysinfo` (safe wrappers over the platform calls).
#[derive(Debug, Default)]
pub struct SysSampler {
    system: Option<sysinfo::System>,
    disks: Option<sysinfo::Disks>,
}

impl SysSampler {
    /// Create the sampler: one `System` primed for cpu usage and memory, the disk list with IO
    /// accounting. A platform that refuses either still yields a sampler (the fields read
    /// `None` and the widgets say `sampling…`).
    pub fn new() -> Self {
        let specifics = sysinfo::RefreshKind::nothing()
            .with_cpu(sysinfo::CpuRefreshKind::everything())
            .with_memory(sysinfo::MemoryRefreshKind::everything());
        let mut system = sysinfo::System::new_with_specifics(specifics)
            .or_else(|_| sysinfo::System::new())
            .ok();
        if let Some(system) = system.as_mut() {
            system.refresh_cpu_usage();
            system.refresh_memory();
        }
        let disks = sysinfo::Disks::new_with_refreshed_list_specifics(
            sysinfo::DiskRefreshKind::nothing().with_io_usage(),
        )
        .ok();
        Self { system, disks }
    }
}

impl Sampler for SysSampler {
    fn sample(&mut self, want: Want) -> Sample {
        let mut sample = Sample::default();
        if (want.cpu || want.mem)
            && let Some(system) = self.system.as_mut()
        {
            if want.cpu {
                system.refresh_cpu_usage();
                let cores: Vec<f32> = system.cpus().iter().map(|cpu| cpu.usage()).collect();
                sample.cpu_total = Some(system.global_cpu_usage());
                sample.cpu_cores = cores;
            }
            if want.mem {
                system.refresh_memory();
                sample.mem_used = Some(system.used_memory());
                sample.mem_total = Some(system.total_memory());
            }
        }
        if want.disk
            && let Some(disks) = self.disks.as_mut()
        {
            // refresh only the IO counters: a full `Disks::refresh` also stats every volume
            // (measured ~55 ms for 15 volumes on macOS; the io-only path is far cheaper)
            disks.refresh_specifics(false, sysinfo::DiskRefreshKind::nothing().with_io_usage());
            let mut read = 0u64;
            let mut written = 0u64;
            for disk in disks.iter() {
                let usage = disk.usage();
                read = read.saturating_add(usage.read_bytes);
                written = written.saturating_add(usage.written_bytes);
            }
            sample.disk_read = Some(read);
            sample.disk_written = Some(written);
        }
        sample
    }

    fn name(&self) -> &'static str {
        "sysinfo"
    }
}
