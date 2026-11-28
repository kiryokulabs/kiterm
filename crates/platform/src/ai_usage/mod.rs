//! Read-only, local AI usage. No CLI execution, credentials, pricing estimates or network.
mod parsers;
mod sqlite;

use chrono::{DateTime, Local, NaiveDate, Utc};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Provider {
    Codex,
    Claude,
    OpenCode,
    Copilot,
    Cursor,
    Antigravity,
}
impl Provider {
    pub const ALL: [Self; 6] = [
        Self::Codex,
        Self::Claude,
        Self::OpenCode,
        Self::Copilot,
        Self::Cursor,
        Self::Antigravity,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::OpenCode => "OpenCode",
            Self::Copilot => "GitHub Copilot",
            Self::Cursor => "Cursor",
            Self::Antigravity => "Antigravity",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Includes cache reads/writes; cached and reasoning are subsets, not extra tokens.
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    pub cache_write: u64,
    pub reasoning: u64,
}
impl Tokens {
    pub fn total(self) -> u64 {
        self.input.saturating_add(self.output)
    }
    pub fn add(&mut self, other: Self) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cached = self.cached.saturating_add(other.cached);
        self.cache_write = self.cache_write.saturating_add(other.cache_write);
        self.reasoning = self.reasoning.saturating_add(other.reasoning);
    }
}
#[derive(Clone, Debug)]
pub struct Record {
    pub provider: Provider,
    pub date: NaiveDate,
    pub model: String,
    pub backend: String,
    pub tokens: Tokens,
    pub cost: Option<f64>,
    pub(crate) timestamp: DateTime<Utc>,
    pub(crate) id: String,
    pub(crate) session: String,
}
#[derive(Clone, Debug)]
pub struct Quota {
    pub label: String,
    pub used_percent: f64,
    pub observed: DateTime<Utc>,
    pub resets: Option<DateTime<Utc>>,
}
#[derive(Clone, Debug)]
pub struct ProviderStatus {
    pub provider: Provider,
    pub installed: bool,
    pub local_data: bool,
    pub note: String,
    pub quotas: Vec<Quota>,
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub records: Vec<Record>,
    pub providers: Vec<ProviderStatus>,
    pub collected_at: Option<DateTime<Local>>,
    pub files: usize,
    pub warnings: usize,
}
#[derive(Clone, Debug, Default)]
pub struct Totals {
    pub tokens: Tokens,
    pub records: usize,
    pub sessions: usize,
    pub cost: f64,
    pub priced_records: usize,
}
impl Snapshot {
    pub fn totals(&self, provider: Option<Provider>, start: NaiveDate, end: NaiveDate) -> Totals {
        let mut totals = Totals::default();
        let mut sessions = HashSet::new();
        for r in self.records.iter().filter(|r| {
            provider.is_none_or(|p| p == r.provider) && r.date >= start && r.date <= end
        }) {
            totals.tokens.add(r.tokens);
            totals.records += 1;
            sessions.insert((r.provider, &r.session));
            if let Some(cost) = r.cost {
                totals.cost += cost;
                totals.priced_records += 1;
            }
        }
        totals.sessions = sessions.len();
        totals
    }
    pub fn days(&self, provider: Option<Provider>) -> BTreeMap<NaiveDate, Totals> {
        let mut days: BTreeMap<_, Totals> = BTreeMap::new();
        for r in self
            .records
            .iter()
            .filter(|r| provider.is_none_or(|p| p == r.provider))
        {
            let day = days.entry(r.date).or_default();
            day.tokens.add(r.tokens);
            day.records += 1;
        }
        days
    }
}
#[derive(Clone, Default)]
struct Parsed {
    records: Vec<Record>,
    quotas: Vec<Quota>,
    warnings: usize,
}
struct Cached {
    modified: Option<SystemTime>,
    size: u64,
    parsed: Parsed,
}

