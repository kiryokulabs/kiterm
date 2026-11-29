//! Read-only, local Git repository activity and status collector.
//! Runs off the UI thread with `--no-optional-locks` and bounded history queries.
use chrono::{DateTime, Datelike, Days, Local, NaiveDate};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
};

/// Maximum commits fetched for a single year/window scan so large repositories stay fast.
const MAX_LOG_COMMITS: usize = 5_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorktreeStatus {
    pub branch: String,
    pub upstream: Option<String>,
    pub head_oid: String,
    pub ahead: usize,
    pub behind: usize,
    pub staged: usize,
    pub modified: usize,
    pub untracked: usize,
    pub conflicted: usize,
    pub stashes: usize,
}
impl WorktreeStatus {
    pub fn is_clean(&self) -> bool {
        self.staged == 0 && self.modified == 0 && self.untracked == 0 && self.conflicted == 0
    }
    pub fn dirty_total(&self) -> usize {
        self.staged + self.modified + self.untracked + self.conflicted
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitRecord {
    pub hash: String,
    pub date: NaiveDate,
    pub timestamp: DateTime<Local>,
    pub author: String,
    pub email: String,
    pub subject: String,
    pub files_changed: u32,
    pub insertions: u64,
    pub deletions: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DayStats {
    pub commits: usize,
    pub authors: usize,
    pub files_changed: u32,
    pub insertions: u64,
    pub deletions: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeriodTotals {
    pub commits: usize,
    pub active_days: usize,
    pub contributors: usize,
    pub files_changed: u32,
    pub insertions: u64,
    pub deletions: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContributorStats {
    pub name: String,
    pub email: String,
    pub commits: usize,
    pub active_days: usize,
    pub insertions: u64,
    pub deletions: u64,
    pub last_commit: NaiveDate,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub requested_path: Option<PathBuf>,
    pub repo_root: Option<PathBuf>,
    pub repo_name: String,
    pub user_name: Option<String>,
    pub user_email: Option<String>,
    pub status: WorktreeStatus,
    pub commits: Vec<CommitRecord>,
    pub total_commits: Option<u64>,
    pub truncated: bool,
    pub collected_at: Option<DateTime<Local>>,
    pub year: i32,
}

impl Snapshot {
    pub fn is_repo(&self) -> bool {
        self.repo_root.is_some()
    }
    pub fn matches_author(&self, commit: &CommitRecord, only_me: bool) -> bool {
        if !only_me {
            return true;
        }
        let by_email = self
            .user_email
            .as_deref()
            .filter(|e| !e.is_empty())
            .is_some_and(|e| commit.email.eq_ignore_ascii_case(e));
        let by_name = self
            .user_name
            .as_deref()
            .filter(|n| !n.is_empty())
            .is_some_and(|n| commit.author.eq_ignore_ascii_case(n));
        by_email || by_name
    }
    pub fn totals(&self, only_me: bool, start: NaiveDate, end: NaiveDate) -> PeriodTotals {
        let mut totals = PeriodTotals::default();
        let mut days = HashSet::new();
        let mut authors = HashSet::new();
        for c in self
            .commits
            .iter()
            .filter(|c| c.date >= start && c.date <= end && self.matches_author(c, only_me))
        {
            totals.commits += 1;
            days.insert(c.date);
            authors.insert(c.author.to_lowercase());
            totals.files_changed = totals.files_changed.saturating_add(c.files_changed);
            totals.insertions = totals.insertions.saturating_add(c.insertions);
            totals.deletions = totals.deletions.saturating_add(c.deletions);
        }
        totals.active_days = days.len();
        totals.contributors = authors.len();
        totals
    }
    pub fn days(&self, only_me: bool) -> BTreeMap<NaiveDate, DayStats> {
        let mut days: BTreeMap<NaiveDate, DayStats> = BTreeMap::new();
        let mut day_authors: BTreeMap<NaiveDate, HashSet<String>> = BTreeMap::new();
        for c in self
            .commits
            .iter()
            .filter(|c| self.matches_author(c, only_me))
        {
            let entry = days.entry(c.date).or_default();
            entry.commits += 1;
            entry.files_changed = entry.files_changed.saturating_add(c.files_changed);
            entry.insertions = entry.insertions.saturating_add(c.insertions);
            entry.deletions = entry.deletions.saturating_add(c.deletions);
            day_authors
                .entry(c.date)
                .or_default()
                .insert(c.author.to_lowercase());
        }
        for (date, authors) in day_authors {
            if let Some(day) = days.get_mut(&date) {
                day.authors = authors.len();
            }
        }
        days
    }
    pub fn contributors(
        &self,
        only_me: bool,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Vec<ContributorStats> {
        struct Acc {
            name: String,
            email: String,
            commits: usize,
            days: HashSet<NaiveDate>,
            insertions: u64,
            deletions: u64,
            last_commit: NaiveDate,
        }
        let mut map: HashMap<String, Acc> = HashMap::new();
        for c in self
            .commits
            .iter()
            .filter(|c| c.date >= start && c.date <= end && self.matches_author(c, only_me))
        {
            let key = c.author.to_lowercase();
            let entry = map.entry(key).or_insert_with(|| Acc {
                name: c.author.clone(),
                email: c.email.clone(),
                commits: 0,
                days: HashSet::new(),
                insertions: 0,
                deletions: 0,
                last_commit: c.date,
            });
            entry.commits += 1;
            entry.days.insert(c.date);
            entry.insertions = entry.insertions.saturating_add(c.insertions);
            entry.deletions = entry.deletions.saturating_add(c.deletions);
            if c.date > entry.last_commit {
                entry.last_commit = c.date;
            }
        }
        let mut list: Vec<_> = map
            .into_values()
            .map(|a| ContributorStats {
                name: a.name,
                email: a.email,
                commits: a.commits,
                active_days: a.days.len(),
                insertions: a.insertions,
                deletions: a.deletions,
                last_commit: a.last_commit,
            })
            .collect();
        list.sort_by(|a, b| {
            b.commits
                .cmp(&a.commits)
                .then_with(|| (b.insertions + b.deletions).cmp(&(a.insertions + a.deletions)))
                .then_with(|| a.name.cmp(&b.name))
        });
        list
    }
    pub fn recent_commits(
        &self,
        only_me: bool,
        start: NaiveDate,
        end: NaiveDate,
        limit: usize,
    ) -> Vec<&CommitRecord> {
        self.commits
            .iter()
            .filter(|c| c.date >= start && c.date <= end && self.matches_author(c, only_me))
            .take(limit)
            .collect()
    }
    pub fn streaks(&self, only_me: bool, today: NaiveDate) -> (usize, usize) {
        let days = self.days(only_me);
        if days.is_empty() {
            return (0, 0);
        }
        let mut longest = 0usize;
        let mut current_run = 0usize;
        let mut prev: Option<NaiveDate> = None;
        for &date in days.keys() {
            if prev.and_then(|p| p.checked_add_days(Days::new(1))) == Some(date) {
                current_run += 1;
            } else {
                current_run = 1;
            }
            longest = longest.max(current_run);
            prev = Some(date);
        }
        let mut current = 0usize;
        let start = if days.contains_key(&today) {
            Some(today)
        } else {
            today
                .checked_sub_days(Days::new(1))
                .filter(|yesterday| days.contains_key(yesterday))
        };
        if let Some(mut cursor) = start {
            while days.contains_key(&cursor) {
                current += 1;
                let Some(prev_day) = cursor.checked_sub_days(Days::new(1)) else {
                    break;
                };
                cursor = prev_day;
            }
        }
        (current, longest)
    }
}

/// Background Git collector. Queries only when the Git panel is visible.
pub struct Monitor {
    request: Option<mpsc::SyncSender<()>>,
    pending: Arc<Mutex<Option<(PathBuf, i32)>>>,
    snapshot: Arc<Mutex<Arc<Snapshot>>>,
    busy: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Monitor {
    pub fn start() -> std::io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel(1);
        let pending: Arc<Mutex<Option<(PathBuf, i32)>>> = Arc::new(Mutex::new(None));
        let snapshot = Arc::new(Mutex::new(Arc::new(Snapshot::default())));
        let busy = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (queue, out, working, stopping) = (
            pending.clone(),
            snapshot.clone(),
            busy.clone(),
            stop.clone(),
        );
        let worker = thread::Builder::new()
            .name("kiterm-git".into())
            .spawn(move || {
                while rx.recv().is_ok() && !stopping.load(Ordering::Relaxed) {
                    while let Some((path, year)) =
                        queue.lock().ok().and_then(|mut slot| slot.take())
                    {
                        if stopping.load(Ordering::Relaxed) {
                            break;
                        }
                        working.store(true, Ordering::Relaxed);
                        let result = collect(&path, year, &stopping);
                        if !stopping.load(Ordering::Relaxed) {
                            if let Ok(mut slot) = out.lock() {
                                *slot = Arc::new(result);
                            }
                        }
                    }
                    working.store(false, Ordering::Relaxed);
                }
            })?;
        Ok(Self {
            request: Some(tx),
            pending,
            snapshot,
            busy,
            stop,
            worker: Some(worker),
        })
    }
    pub fn refresh(&self, path: PathBuf, year: i32) {
        if let Ok(mut slot) = self.pending.lock() {
            *slot = Some((path, year));
        }
        if let Some(tx) = &self.request {
            let _ = tx.try_send(());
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

fn git_executable() -> &'static str {
    for candidate in [
        "/opt/homebrew/bin/git",
        "/usr/local/bin/git",
        "/usr/bin/git",
    ] {
        if Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "git"
}

fn git_command(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new(git_executable())
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn collect(dir: &Path, year: i32, stop: &AtomicBool) -> Snapshot {
    let mut snapshot = Snapshot {
        requested_path: Some(dir.to_path_buf()),
        year,
        ..Snapshot::default()
    };
    if !dir.is_dir() || stop.load(Ordering::Relaxed) {
        snapshot.collected_at = Some(Local::now());
        return snapshot;
    }
    let Some(toplevel) = git_command(dir, &["rev-parse", "--show-toplevel"]) else {
        snapshot.collected_at = Some(Local::now());
        return snapshot;
    };
    let root = PathBuf::from(toplevel.trim());
    snapshot.repo_name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.display().to_string());
    snapshot.repo_root = Some(root.clone());

    if stop.load(Ordering::Relaxed) {
        return snapshot;
    }

    snapshot.user_name = git_command(&root, &["config", "--get", "user.name"])
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    snapshot.user_email = git_command(&root, &["config", "--get", "user.email"])
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    if let Some(porcelain) =
        git_command(&root, &["status", "--porcelain=v2", "--branch", "-unormal"])
    {
        snapshot.status = parse_porcelain_v2_status(&porcelain);
    }
    if let Some(stashes) = git_command(
        &root,
        &["rev-list", "--walk-reflogs", "--count", "refs/stash"],
    ) {
        snapshot.status.stashes = stashes.trim().parse().unwrap_or(0);
    }
    if let Some(count) = git_command(&root, &["rev-list", "--count", "HEAD"]) {
        snapshot.total_commits = count.trim().parse().ok();
    }

    if stop.load(Ordering::Relaxed) {
        return snapshot;
    }

    let today = Local::now().date_naive();
    let year_start = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(today);
    let year_end = NaiveDate::from_ymd_opt(year, 12, 31).unwrap_or(today);
    let (since_date, until_date) = if year < today.year() {
        (year_start, year_end)
    } else {
        let recent_start = today.checked_sub_days(Days::new(35)).unwrap_or(today);
        (year_start.min(recent_start), year_end.max(today))
    };

    let since_arg = format!("--since={since_date} 00:00:00");
    let until_arg = format!("--until={until_date} 23:59:59");
    let max_arg = format!("--max-count={}", MAX_LOG_COMMITS + 1);

    if let Some(log_out) = git_command(
        &root,
        &[
            "log",
            &since_arg,
            &until_arg,
            &max_arg,
            // Git --since/--until filter committer dates. Display and aggregate
            // that same timestamp, including when authors' dates differ after a rebase.
            "--format=COMMIT:%h%x1f%ct%x1f%an%x1f%ae%x1f%s",
            "--shortstat",
        ],
    ) {
        let mut commits = parse_commit_log(&log_out);
        if commits.len() > MAX_LOG_COMMITS {
            commits.truncate(MAX_LOG_COMMITS);
            snapshot.truncated = true;
        }
        snapshot.commits = commits;
    }

    snapshot.collected_at = Some(Local::now());
    snapshot
}

fn parse_porcelain_v2_status(output: &str) -> WorktreeStatus {
    let mut status = WorktreeStatus::default();
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("# branch.oid ") {
            let oid = rest.trim();
            if oid != "(initial)" {
                status.head_oid = oid.chars().take(7).collect();
            }
        } else if let Some(rest) = line.strip_prefix("# branch.head ") {
            let head = rest.trim();
            status.branch = if head == "(detached)" {
                "detached".into()
            } else {
                head.into()
            };
        } else if let Some(rest) = line.strip_prefix("# branch.upstream ") {
            status.upstream = Some(rest.trim().into());
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for token in rest.split_whitespace() {
                if let Some(a) = token.strip_prefix('+') {
                    status.ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = token.strip_prefix('-') {
                    status.behind = b.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            let bytes = line.as_bytes();
            if bytes.len() >= 4 {
                let x = bytes[2] as char;
                let y = bytes[3] as char;
                if x != '.' {
                    status.staged += 1;
                }
                if y != '.' {
                    status.modified += 1;
                }
            }
        } else if line.starts_with("u ") {
            status.conflicted += 1;
        } else if line.starts_with("? ") {
            status.untracked += 1;
        }
    }
    if status.branch == "detached" && !status.head_oid.is_empty() {
        status.branch = format!("HEAD @ {}", status.head_oid);
    }
    status
}

fn parse_commit_log(output: &str) -> Vec<CommitRecord> {
    let mut records: Vec<CommitRecord> = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("COMMIT:") {
            let mut parts = rest.splitn(5, '\x1f');
            let (Some(hash), Some(ts_str), Some(author), Some(email), Some(subject)) = (
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
            ) else {
                continue;
            };
            let Ok(secs) = ts_str.trim().parse::<i64>() else {
                continue;
            };
            let Some(timestamp) =
                DateTime::from_timestamp(secs, 0).map(|t| t.with_timezone(&Local))
            else {
                continue;
            };
            records.push(CommitRecord {
                hash: hash.trim().to_owned(),
                date: timestamp.date_naive(),
                timestamp,
                author: author.trim().to_owned(),
                email: email.trim().to_owned(),
                subject: subject.trim().to_owned(),
                files_changed: 0,
                insertions: 0,
                deletions: 0,
            });
        } else if let Some((files, ins, del)) = parse_shortstat(trimmed) {
            if let Some(last) = records.last_mut() {
                last.files_changed = files;
                last.insertions = ins;
                last.deletions = del;
            }
        }
    }
    records
}

fn parse_shortstat(line: &str) -> Option<(u32, u64, u64)> {
    if !line.contains("changed") {
        return None;
    }
    let mut files = 0u32;
    let mut insertions = 0u64;
    let mut deletions = 0u64;
    for part in line.split(',') {
        let part = part.trim();
        let Some((num_str, rest)) = part.split_once(' ') else {
            continue;
        };
        if rest.starts_with("file") {
            files = num_str.parse().unwrap_or(0);
        } else if rest.starts_with("insertion") {
            insertions = num_str.parse().unwrap_or(0);
        } else if rest.starts_with("deletion") {
            deletions = num_str.parse().unwrap_or(0);
        }
    }
    Some((files, insertions, deletions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parses_porcelain_v2_and_shortstat_lines() {
        let sample = "\
# branch.oid 1234567890abcdef
# branch.head feature/git-panel
# branch.upstream origin/feature/git-panel
# branch.ab +3 -1
1 M. N... 100644 100644 100644 abc def src/lib.rs
1 .M N... 100644 100644 100644 abc def src/main.rs
1 MM N... 100644 100644 100644 abc def src/both.rs
u UU N... 100644 100644 100644 100644 abc def ghi src/conflict.rs
? untracked.txt
";
        let status = parse_porcelain_v2_status(sample);
        assert_eq!(status.branch, "feature/git-panel");
        assert_eq!(status.upstream.as_deref(), Some("origin/feature/git-panel"));
        assert_eq!(status.head_oid, "1234567");
        assert_eq!(status.ahead, 3);
        assert_eq!(status.behind, 1);
        assert_eq!(status.staged, 2);
        assert_eq!(status.modified, 2);
        assert_eq!(status.conflicted, 1);
        assert_eq!(status.untracked, 1);
        assert!(!status.is_clean());

        let log = "\
COMMIT:a1b2c3d\x1f1700000000\x1fAlice\x1falice@example.com\x1fAdd feature
 3 files changed, 120 insertions(+), 15 deletions(-)

COMMIT:e4f5g6h\x1f1699900000\x1fBob\x1fbob@example.com\x1fRemove old code
 1 file changed, 7 deletions(-)
";
        let parsed = parse_commit_log(log);
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            (
                parsed[0].files_changed,
                parsed[0].insertions,
                parsed[0].deletions
            ),
            (3, 120, 15)
        );
        assert_eq!(
            (
                parsed[1].files_changed,
                parsed[1].insertions,
                parsed[1].deletions
            ),
            (1, 0, 7)
        );
    }

    #[test]
    fn collects_temporary_git_repository_and_handles_non_repo_directory() {
        let base = std::env::temp_dir().join(format!(
            "kiterm-git-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir_all(&base).unwrap();
        let non_repo = collect(&base, Local::now().year(), &AtomicBool::new(false));
        assert!(!non_repo.is_repo());
        assert_eq!(non_repo.requested_path.as_deref(), Some(base.as_path()));

        let init = Command::new("git").arg("init").current_dir(&base).output();
        if let Ok(out) = init {
            if out.status.success() {
                let _ = Command::new("git")
                    .args(["config", "user.name", "Kiterm Tester"])
                    .current_dir(&base)
                    .output();
                let _ = Command::new("git")
                    .args(["config", "user.email", "tester@kiterm.local"])
                    .current_dir(&base)
                    .output();
                fs::write(base.join("README.md"), "# hello\nworld\n").unwrap();
                let _ = Command::new("git")
                    .args(["add", "README.md"])
                    .current_dir(&base)
                    .output();
                let _ = Command::new("git")
                    .args(["commit", "-m", "Initial commit"])
                    .current_dir(&base)
                    .output();
                fs::write(base.join("untracked.txt"), "draft\n").unwrap();

                let sub = base.join("nested/dir");
                fs::create_dir_all(&sub).unwrap();
                let snap = collect(&sub, Local::now().year(), &AtomicBool::new(false));
                assert!(snap.is_repo());
                assert_eq!(snap.commits.len(), 1);
                assert_eq!(snap.commits[0].author, "Kiterm Tester");
                assert_eq!(snap.commits[0].subject, "Initial commit");
                assert_eq!(snap.commits[0].insertions, 2);
                assert_eq!(snap.status.untracked, 1);
                let today = Local::now().date_naive();
                let totals = snap.totals(false, today, today);
                assert_eq!(totals.commits, 1);
                assert_eq!(totals.contributors, 1);
                let (current_streak, longest_streak) = snap.streaks(false, today);
                assert_eq!(current_streak, 1);
                assert_eq!(longest_streak, 1);
            }
        }
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn real_line_history_matches_date_presets_and_historical_years() {
        use chrono::TimeZone;
        let base = std::env::temp_dir().join(format!(
            "kiterm-git-dates-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir_all(&base).unwrap();
        let git = |args: &[&str], author_date: Option<String>, commit_date: Option<String>| {
            let mut command = Command::new(git_executable());
            command
                .arg("-C")
                .arg(&base)
                .args([
                    "-c",
                    "core.hooksPath=/dev/null",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args);
            if let Some(date) = author_date {
                command.env("GIT_AUTHOR_DATE", date);
            }
            if let Some(date) = commit_date {
                command.env("GIT_COMMITTER_DATE", date);
            }
            let output = command.output().unwrap();
            assert!(
                output.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        git(&["init"], None, None);
        git(&["config", "user.name", "Kiterm Line Tester"], None, None);
        git(&["config", "user.email", "lines@kiterm.test"], None, None);
        let today = Local::now().date_naive();
        let previous_year = today.year() - 1;
        let timestamp = |date: NaiveDate| {
            Local
                .with_ymd_and_hms(date.year(), date.month(), date.day(), 12, 0, 0)
                .single()
                .unwrap()
                .to_rfc3339()
        };
        let mut dates = vec![
            NaiveDate::from_ymd_opt(previous_year, 6, 15).unwrap(),
            NaiveDate::from_ymd_opt(previous_year, 12, 31).unwrap(),
        ];
        dates.extend(
            [35, 30, 29, 7, 6, 1, 0].map(|n| today.checked_sub_days(Days::new(n)).unwrap()),
        );
        dates.sort();
        let mut expected = Vec::new();
        let mut before = 0u64;
        for (index, date) in dates.into_iter().enumerate() {
            let lines = if index % 2 == 0 { 2u64 } else { 5 };
            let content = (0..lines)
                .map(|n| format!("line {n}\n"))
                .collect::<String>();
            fs::write(base.join("history.txt"), content).unwrap();
            git(&["add", "history.txt"], None, None);
            git(
                &["commit", "-m", &format!("Dated change {index}")],
                Some(timestamp(date)),
                Some(timestamp(date)),
            );
            expected.push((
                date,
                lines.saturating_sub(before),
                before.saturating_sub(lines),
            ));
            before = lines;
        }
        // A rebased/cherry-picked commit can have an old author date but is
        // selected by Git's committer date; aggregation must use the same date.
        fs::write(base.join("rebase.txt"), "one\ntwo\nthree\nfour\n").unwrap();
        git(&["add", "rebase.txt"], None, None);
        git(
            &["commit", "-m", "Different author and committer dates"],
            Some(timestamp(
                NaiveDate::from_ymd_opt(previous_year, 6, 15).unwrap(),
            )),
            Some(timestamp(today)),
        );
        expected.push((today, 4, 0));
        let snapshot = collect(&base, today.year(), &AtomicBool::new(false));
        for period in [1u64, 7, 30, 0] {
            let start = if period == 0 {
                NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap()
            } else {
                today.checked_sub_days(Days::new(period - 1)).unwrap()
            };
            let selected: Vec<_> = expected
                .iter()
                .filter(|(date, _, _)| *date >= start && *date <= today)
                .collect();
            let total = snapshot.totals(false, start, today);
            assert_eq!(total.commits, selected.len(), "period {period}");
            assert_eq!(
                total.insertions,
                selected.iter().map(|(_, ins, _)| *ins).sum::<u64>(),
                "period {period}"
            );
            assert_eq!(
                total.deletions,
                selected.iter().map(|(_, _, del)| *del).sum::<u64>(),
                "period {period}"
            );
            let contributors = snapshot.contributors(false, start, today);
            assert_eq!(
                contributors.iter().map(|c| c.insertions).sum::<u64>(),
                total.insertions
            );
            assert_eq!(
                contributors.iter().map(|c| c.deletions).sum::<u64>(),
                total.deletions
            );
        }
        let historical = collect(&base, previous_year, &AtomicBool::new(false));
        let start = NaiveDate::from_ymd_opt(previous_year, 1, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(previous_year, 12, 31).unwrap();
        let total = historical.totals(false, start, end);
        let selected: Vec<_> = expected
            .iter()
            .filter(|(date, _, _)| date.year() == previous_year)
            .collect();
        assert_eq!(total.commits, selected.len());
        assert_eq!(
            total.insertions,
            selected.iter().map(|(_, ins, _)| *ins).sum::<u64>()
        );
        assert_eq!(
            total.deletions,
            selected.iter().map(|(_, _, del)| *del).sum::<u64>()
        );
        assert!(historical
            .commits
            .iter()
            .all(|c| c.date.year() == previous_year));
        assert!(!historical.truncated);
        fs::remove_dir_all(base).unwrap();
    }
}
