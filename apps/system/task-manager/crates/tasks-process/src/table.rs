use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::cpus;
use crate::desktop::Applications;
use crate::group::{self, Group, Member};
use crate::process::{self, Process};
use crate::stat::{self, Identity, Stat};
use crate::users::Users;

const SLOW_REFRESH: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug)]
struct Counter {
    value: u64,
    read_at: Instant,
}

impl Counter {
    fn read(value: u64) -> Self {
        Self {
            value,
            read_at: Instant::now(),
        }
    }

    fn per_second_since(self, earlier: Self) -> f32 {
        let seconds = self
            .read_at
            .saturating_duration_since(earlier.read_at)
            .as_secs_f32();
        if seconds <= 0.0 {
            return 0.0;
        }
        self.value.saturating_sub(earlier.value) as f32 / seconds
    }
}

#[derive(Debug)]
struct Sighting {
    pid: i32,
    stat: Stat,
    cpu_time: Counter,
}

impl Sighting {
    fn read(pid: i32) -> Option<Self> {
        let stat = Stat::read(pid)?;
        Some(Self {
            pid,
            cpu_time: Counter::read(stat.ticks),
            stat,
        })
    }
}

#[derive(Debug)]
struct Previous {
    start_time: u64,
    cpu_time: Counter,
    io: Option<Counter>,
    memory: Option<u64>,
    identity: Identity,
    refreshed_at: Instant,
}

#[derive(Debug)]
pub struct Processes {
    applications: Applications,
    users: Users,
    previous: HashMap<i32, Previous>,
    clock_ticks: f32,
}

impl Default for Processes {
    fn default() -> Self {
        Self::new()
    }
}

impl Processes {
    #[must_use]
    pub fn new() -> Self {
        let mut table = Self {
            applications: Applications::scan(),
            users: Users::default(),
            previous: HashMap::new(),
            clock_ticks: rustix::param::clock_ticks_per_second() as f32,
        };
        table.sample(&HashMap::new());
        table
    }

    pub fn sample(&mut self, gpu: &HashMap<i32, f32>) -> Vec<Group> {
        let capacity = self.clock_ticks * cpus::online() as f32;
        let sightings: Vec<Sighting> = pids().into_iter().filter_map(Sighting::read).collect();

        let mut previous = std::mem::take(&mut self.previous);
        let mut members = Vec::with_capacity(sightings.len());
        for Sighting {
            pid,
            stat,
            cpu_time,
        } in sightings
        {
            let known = previous
                .remove(&pid)
                .filter(|known| known.start_time == stat.start_time);
            let cpu = known.as_ref().map_or(0.0, |known| {
                share(cpu_time.per_second_since(known.cpu_time), capacity)
            });
            let last_io = known.as_ref().and_then(|known| known.io);
            let fresh = known.filter(|known| known.refreshed_at.elapsed() < SLOW_REFRESH);
            let (identity, memory, refreshed_at, io_readable) = match fresh {
                Some(known) => (
                    known.identity,
                    known.memory,
                    known.refreshed_at,
                    known.io.is_some(),
                ),
                None => {
                    let Some(identity) = Identity::read(pid) else {
                        continue;
                    };
                    let memory = identity.footprint(pid);
                    (identity, memory, Instant::now(), true)
                }
            };
            let io = io_readable
                .then(|| stat::io(pid))
                .flatten()
                .map(Counter::read);
            let disk = match (io, last_io) {
                (Some(io), Some(last)) => io.per_second_since(last),
                _ => 0.0,
            };

            let kernel = identity.is_kernel();
            let application = (!kernel)
                .then(|| self.applications.name(&identity.program))
                .flatten();
            let name = application.map_or_else(|| name(pid, &stat, &identity), str::to_owned);
            members.push(Member {
                system: kernel || identity.uid == 0,
                application: application.is_some(),
                process: Process {
                    pid,
                    start_time: stat.start_time,
                    parent: stat.parent,
                    search_text: process::search_text(&name, &identity.command),
                    name,
                    user: self.users.name(identity.uid),
                    state: stat.state,
                    cpu,
                    memory,
                    disk,
                    gpu: gpu.get(&pid).copied().unwrap_or_default(),
                    threads: stat.threads,
                    command: identity.command.clone(),
                },
                program: identity.program.clone(),
            });
            self.previous.insert(
                pid,
                Previous {
                    start_time: stat.start_time,
                    cpu_time,
                    io,
                    memory,
                    identity,
                    refreshed_at,
                },
            );
        }
        group::assemble(members)
    }
}

fn share(ticks_per_second: f32, capacity: f32) -> f32 {
    (ticks_per_second / capacity).clamp(0.0, 1.0)
}

fn name(pid: i32, stat: &Stat, identity: &Identity) -> String {
    if !stat.comm.is_empty() {
        return stat.comm.clone();
    }
    if !identity.program.is_empty() {
        return identity.program.clone();
    }
    pid.to_string()
}

fn pids() -> Vec<i32> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok()?.parse().ok())
        .collect()
}