/// One collector shared by all windows. Work is requested only while a panel is open.
pub struct Monitor {
    request: Option<mpsc::SyncSender<()>>,
    snapshot: Arc<Mutex<Arc<Snapshot>>>,
    busy: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Monitor {
    pub fn start() -> std::io::Result<Self> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| std::io::Error::other("Home directory unavailable"))?;
        let (tx, rx) = mpsc::sync_channel(1);
        let snapshot = Arc::new(Mutex::new(Arc::new(Snapshot::default())));
        let busy = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (out, working, stopping) = (snapshot.clone(), busy.clone(), stop.clone());
        let worker = thread::Builder::new()
            .name("kiterm-ai-usage".into())
            .spawn(move || {
                let mut collector = Collector::new(&home);
                while rx.recv().is_ok() && !stopping.load(Ordering::Relaxed) {
                    working.store(true, Ordering::Relaxed);
                    let result = collector.collect(&stopping);
                    if !stopping.load(Ordering::Relaxed) {
                        if let Ok(mut slot) = out.lock() {
                            *slot = Arc::new(result);
                        }
                    }
                    working.store(false, Ordering::Relaxed);
                }
            })?;
        Ok(Self {
            request: Some(tx),
            snapshot,
            busy,
            stop,
            worker: Some(worker),
        })
    }
    pub fn refresh(&self) {
        if !self.busy.load(Ordering::Relaxed) {
            if let Some(tx) = &self.request {
                let _ = tx.try_send(());
            }
        }
    }
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.request.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Source {
    provider: Provider,
    roots: Vec<PathBuf>,
    db: Option<PathBuf>,
    installed: bool,
    data: bool,
}
struct Collector {
    sources: Vec<Source>,
    cache: HashMap<PathBuf, Cached>,
}
fn env_path(key: &str, fallback: PathBuf) -> PathBuf {
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or(fallback)
}
fn executable(home: &Path, name: &str) -> bool {
    let mut dirs: Vec<_> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    dirs.extend(
        [
            ".local/bin",
            ".cargo/bin",
            "Library/pnpm",
            ".npm-global/bin",
        ]
        .map(|p| home.join(p)),
    );
    dirs.extend([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]);
    if let Ok(entries) = fs::read_dir(home.join(".nvm/versions/node")) {
        dirs.extend(entries.take(100).flatten().map(|e| e.path().join("bin")));
    }
    dirs.iter().any(|p| {
        let file = p.join(name);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        {
            file.is_file()
        }
    })
}
impl Collector {
    fn new(home: &Path) -> Self {
        let codex = env_path("CODEX_HOME", home.join(".codex"));
        let claude = env_path("CLAUDE_CONFIG_DIR", home.join(".claude"));
        let opencode = env_path("XDG_DATA_HOME", home.join(".local/share")).join("opencode");
        let copilot = env_path("COPILOT_HOME", home.join(".copilot"));
        let cursor = if cfg!(target_os = "macos") {
            home.join("Library/Application Support/Cursor")
        } else {
            env_path("XDG_CONFIG_HOME", home.join(".config")).join("Cursor")
        };
        let antigravity = if cfg!(target_os = "macos") {
            home.join("Library/Application Support/Antigravity")
        } else {
            env_path("XDG_CONFIG_HOME", home.join(".config")).join("Antigravity")
        };
        let sources = [
            (
                Provider::Codex,
                "codex",
                codex.clone(),
                vec![codex.join("sessions"), codex.join("archived_sessions")],
                None,
            ),
            (
                Provider::Claude,
                "claude",
                claude.clone(),
                vec![claude.join("projects")],
                None,
            ),
            (
                Provider::OpenCode,
                "opencode",
                opencode.clone(),
                vec![opencode.join("storage/message")],
                Some(env_path("OPENCODE_DB", opencode.join("opencode.db"))),
            ),
            (
                Provider::Copilot,
                "copilot",
                copilot.clone(),
                vec![copilot.join("session-state")],
                None,
            ),
            (Provider::Cursor, "cursor", cursor.clone(), vec![], None),
            (Provider::Antigravity, "agy", antigravity, vec![], None),
        ]
        .into_iter()
        .map(|(provider, bin, data, roots, db)| Source {
            provider,
            roots,
            db,
            installed: executable(home, bin)
                || match provider {
                    Provider::Cursor => {
                        executable(home, "cursor-agent")
                            || Path::new("/Applications/Cursor.app").is_dir()
                            || home.join("Applications/Cursor.app").is_dir()
                    }
                    Provider::Antigravity => {
                        executable(home, "antigravity")
                            || Path::new("/Applications/Antigravity.app").is_dir()
                            || home.join("Applications/Antigravity.app").is_dir()
                    }
                    Provider::Codex => {
                        Path::new("/Applications/Codex.app").is_dir()
                            || home.join("Applications/Codex.app").is_dir()
                    }
                    Provider::Copilot => {
                        Path::new("/Applications/GitHub Copilot for Xcode.app").is_dir()
                            || fs::read_dir(home.join(".vscode/extensions")).is_ok_and(|entries| {
                                entries.flatten().any(|e| {
                                    e.file_name()
                                        .to_string_lossy()
                                        .starts_with("github.copilot-")
                                })
                            })
                    }
                    _ => false,
                },
            data: data.is_dir()
                || (provider == Provider::Cursor && home.join(".cursor").is_dir())
                || (provider == Provider::Antigravity
                    && [
                        ".antigravity",
                        ".gemini/antigravity",
                        ".gemini/antigravity-cli",
                    ]
                    .iter()
                    .any(|path| home.join(path).is_dir())),
        })
        .collect();
        Self {
            sources,
            cache: HashMap::new(),
        }
    }
    fn collect(&mut self, stop: &AtomicBool) -> Snapshot {
        let mut result = Snapshot::default();
        let mut seen_paths = HashSet::new();
        let mut records: HashMap<(Provider, String), Record> = HashMap::new();
        for source in &self.sources {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let mut parsed = Parsed::default();
            let mut db_error = false;
            if let Some(db) = source.db.as_ref().filter(|p| p.is_file()) {
                // Prefer the current database to migrated legacy messages (never count both).
                match sqlite::read_messages(db, stop) {
                    Ok(rows) => {
                        for row in rows {
                            if let Some(record) = parsers::opencode(&row) {
                                parsed.records.push(record);
                            }
                        }
                    }
                    Err(_) => {
                        parsed.warnings += 1;
                        db_error = true;
                    }
                }
            } else {
                let mut files = Vec::new();
                for root in &source.roots {
                    discover(
                        root,
                        source.provider,
                        &mut files,
                        &mut parsed.warnings,
                        stop,
                        0,
                    );
                }
                files.sort();
                for path in files {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    seen_paths.insert(path.clone());
                    result.files += 1;
                    let Ok(meta) = path.metadata() else {
                        parsed.warnings += 1;
                        continue;
                    };
                    let modified = meta.modified().ok();
                    let unchanged = self
                        .cache
                        .get(&path)
                        .is_some_and(|c| c.modified == modified && c.size == meta.len());
                    if !unchanged {
                        let data = parsers::read(&path, source.provider, stop);
                        self.cache.insert(
                            path.clone(),
                            Cached {
                                modified,
                                size: meta.len(),
                                parsed: data,
                            },
                        );
                    }
                    if let Some(cached) = self.cache.get(&path) {
                        parsed.records.extend(cached.parsed.records.iter().cloned());
                        parsed.quotas.extend(cached.parsed.quotas.iter().cloned());
                        parsed.warnings += cached.parsed.warnings;
                    }
                }
            }
            let count = parsed.records.len();
            for r in parsed.records {
                let key = (r.provider, r.id.clone());
                if records
                    .get(&key)
                    .is_none_or(|previous| r.timestamp >= previous.timestamp)
                {
                    records.insert(key, r);
                }
            }
            let mut latest: BTreeMap<String, Quota> = BTreeMap::new();
            for q in parsed.quotas {
                if latest
                    .get(&q.label)
                    .is_none_or(|old| q.observed > old.observed)
                {
                    latest.insert(q.label.clone(), q);
                }
            }
            result.warnings += parsed.warnings;
            let note = match source.provider {
                Provider::Cursor => "Detection only. Cursor account usage is not exposed in a supported local ledger.",
                Provider::Antigravity => "Detection only. Antigravity local usage and account quota are unavailable; no compatible local ledger reader is implemented.",
                Provider::Copilot if count == 0 => "No persisted CLI usage events found. SDK usage events may be ephemeral; IDE/account usage is unavailable locally.",
                Provider::OpenCode if db_error => "Usage database unavailable, busy, or unsupported. System SQLite is required.",
                _ if count == 0 => "No compatible usage records found.",
                Provider::Codex => "Local session token records. Quotas, when present, are historical snapshots, not live billing.",
                Provider::Claude => "Local assistant usage records. Subscription quota is not recorded here.",
                Provider::OpenCode => "Local assistant messages; backend shown per model. Reported costs are not subscription invoices.",
                _ => "Persisted CLI usage events only; not IDE or account-wide usage.",
            };
            result.providers.push(ProviderStatus {
                provider: source.provider,
                installed: source.installed,
                local_data: source.data || count > 0,
                note: note.into(),
                quotas: latest.into_values().collect(),
            });
        }
        self.cache.retain(|path, _| seen_paths.contains(path));
        result.records = records.into_values().collect();
        result.records.sort_by_key(|r| r.timestamp);
        result.collected_at = Some(Local::now());
        result
    }
}
fn discover(
    path: &Path,
    provider: Provider,
    out: &mut Vec<PathBuf>,
    warnings: &mut usize,
    stop: &AtomicBool,
    depth: usize,
) {
    if stop.load(Ordering::Relaxed) {
        return;
    }
    if depth > 24 || out.len() >= 20_000 {
        *warnings += 1;
        return;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.file_type().is_symlink() {
        return;
    }
    if meta.is_dir() {
        match fs::read_dir(path) {
            Ok(entries) => {
                for entry in entries {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    match entry {
                        Ok(e) => discover(&e.path(), provider, out, warnings, stop, depth + 1),
                        Err(_) => *warnings += 1,
                    }
                }
            }
            Err(_) => *warnings += 1,
        }
    } else if meta.is_file() {
        let supported = match provider {
            Provider::OpenCode => path.extension().is_some_and(|e| e == "json"),
            Provider::Copilot => path.file_name().is_some_and(|s| s == "events.jsonl"),
            _ => path.extension().is_some_and(|e| e == "jsonl"),
        };
        if supported {
            out.push(path.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "kiterm-ai-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }
    #[test]
    fn collector_refreshes_changed_files_deduplicates_archives_and_removes_deleted_data() {
        let dir = fixture();
        let log = r#"{"type":"token_usage_record","timestamp":"2026-11-20T12:00:00Z","payload":{"thread_id":"s","response_id":"r","usage":{"input_tokens":100,"output_tokens":20}}}"#;
        fs::write(dir.join("a.jsonl"), log).unwrap();
        fs::write(dir.join("archive.jsonl"), log).unwrap();
        let source = Source {
            provider: Provider::Codex,
            roots: vec![dir.clone()],
            db: None,
            installed: true,
            data: true,
        };
        let mut collector = Collector {
            sources: vec![source],
            cache: HashMap::new(),
        };
        let stop = AtomicBool::new(false);
        let first = collector.collect(&stop);
        assert_eq!(first.records.len(), 1);
        assert_eq!(first.files, 2);
        assert_eq!(collector.cache.len(), 2);
        let first_date = first.records[0].date;
        let totals = first.totals(None, first_date, first_date);
        assert_eq!(totals.tokens.total(), 120);
        assert_eq!(totals.sessions, 1);
        assert_eq!(collector.collect(&stop).records.len(), 1);
        let next = log.replace("\"r\"", "\"r2\"");
        fs::write(dir.join("a.jsonl"), format!("{log}\n{next}\n")).unwrap();
        assert_eq!(collector.collect(&stop).records.len(), 2);
        fs::remove_file(dir.join("a.jsonl")).unwrap();
        assert_eq!(collector.collect(&stop).records.len(), 1);
        assert_eq!(collector.cache.len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn discovery_never_follows_directory_symlinks() {
        let dir = fixture();
        let outside = fixture();
        fs::write(outside.join("secret.jsonl"), "not usage").unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
        let mut paths = Vec::new();
        let mut warnings = 0;
        discover(
            &dir,
            Provider::Codex,
            &mut paths,
            &mut warnings,
            &AtomicBool::new(false),
            0,
        );
        assert!(paths.is_empty());
        fs::remove_dir_all(dir).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }
    #[test]
    fn empty_snapshot_is_unknown_not_a_quota_of_zero() {
        let snapshot = Snapshot::default();
        assert!(snapshot.collected_at.is_none());
        assert!(snapshot.providers.is_empty());
    }
    #[test]
    #[ignore = "Explicit read-only scan of the current user's local AI usage; prints only aggregate metrics"]
    fn live_local_usage() {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap();
        let mut collector = Collector::new(&home);
        let start = std::time::Instant::now();
        let snapshot = collector.collect(&AtomicBool::new(false));
        for status in &snapshot.providers {
            let records: Vec<_> = snapshot
                .records
                .iter()
                .filter(|r| r.provider == status.provider)
                .collect();
            eprintln!(
                "{}: installed={} data={} records={} tokens={} quotas={}",
                status.provider.name(),
                status.installed,
                status.local_data,
                records.len(),
                records.iter().map(|r| r.tokens.total()).sum::<u64>(),
                status.quotas.len()
            );
        }
        eprintln!(
            "{} files, {} coverage warnings, first scan {:?}",
            snapshot.files,
            snapshot.warnings,
            start.elapsed()
        );
        let start = std::time::Instant::now();
        let cached = collector.collect(&AtomicBool::new(false));
        assert!(cached.collected_at.is_some());
        eprintln!("Cached scan {:?}", start.elapsed());
    }
    #[test]
    fn worker_is_idle_until_requested_and_drop_wakes_it() {
        let monitor = Monitor::start().unwrap();
        assert!(monitor.snapshot().collected_at.is_none());
        assert!(!monitor.is_busy());
        let started = std::time::Instant::now();
        drop(monitor);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }
    #[test]
    fn antigravity_is_the_sixth_supported_tool() {
        assert_eq!(Provider::ALL.len(), 6);
        assert_eq!(Provider::ALL.last(), Some(&Provider::Antigravity));
        assert_eq!(Provider::Antigravity.name(), "Antigravity");
    }
    #[test]
    fn antigravity_detects_local_data_without_reading_conversations_or_credentials() {
        let dir = fixture();
        for marker in [
            ".antigravity",
            ".gemini/antigravity",
            ".gemini/antigravity-cli",
        ] {
            let root = dir.join(marker);
            fs::create_dir_all(&root).unwrap();
            // These are deliberately not compatible usage files and must not be read.
            fs::write(root.join("mcp_config.json"), "private configuration").unwrap();
            fs::write(root.join("conversation.jsonl"), "private conversation").unwrap();
            let mut collector = Collector::new(&dir);
            collector
                .sources
                .retain(|s| s.provider == Provider::Antigravity);
            assert!(collector.sources[0].data);
            assert!(collector.sources[0].roots.is_empty());
            assert!(collector.sources[0].db.is_none());
            let snapshot = collector.collect(&AtomicBool::new(false));
            assert_eq!(snapshot.providers.len(), 1);
            assert!(snapshot.providers[0].local_data);
            assert!(snapshot.providers[0].note.contains("unavailable"));
            assert!(snapshot.records.is_empty());
            assert!(snapshot.providers[0].quotas.is_empty());
            assert_eq!(snapshot.files, 0);
            assert_eq!(snapshot.warnings, 0);
            fs::remove_dir_all(root).unwrap();
        }
        fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn antigravity_detects_both_cli_names_and_user_application_without_running_them() {
        use std::os::unix::fs::PermissionsExt;
        let dir = fixture();
        let bin = dir.join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        for name in ["agy", "antigravity"] {
            let executable = bin.join(name);
            // Not a working executable: discovery must use metadata, never execute it.
            fs::write(&executable, "not a program").unwrap();
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
            let collector = Collector::new(&dir);
            let source = collector
                .sources
                .iter()
                .find(|s| s.provider == Provider::Antigravity)
                .unwrap();
            assert!(source.installed);
            fs::remove_file(executable).unwrap();
        }
        fs::create_dir_all(dir.join("Applications/Antigravity.app")).unwrap();
        let collector = Collector::new(&dir);
        assert!(
            collector
                .sources
                .iter()
                .find(|s| s.provider == Provider::Antigravity)
                .unwrap()
                .installed
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
