// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Durable journal, checkpoint and replay.

use crate::index::Index;
use crate::kernel::{link, sha, Command, Entry, State, World};
use crate::spec::WorldSpec;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub schema: String,
    pub spec_sha256: String,
    pub seq: u64,
    pub chain: String,
    pub state_sha256: String,
    pub state: State,
}

const CHECKPOINT: &str = "poie.iccr3-checkpoint/1";

fn spec_sha(spec: &WorldSpec) -> String {
    sha(crate::kernel::canonical(spec).as_bytes())
}

impl Checkpoint {
    pub fn of(world: &World) -> Checkpoint {
        Checkpoint {
            schema: CHECKPOINT.into(),
            spec_sha256: spec_sha(&world.spec),
            seq: world.seq,
            chain: world.chain.clone(),
            state_sha256: world.state.digest(),
            state: world.state.clone(),
        }
    }

    pub fn resume(self, spec: WorldSpec) -> Result<World, String> {
        spec.validate()?;
        if self.schema != CHECKPOINT || self.spec_sha256 != spec_sha(&spec) {
            return Err("checkpoint belongs to another world".into());
        }
        if self.state.digest() != self.state_sha256 {
            return Err("checkpoint state was altered".into());
        }
        let mut state = self.state;
        state.index = Index::of(&state, &spec);
        let world = World { spec: Arc::new(spec), state, seq: self.seq, chain: self.chain };
        match crate::invariants::audit(&world).first() {
            None => Ok(world),
            Some(v) => Err(format!("checkpoint violates {:?}: {}", v.invariant, v.detail)),
        }
    }
}

/// Re-execute commands from the initial state, comparing every recorded event.
pub fn replay(spec: WorldSpec, entries: &[Entry]) -> Result<World, String> {
    let mut world = World::new(spec)?;
    for entry in entries {
        let got = world.apply(entry.command.clone()).map_err(|e| format!("entry {}: rejected: {e}", entry.seq))?;
        if got != *entry {
            return Err(format!("entry {}: replay diverged", entry.seq));
        }
    }
    Ok(world)
}

/// Accept a certificate (world, journal, checkpoint) only by re-executing it.
/// `trusted` is the digest of the world the *verifier* is asking about: a
/// journal can be perfectly consistent with premises somebody rewrote.
pub fn verify(trusted: &str, spec: WorldSpec, entries: &[Entry], checkpoint: &Checkpoint) -> Result<World, String> {
    if spec_sha(&spec) != trusted {
        return Err("certificate is about another world".into());
    }
    let world = replay(spec, entries)?;
    if Checkpoint::of(&world) != *checkpoint {
        return Err("checkpoint is not the result of the journal".into());
    }
    Ok(world)
}

#[derive(Debug, PartialEq)]
pub enum Delivery {
    Applied(Entry),
    /// This sequence number was already committed; nothing was executed.
    Duplicate,
}

/// Write-ahead world: a command is durable before it is acknowledged.
pub struct DurableWorld {
    pub world: World,
    file: File,
}

impl DurableWorld {
    /// Create or recover. A torn final line (crash mid-write) is discarded;
    /// any other damage is refused.
    pub fn open(path: &Path, spec: WorldSpec) -> Result<DurableWorld, String> {
        let io = |e: std::io::Error| e.to_string();
        let mut file = OpenOptions::new().read(true).append(true).create(true).open(path).map_err(io)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(io)?;
        let durable = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        if durable < bytes.len() {
            file.set_len(durable as u64).map_err(io)?;
        }
        let text = std::str::from_utf8(&bytes[..durable]).map_err(|e| e.to_string())?;
        let mut chain = spec_sha(&spec);
        let mut entries: Vec<Entry> = vec![];
        for line in text.lines() {
            let e: Entry = serde_json::from_str(line).map_err(|e| format!("journal is damaged: {e}"))?;
            if link(&chain, e.seq, &e.command, &e.events) != e.chain {
                return Err(format!("journal chain is broken at entry {}", e.seq));
            }
            chain = e.chain.clone();
            entries.push(e);
        }
        Ok(DurableWorld { world: replay(spec, &entries)?, file })
    }

    /// `seq` identifies the request, so redelivery cannot create an asset twice.
    pub fn submit(&mut self, seq: u64, command: Command) -> Result<Delivery, String> {
        if seq <= self.world.seq {
            return Ok(Delivery::Duplicate);
        }
        if seq != self.world.seq + 1 {
            return Err(format!("expected sequence {}, got {seq}", self.world.seq + 1));
        }
        let mut next = self.world.clone();
        let entry = next.apply(command)?;
        let mut line = serde_json::to_string(&entry).map_err(|e| e.to_string())?;
        line.push('\n');
        self.file.write_all(line.as_bytes()).and_then(|_| self.file.sync_data()).map_err(|e| e.to_string())?;
        self.world = next;
        Ok(Delivery::Applied(entry))
    }
}
