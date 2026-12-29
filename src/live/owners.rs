//! Remember which processes hold a marker. Asking Windows walks every handle in
//! the system (about 65 ms per file on a busy machine), so ask again only when
//! something cheap to read says that the answer may have changed.
use super::{AgentProcess, Provider, win};
use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

// Safety net for a client that opens a file without locking or writing to it.
const TTL: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Mark {
    // Reading a range locked by another process fails, even in an empty file.
    // It takes no lock, so it never gets in the way of the client.
    locked: bool,
    size: u64,
    modified: Option<SystemTime>,
}
impl Mark {
    fn read(mut file: &File) -> Option<Self> {
        let meta = file.metadata().ok()?;
        Some(Self {
            locked: file.read(&mut [0]).is_err(),
            size: meta.len(),
            modified: meta.modified().ok(),
        })
    }
}

struct Entry {
    mark: Mark,
    pids: Vec<u32>,
    asked: Instant,
    used: bool,
}
impl Entry {
    // An owner keeps writing to its journal. That does not change who owns it.
    fn holds(&self, mark: Mark) -> bool {
        self.mark == mark || (!self.pids.is_empty() && self.mark.locked == mark.locked)
    }
}

#[derive(Default)]
pub(super) struct Owners {
    files: HashMap<PathBuf, Entry>,
    processes: Vec<(u32, i64)>,
    due: Option<PathBuf>,
}
impl Owners {
    /// Start a poll. An agent that opens or closes invalidates every answer.
    pub(super) fn begin(&mut self, processes: &[AgentProcess], now: Instant) {
        let mut current: Vec<_> = processes
            .iter()
            .filter(|p| {
                matches!(
                    p.provider,
                    Provider::Codex | Provider::Antigravity | Provider::DeepSeek
                )
            })
            .map(|p| (p.pid, p.since))
            .collect();
        current.sort_unstable();
        if current != self.processes {
            self.files.clear();
            self.processes = current;
        }
        self.files
            .retain(|_, entry| std::mem::take(&mut entry.used));
        // Refresh a single expired answer per poll, the oldest one first.
        self.due = self
            .files
            .iter()
            .filter(|(_, e)| now.saturating_duration_since(e.asked) >= TTL)
            .min_by_key(|(_, e)| e.asked)
            .map(|(path, _)| path.clone());
    }

    /// Other processes that have this file open.
    pub(super) fn of(&mut self, path: &Path) -> &[u32] {
        self.lookup(path, Instant::now(), win::writers)
    }

    fn lookup(&mut self, path: &Path, now: Instant, ask: impl FnOnce(&File) -> Vec<u32>) -> &[u32] {
        let Some((file, mark)) = File::open(path)
            .ok()
            .and_then(|f| Mark::read(&f).map(|m| (f, m)))
        else {
            self.files.remove(path);
            return &[];
        };
        let due = self.due.take_if(|p| p == path).is_some();
        if due || !self.files.get(path).is_some_and(|e| e.holds(mark)) {
            let mut pids = ask(&file);
            // The handle used to ask is ours.
            pids.retain(|&pid| pid != std::process::id());
            self.files.insert(
                path.to_owned(),
                Entry {
                    mark,
                    pids,
                    asked: now,
                    used: true,
                },
            );
        }
        self.files.get_mut(path).map_or(&[], |entry| {
            entry.used = true;
            &entry.pids
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, fs, io::Write};

    fn agent(pid: u32, provider: Provider) -> AgentProcess {
        AgentProcess {
            pid,
            pane: 1,
            provider,
            since: 5,
        }
    }

    #[test]
    fn a_quiet_marker_is_asked_once_and_a_lock_or_a_new_agent_asks_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.lock");
        let holder = File::create(&path).unwrap();
        let (mut owners, count, now) = (Owners::default(), Cell::new(0), Instant::now());
        let mut poll = |agents: &[AgentProcess], pids: &[u32]| {
            owners.begin(agents, now);
            let found = owners
                .lookup(&path, now, |_| {
                    count.set(count.get() + 1);
                    [pids, &[std::process::id()]].concat()
                })
                .to_vec();
            (found, count.get())
        };
        let one = [agent(7, Provider::Codex)];
        for _ in 0..5 {
            assert_eq!(poll(&one, &[]), (vec![], 1));
        }
        // An existing empty marker taken by a resumed session.
        holder.lock().unwrap();
        for _ in 0..5 {
            assert_eq!(poll(&one, &[7]), (vec![7], 2));
        }
        holder.unlock().unwrap();
        assert_eq!(poll(&one, &[]), (vec![], 3));
        // Clients that never hold these markers do not matter.
        let other = [one[0], agent(8, Provider::Claude)];
        assert_eq!(poll(&other, &[]), (vec![], 3));
        let two = [one[0], agent(9, Provider::Codex)];
        assert_eq!(poll(&two, &[9]), (vec![9], 4));
    }

    #[test]
    fn writing_asks_again_only_while_nobody_owns_the_journal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rollout.jsonl");
        let mut file = File::create(&path).unwrap();
        let (mut owners, now) = (Owners::default(), Instant::now());
        assert!(owners.lookup(&path, now, |_| vec![]).is_empty());
        file.write_all(b"a\n").unwrap();
        assert_eq!(owners.lookup(&path, now, |_| vec![7]), [7]);
        file.write_all(b"b\n").unwrap();
        assert_eq!(owners.lookup(&path, now, |_| unreachable!()), [7]);
        drop(file);
        fs::remove_file(&path).unwrap();
        assert!(owners.lookup(&path, now, |_| unreachable!()).is_empty());
        assert!(owners.files.is_empty());
    }

