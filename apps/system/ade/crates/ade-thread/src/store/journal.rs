use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::Arc;

use super::format::{
    BLOBS, Growth, JOURNAL, Line, StoredTurn, encode_line, restored, stored, write_blob,
};
use super::writer::{Progress, Sketch, settled_count};
use crate::journal::{Journal, Placement};
use crate::thread::Thread;
use crate::turn::{Brief, Turn};

pub(super) fn rewritten(
    at: &Path,
    thread: &Thread,
    progress: &mut Progress,
    journal: &Arc<Journal>,
) -> std::io::Result<()> {
    let blobs = at.join(BLOBS);
    let turns = thread.all_turns();
    let settled_turns = settled_count(thread);

    let mut body = Vec::new();
    let mut count = 0usize;
    let mut placements = Vec::with_capacity(settled_turns);
    for (index, turn) in turns[..settled_turns].iter().enumerate() {
        let line = line_of(turn, &blobs, journal)?;
        placements.push(Placement {
            index,
            at: body.len() as u64,
            len: line.len() as u32 - 1,
        });
        count += line.len();
        body.extend_from_slice(&line);
    }
    let mut unsettled = None;
    if let Some(running) = turns.get(settled_turns) {
        let line = encode_line(&Line::Running(stored(running, &blobs)?))?;
        unsettled = Some((Sketch::of(running), line.len()));
        body.extend_from_slice(&line);
    }

    write_blob(&at.join(JOURNAL), &body)?;

    progress.committed = count;
    progress.journal = body.len();
    progress.settle_running();
    if let Some((sketch, bytes)) = unsettled {
        progress.sketched(sketch, true, bytes);
    }
    for (turn, placement) in turns[..settled_turns].iter().zip(&placements) {
        turn.settled_at(journal, *placement);
    }
    journal.note(placements);
    Ok(())
}

pub(super) fn appended(
    at: &Path,
    lines: &[(Option<&Arc<Turn>>, Vec<u8>)],
    progress: &mut Progress,
    journal: &Arc<Journal>,
    durable: bool,
) -> std::io::Result<()> {
    let mut body = Vec::new();
    let mut count = 0usize;
    let mut placed_turns = Vec::new();
    for (turn, line) in lines {
        if let Some(turn) = turn {
            count += line.len();
            placed_turns.push((
                *turn,
                Placement {
                    index: progress.turns + placed_turns.len(),
                    at: (progress.journal + body.len()) as u64,
                    len: line.len() as u32 - 1,
                },
            ));
        }
        body.extend_from_slice(line);
    }

    let mut journal_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(at.join(JOURNAL))?;
    journal_file.write_all(&body)?;
    if durable {
        journal_file.sync_data()?;
    }

    progress.committed += count;
    progress.journal += body.len();
    for (turn, placement) in placed_turns {
        turn.settled_at(journal, placement);
    }
    Ok(())
}

pub(super) fn line_of(
    turn: &Turn,
    blobs: &Path,
    journal: &Arc<Journal>,
) -> std::io::Result<Vec<u8>> {
    if let Some((offset, placement)) = turn.written_at()
        && Arc::ptr_eq(&offset, journal)
        && let Some(mut line) = offset.line(placement, turn.speaker(), turn.at())
    {
        line.push(b'\n');
        return Ok(line);
    }
    encode_line(&Line::Turn(stored(turn, blobs)?))
}

pub(super) struct Reading {
    pub(super) turns: Vec<Arc<Turn>>,
    pub(super) journal: Arc<Journal>,
    pub(super) extent: Option<Extent>,
}

pub(super) struct Extent {
    pub(super) settled: usize,
    pub(super) committed: usize,
    pub(super) length: usize,
}

pub(super) fn read_journal(at: &Path) -> std::io::Result<Reading> {
    let journal = Journal::open(at);
    let file = match std::fs::File::open(at.join(JOURNAL)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Reading {
                turns: Vec::new(),
                journal,
                extent: Some(Extent {
                    settled: 0,
                    committed: 0,
                    length: 0,
                }),
            });
        }
        Err(error) => return Err(error),
    };
    let length = file.metadata()?.len();

    let mut committed = 0_usize;
    let mut turns: Vec<Arc<Turn>> = Vec::new();
    let mut running: Option<Unsettled> = None;
    let mut placements: Vec<Placement> = Vec::new();
    let mut offset = 0_u64;
    for line in BufReader::new(file).split(b'\n') {
        let line = line?;
        let placement = Placement {
            index: turns.len(),
            at: offset,
            len: line.len() as u32,
        };
        offset += line.len() as u64 + 1;
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Line>(&line) {
            Ok(Line::Turn(entry)) => {
                running = None;
                committed += line.len() + 1;
                placements.push(placement);
                turns.push(Arc::new(restore_turn(entry, &journal, placement)));
            }
            Ok(Line::Running(entry)) => {
                running = Some(Unsettled {
                    turn: entry,
                    torn: false,
                });
            }
            Ok(Line::Grown(growth)) => {
                if let Some(unsettled) = &mut running {
                    unsettled.grow(growth, at);
                }
            }
            Ok(Line::Shed) => running = None,
            Err(error) => {
                tracing::warn!("{}: skipping truncated journal line: {error}", at.display());
                if let Some(unsettled) = &mut running {
                    unsettled.torn = true;
                }
            }
        }
    }
    let extent = (offset == length).then_some(Extent {
        settled: placements.len(),
        committed,
        length: offset as usize,
    });
    if let Some(Unsettled { turn, .. }) = running {
        let (speaker, when) = (turn.speaker, turn.at);
        let body = restored(turn, &at.join(BLOBS));
        turns.push(Arc::new(Turn::from_body(speaker, when, body)));
    }
    journal.note(placements);
    Ok(Reading {
        turns,
        journal,
        extent,
    })
}

struct Unsettled {
    turn: StoredTurn,
    torn: bool,
}

impl Unsettled {
    fn grow(&mut self, growth: Growth, at: &Path) {
        if self.torn {
            return;
        }
        if !self.turn.grow(growth) {
            tracing::warn!(
                "{}: running turn ends before a growth that continues it",
                at.display()
            );
            self.torn = true;
        }
    }
}

fn restore_turn(entry: StoredTurn, journal: &Arc<Journal>, placement: Placement) -> Turn {
    let brief = Brief::new(
        !entry.text.trim().is_empty(),
        &entry.model,
        &entry.rounds,
        entry.instructions.is_some(),
        &entry.connected,
    );
    Turn::read(entry.speaker, entry.at, brief, journal, placement)
}
