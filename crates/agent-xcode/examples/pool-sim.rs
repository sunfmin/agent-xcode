//! A seeded simulation of the simulator pool: `truefit sim` runs it
//! (tests/sim), and each line it prints is a step of models/Pool.tla.
//!
//! Two gates lease and release devices through the pool's own code
//! (`agent_xcode_core::pool`), each call one hold of the pool's lock, as
//! `agent_xcode_service::simulator` makes them. Between any two, the seed
//! chooses who goes next, which gate or command dies, when time passes, and
//! what a newer agent-xcode does, which keeps devices in a state this one does
//! not know. No `simctl` runs: what a command does to its device between two
//! holds of the lock is the time between two steps.

use std::panic::{AssertUnwindSafe, catch_unwind};

use agent_xcode_core::pool::{Device, Kind, Lease, Pool, State};
use serde_json::{Value, json};

/// The steps of one seed.
const STEPS: u64 = 80;
/// The devices at once and the gates: `Devices` and `Gates` of models/Pool.tla.
const DEVICES: usize = 3;
const GATES: usize = 2;
/// The kinds a lease asks for, the first the default.
const KINDS: [&str; 3] = ["iphone", "max", "ipad"];
/// How long a device released stays, in the simulation's seconds.
const IDLE: u64 = 5;
/// The newer agent-xcode's process, which never dies, as the model names it.
const NEWER: u32 = 9;

/// What the pool promises (truefit.toml), by the model's properties.
const ONE_IDLE: &str = "pool-one-idle";
const NEWER_LEFT: &str = "pool-newer-state-left";

/// What a gate's command is doing.
#[derive(Clone, Copy, PartialEq)]
enum Doing {
    Leasing,
    Releasing,
}

/// A gate, and the command it runs, if any: each its process while it runs.
#[derive(Clone, Default)]
struct Gate {
    pid: Option<u32>,
    command: Option<(u32, Doing)>,
    /// The device it leased, or its command works on.
    at: Option<String>,
}

#[derive(Clone)]
struct Sim {
    random: u64,
    now: u64,
    pool: Pool,
    gates: [Gate; GATES],
    /// Each process begun, by the model's number for it: a gate's, 1 or 2; its
    /// command's, 3 or 4.
    processes: Vec<usize>,
    /// The device in each of the model's places.
    places: [Option<String>; DEVICES],
    made: u32,
}

fn main() {
    let seed = std::env::args().nth(1).expect("a seed");
    let random = seed.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let mut sim = Sim {
        random,
        now: 100,
        pool: Pool::default(),
        gates: Default::default(),
        processes: Vec::new(),
        places: Default::default(),
        made: 0,
    };
    for step in 1..=STEPS {
        let before = sim.clone();
        let Ok(event) = catch_unwind(AssertUnwindSafe(|| sim.step())) else {
            println!(
                "{}",
                json!({"verdict": "fail", "invariant": "panic", "step": step})
            );
            return;
        };
        let checks = [
            (ONE_IDLE, sim.one_idle(&before)),
            (NEWER_LEFT, sim.newer_left(&before, &event)),
        ];
        let checked: Vec<&str> = checks
            .iter()
            .filter(|(_, held)| held.is_some())
            .map(|(name, _)| *name)
            .collect();
        println!(
            "{}",
            json!({"step": step, "event": event, "state": sim.state(), "checked": checked})
        );
        if let Some((broken, _)) = checks.iter().find(|(_, held)| *held == Some(false)) {
            println!(
                "{}",
                json!({"verdict": "fail", "invariant": broken, "step": step})
            );
            return;
        }
    }
    println!("{}", json!({"verdict": "pass"}));
}

/// Whether `device` is booted with no holder.
fn free(device: &Device) -> bool {
    matches!(device.state, State::Idle | State::Stale)
}

fn kind(name: &str) -> Kind {
    Kind {
        runtime: "ios".into(),
        device_type: name.into(),
    }
}

