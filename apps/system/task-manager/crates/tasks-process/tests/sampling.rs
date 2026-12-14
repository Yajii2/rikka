use std::collections::HashMap;
use std::time::{Duration, Instant};

use tasks_process::Processes;

const BUSY: Duration = Duration::from_millis(400);

#[test]
fn sample_lists_each_process_once() {
    let mut processes = Processes::new();

    let groups = processes.sample(&HashMap::new());

    let pids: Vec<i32> = groups
        .iter()
        .flat_map(|group| group.processes().map(|process| process.pid))
        .collect();
    let mut unique = pids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), pids.len(), "a process stands in one group");
    let own = std::process::id() as i32;
    let own_process = groups
        .iter()
        .flat_map(|group| group.processes())
        .find(|process| process.pid == own)
        .expect("this process is sampled");
    assert!(own_process.memory.is_some_and(|memory| memory > 0));
    assert!(own_process.threads >= 1);
}

#[test]
fn cpu_is_a_share_of_the_whole_machine() {
    let mut processes = Processes::new();
    let logical = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..logical {
            scope.spawn(|| {
                let started = Instant::now();
                while started.elapsed() < BUSY {
                    std::hint::spin_loop();
                }
            });
        }
    });

    let groups = processes.sample(&HashMap::new());

    for group in &groups {
        let total = group.totals().cpu;
        assert!(
            (0.0..=1.0).contains(&total),
            "{} uses {total}",
            group.leader().name
        );
        for process in group.processes() {
            assert!(
                (0.0..=1.0).contains(&process.cpu),
                "{} uses {}",
                process.name,
                process.cpu
            );
        }
    }
    let own = std::process::id() as i32;
    let own_process = groups
        .iter()
        .flat_map(|group| group.processes())
        .find(|process| process.pid == own)
        .expect("this process is sampled");
    assert!(own_process.cpu > 0.0, "busy threads show as usage");
}