    #[test]
    fn expired_answers_are_refreshed_one_per_poll_and_unused_ones_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<_> = (0..3).map(|i| dir.path().join(format!("{i}"))).collect();
        paths.iter().for_each(|p| fs::write(p, b"x").unwrap());
        let (mut owners, start) = (Owners::default(), Instant::now());
        let mut poll = |now: Instant, paths: &[PathBuf]| {
            owners.begin(&[], now);
            let mut asked = 0;
            for path in paths {
                owners.lookup(path, now, |_| {
                    asked += 1;
                    vec![7]
                });
            }
            (asked, owners.files.len())
        };
        assert_eq!(poll(start, &paths), (3, 3));
        assert_eq!(poll(start + TTL / 2, &paths), (0, 3));
        for _ in 0..3 {
            assert_eq!(poll(start + TTL, &paths), (1, 3));
        }
        assert_eq!(poll(start + TTL, &paths), (0, 3));
        assert_eq!(poll(start + TTL, &paths[..1]), (0, 3));
        assert_eq!(poll(start + TTL, &paths[..1]), (0, 1));
    }
}

#[cfg(test)]
#[test]
#[ignore = "read only, set NEXO_TEST_ROOTS to the shell PIDs of open panes"]
fn local_polls_find_the_same_sessions_with_less_work() {
    // Real processes and markers. Prints times and counts, never names or paths.
    use super::sources;
    let roots: HashMap<u32, u32> = std::env::var("NEXO_TEST_ROOTS")
        .unwrap()
        .split(',')
        .zip(1..)
        .map(|(pid, pane)| (pid.trim().parse().unwrap(), pane))
        .collect();
    let find = |owners: &mut Owners| {
        let start = Instant::now();
        let found = win::agents(&roots).unwrap();
        owners.begin(&found.agents, Instant::now());
        let mut list: Vec<_> = sources::find(&found.agents, owners)
            .into_iter()
            .map(|s| (s.process.pid, s.id))
            .collect();
        list.sort();
        (list, start.elapsed())
    };
    let mut kept = Owners::default();
    find(&mut kept);
    let mut times = Vec::new();
    for _ in 0..15 {
        std::thread::sleep(Duration::from_secs(1));
        times.push(find(&mut kept).1);
    }
    let cached = find(&mut kept).0;
    let (fresh, cost) = find(&mut Owners::default());
    times.sort();
    println!(
        "{} panes, {} sessions, {} files. Asking every time: {cost:?}. Remembering: median {:?}, max {:?}",
        roots.len(),
        fresh.len(),
        kept.files.len(),
        times[times.len() / 2],
        times[times.len() - 1]
    );
    assert_eq!(cached, fresh);
}