impl Sim {
    /// A number below `bound`, from the seed (splitmix64).
    fn below(&mut self, bound: usize) -> usize {
        self.random = self.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.random;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % bound as u64) as usize
    }

    /// One event the seed chooses, of those that can happen now: its name.
    fn step(&mut self) -> String {
        loop {
            let g = self.below(GATES);
            let happened = match self.below(12) {
                0..=2 => self.take(g),
                3 | 4 => self.leased(g),
                5 | 6 => self.release(g),
                7 => self.discard(g),
                8 => self.dies(g),
                9 => {
                    self.now += 1 + self.below(3) as u64;
                    Some("time passes".into())
                }
                10 => {
                    let dead = self.dead();
                    self.pool.settle(self.now, &dead, Some(&kind(KINDS[0])));
                    Some("reap".into())
                }
                _ => self.newer(),
            };
            if let Some(event) = happened {
                for place in &mut self.places {
                    let in_use = |udid: &String| {
                        self.pool.devices.iter().any(|d| d.udid == *udid)
                            || self.gates.iter().any(|gate| gate.at.as_ref() == Some(udid))
                    };
                    if !place.as_ref().is_some_and(in_use) {
                        *place = None;
                    }
                }
                return event;
            }
        }
    }

    /// Begins a process the model numbers `number`: its pid, never one used.
    fn begin(&mut self, number: usize) -> u32 {
        self.processes.push(number);
        1000 + self.processes.len() as u32
    }

    /// The pool's holders that no longer run.
    fn dead(&self) -> Vec<u32> {
        let runs = |pid: &u32| {
            *pid == NEWER
                || self.gates.iter().any(|gate| {
                    gate.pid == Some(*pid)
                        || gate.command.is_some_and(|(command, _)| command == *pid)
                })
        };
        let mut holders = self.pool.holders();
        holders.retain(|pid| !runs(pid));
        holders
    }

    /// The gate `g`, a new one in place of one that died, runs `lease`: its
    /// first hold of the lock (`take`). Not when the model has no place for
    /// the device it would create.
    fn take(&mut self, g: usize) -> Option<String> {
        if self.gates[g].command.is_some() || self.gates[g].at.is_some() {
            return None;
        }
        let asked = KINDS[self.below(KINDS.len())];
        let before = self.clone();
        let dead = self.dead();
        let command = self.begin(g + 1 + GATES);
        self.pool.expire(self.now, &dead);
        let udid = match self.pool.lease(&kind(asked), command) {
            Lease::Ready(udid) | Lease::Boot(udid) | Lease::Reset { udid, .. } => udid,
            Lease::Create(_) => {
                let Some(place) = self.places.iter().position(Option::is_none) else {
                    *self = Sim {
                        random: self.random,
                        ..before
                    };
                    return None;
                };
                self.made += 1;
                let udid = format!("device-{}", self.made);
                self.places[place] = Some(udid.clone());
                self.pool.booting(udid.clone(), &kind(asked), command);
                udid
            }
        };
        self.pool.keep_one(Some(&kind(KINDS[0])));
        if self.gates[g].pid.is_none() {
            self.gates[g].pid = Some(self.begin(g + 1));
        }
        self.gates[g].command = Some((command, Doing::Leasing));
        self.gates[g].at = Some(udid);
        Some(format!("gate {} leases {asked}", g + 1))
    }

    /// The command of the gate `g`, which must be `doing`, makes its last hold
    /// of the lock and ends: its process and its device.
    fn ends(&mut self, g: usize, doing: &[Doing]) -> Option<(u32, String)> {
        let (command, _) = self.gates[g]
            .command
            .filter(|(_, does)| doing.contains(does))?;
        self.gates[g].command = None;
        Some((command, self.gates[g].at.take()?))
    }

    /// The lease of the gate `g` hands its device over.
    fn leased(&mut self, g: usize) -> Option<String> {
        // The gate's pid, or the one it had when it died.
        let last = self.processes.iter().rposition(|number| *number == g + 1);
        let (command, udid) = self.ends(g, &[Doing::Leasing])?;
        let holder = 1001 + last? as u32;
        if self.pool.leased(&udid, command, holder, vec![]) && self.gates[g].pid.is_some() {
            self.gates[g].at = Some(udid);
        }
        Some(format!("gate {} leased", g + 1))
    }

    /// The gate `g` runs `release`, or the one it runs marks the device.
    fn release(&mut self, g: usize) -> Option<String> {
        let likely = kind(KINDS[0]);
        if let Some((command, udid)) = self.ends(g, &[Doing::Releasing]) {
            let off = self.below(3) == 0;
            self.pool
                .release(&udid, command, self.now, IDLE, off, Some(&likely));
            return Some(format!("gate {} released, off {off}", g + 1));
        }
        if self.gates[g].command.is_some() || self.gates[g].pid.is_none() {
            return None;
        }
        let udid = self.gates[g].at.clone()?;
        let dead = self.dead();
        let command = self.begin(g + 1 + GATES);
        self.pool.settle(self.now, &dead, Some(&likely));
        match self.pool.releasing(&udid, command) {
            Some(_) => self.gates[g].command = Some((command, Doing::Releasing)),
            None => self.gates[g].at = None,
        }
        Some(format!("gate {} releases", g + 1))
    }

    /// The device of the gate `g`'s command fails its check or its reset.
    fn discard(&mut self, g: usize) -> Option<String> {
        let (command, udid) = self.ends(g, &[Doing::Leasing, Doing::Releasing])?;
        self.pool.remove(&udid, command);
        Some(format!("gate {} discards", g + 1))
    }

    /// The gate `g` dies, its command going on, or its command does.
    fn dies(&mut self, g: usize) -> Option<String> {
        let command = self.below(2) == 0;
        let gate = &mut self.gates[g];
        if command {
            gate.command.take()?;
            gate.at = None;
            return Some(format!("the command of gate {} dies", g + 1));
        }
        gate.pid.take()?;
        if gate.command.is_none() {
            gate.at = None;
        }
        Some(format!("gate {} dies", g + 1))
    }

    /// A newer agent-xcode takes a free device or one in its own state, or
    /// puts one it took into that state, or releases it.
    fn newer(&mut self) -> Option<String> {
        if self.pool.devices.is_empty() {
            return None;
        }
        let chosen = self.below(self.pool.devices.len());
        let keeps = self.below(3) > 0;
        let device = &mut self.pool.devices[chosen];
        if matches!(device.state, State::Off | State::Newer(_)) || free(device) {
            device.state = State::Leased;
            device.leased_by = Some(NEWER);
            device.idle_since = None;
            return Some("newer takes".into());
        }
        if device.leased_by != Some(NEWER) {
            return None;
        }
        if keeps {
            device.state = State::Newer("hibernating".into());
            device.leased_by = None;
            device.idle_since = Some(self.now);
            return Some("newer keeps".into());
        }
        let udid = device.udid.clone();
        self.pool
            .release(&udid, NEWER, self.now, IDLE, false, Some(&kind(KINDS[0])));
        Some("newer releases".into())
    }

    /// Whether `device`'s time has passed.
    fn late(&self, device: &Device) -> bool {
        device
            .idle_since
            .is_some_and(|since| since + device.idle_for <= self.now)
    }

    /// `PoolOneIdle` of the model over the step from `before`: none when no
    /// device is free after it.
    fn one_idle(&self, before: &Sim) -> Option<bool> {
        let default = |device: &Device| device.device_type == KINDS[0];
        let mut kept = self.pool.devices.iter().filter(|device| free(device));
        let first = kept.next()?;
        let dead = before.dead();
        let dropped_default = before.pool.devices.iter().any(|device| {
            let left = device.state == State::Leased
                && device
                    .leased_by
                    .is_some_and(|holder| dead.contains(&holder));
            default(device)
                && ((free(device) && !before.late(device)) || left)
                && !self.pool.devices.iter().any(|d| d.udid == device.udid)
        });
        Some(kept.next().is_none() && (default(first) || !dropped_default))
    }

    /// `PoolNewerStateLeft` of the model over the step from `before`: none
    /// when no device was in a newer state, or the newer agent-xcode took it.
    fn newer_left(&self, before: &Sim, event: &str) -> Option<bool> {
        let mut newer = before
            .pool
            .devices
            .iter()
            .filter(|device| matches!(device.state, State::Newer(_)))
            .peekable();
        if event.starts_with("newer") {
            return None;
        }
        newer.peek()?;
        Some(newer.all(|device| self.pool.devices.contains(device)))
    }

    /// The state as the model's variables.
    fn state(&self) -> Value {
        let place = |udid: &String| {
            let place = self.places.iter().position(|p| p.as_ref() == Some(udid));
            place.map_or(0, |place| place + 1)
        };
        let number = |pid: u32| match pid {
            NEWER => NEWER as usize,
            pid => self.processes[pid as usize - 1001],
        };
        let pool: Vec<Value> = self
            .places
            .iter()
            .map(|udid| {
                let found = self
                    .pool
                    .devices
                    .iter()
                    .find(|d| Some(&d.udid) == udid.as_ref());
                let Some(device) = found else {
                    return json!({"state": "none", "kind": "none", "by": 0, "late": false});
                };
                let state = match &device.state {
                    State::Newer(_) => json!("newer"),
                    known => json!(known),
                };
                json!({
                    "state": state,
                    "kind": device.device_type,
                    "by": device.leased_by.map_or(0, number),
                    "late": self.late(device),
                })
            })
            .collect();
        let doing = |gate: &Gate| match gate.command {
            None => "",
            Some((_, Doing::Leasing)) => "leasing",
            Some((_, Doing::Releasing)) => "releasing",
        };
        json!({
            "pool": pool,
            "alive": self.gates.each_ref().map(|gate| gate.pid.is_some()),
            "command": self.gates.each_ref().map(doing),
            "at": self.gates.each_ref().map(|gate| gate.at.as_ref().map_or(0, place)),
        })
    }
}
