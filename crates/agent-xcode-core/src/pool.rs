//! The pool of booted simulators `agent-xcode simulator` leases to gates:
//! the file it keeps under the user's cache directory, and what each command
//! decides from it. The effect crate reads the file under its lock, with the
//! clock and which holders still run, and does what these decide: it creates,
//! boots, resets, shuts down and deletes; nothing here runs `simctl`.

use serde::{Deserialize, Serialize};

/// How long a released device sits idle, booted, before it is shut down
/// and deleted, in seconds, when `release --idle` is not given: 10 minutes.
pub const IDLE_SECONDS: u64 = 600;

/// How long a lease waits for a device it created to finish booting
/// (`simctl bootstatus -b`), in seconds, when `lease --boot-within` is not
/// given: 5 minutes, room for a boot on a loaded host.
pub const BOOT_WITHIN: u64 = 300;

/// The pool: every device it holds, in the order they were created.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pool {
    pub devices: Vec<Device>,
}

/// One device of the pool, as the file and `simulator status` hold it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub udid: String,
    /// Its runtime's identifier, `com.apple.CoreSimulator.SimRuntime.iOS-…`.
    pub runtime: String,
    /// Its device type's identifier, `com.apple.CoreSimulator.SimDeviceType.…`.
    pub device_type: String,
    pub state: State,
    /// The process it is leased to, while booting or leased.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leased_by: Option<u32>,
    /// When it became idle or stale, in seconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_since: Option<u64>,
    /// How long it may sit idle before it is shut down and deleted, in
    /// seconds: the last release's `--idle`.
    pub idle_for: u64,
    /// The apps it listed when it was leased: its release uninstalls every
    /// other one.
    #[serde(default)]
    pub apps: Vec<String>,
}

/// Where a device of the pool is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Created for a lease, and booting: no other lease takes it.
    Booting,
    /// Handed to its holder, until it is released.
    Leased,
    /// Released and reset, booted: the next lease of its kind takes it.
    Idle,
    /// Its holder died before releasing it: a lease takes it once it is
    /// reset, as an idle one.
    Stale,
}

/// What a lease does with the pool: hand over an idle device, reset a stale
/// one first, or create one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lease {
    /// An idle device, reset at its release.
    Ready(String),
    /// A device whose holder died: reset it as a release would, from the
    /// apps it listed when it was leased.
    Reset { udid: String, apps: Vec<String> },
    /// No device of its kind is free: create one.
    Create,
}

impl Pool {
    /// The processes devices are leased to, for the effect crate to see
    /// which still run.
    pub fn holders(&self) -> Vec<u32> {
        let mut holders = Vec::new();
        for device in &self.devices {
            if let Some(holder) = device.leased_by
                && !holders.contains(&holder)
            {
                holders.push(holder);
            }
        }
        holders
    }

    /// Settles the pool at `now`, `dead` the holders that no longer run:
    /// a device leased to one becomes stale, idle from now; one booting for
    /// one is dropped, as is each idle or stale device whose idle time has
    /// passed. Answers the devices dropped, to shut down and delete.
    pub fn settle(&mut self, now: u64, dead: &[u32]) -> Vec<String> {
        let mut dropped = Vec::new();
        self.devices.retain_mut(|device| {
            let died = device
                .leased_by
                .is_some_and(|holder| dead.contains(&holder));
            if died && device.state == State::Leased {
                device.state = State::Stale;
                device.leased_by = None;
                device.idle_since = Some(now);
            }
            let due = device.due(now, dead);
            if due {
                dropped.push(device.udid.clone());
            }
            !due
        });
        dropped
    }

    /// A lease of a device of `runtime` and `device_type` to `holder`: an
    /// idle one first, then a stale one, each leased to `holder` at once so
    /// no other lease takes it; else `Create`, and the effect crate adds what
    /// it created with [`Pool::booting`].
    pub fn lease(&mut self, runtime: &str, device_type: &str, holder: u32) -> Lease {
        for wanted in [State::Idle, State::Stale] {
            let found = self.devices.iter_mut().find(|device| {
                device.state == wanted
                    && device.runtime == runtime
                    && device.device_type == device_type
            });
            if let Some(device) = found {
                device.state = State::Leased;
                device.leased_by = Some(holder);
                device.idle_since = None;
                return match wanted {
                    State::Idle => Lease::Ready(device.udid.clone()),
                    _ => Lease::Reset {
                        udid: device.udid.clone(),
                        apps: device.apps.clone(),
                    },
                };
            }
        }
        Lease::Create
    }

    /// Adds a device just created for `holder`, booting.
    pub fn booting(&mut self, udid: String, runtime: String, device_type: String, holder: u32) {
        self.devices.push(Device {
            udid,
            runtime,
            device_type,
            state: State::Booting,
            leased_by: Some(holder),
            idle_since: None,
            idle_for: IDLE_SECONDS,
            apps: Vec::new(),
        });
    }

    /// Records `udid` leased, booted and checked, with the apps it lists
    /// now; false when the pool no longer holds it.
    pub fn leased(&mut self, udid: &str, apps: Vec<String>) -> bool {
        match self.device(udid) {
            Some(device) => {
                device.state = State::Leased;
                device.apps = apps;
                true
            }
            None => false,
        }
    }

    /// The apps `udid` listed when it was leased, for its release to keep;
    /// none when the pool holds no lease of it.
    pub fn releasing(&self, udid: &str) -> Option<Vec<String>> {
        self.devices
            .iter()
            .find(|device| device.udid == udid && device.state == State::Leased)
            .map(|device| device.apps.clone())
    }

    /// Marks `udid`, reset, idle from `now` for `idle_for` seconds; false
    /// when the pool no longer holds it.
    pub fn release(&mut self, udid: &str, now: u64, idle_for: u64) -> bool {
        match self.device(udid) {
            Some(device) => {
                device.state = State::Idle;
                device.leased_by = None;
                device.idle_since = Some(now);
                device.idle_for = idle_for;
                true
            }
            None => false,
        }
    }

    /// Drops `udid` from the pool, a device that failed its check or its
    /// reset and is deleted.
    pub fn remove(&mut self, udid: &str) {
        self.devices.retain(|device| device.udid != udid);
    }

    /// The device `udid`, to change.
    fn device(&mut self, udid: &str) -> Option<&mut Device> {
        self.devices.iter_mut().find(|device| device.udid == udid)
    }
}

impl Device {
    /// Whether the pool drops this device at `now`, `dead` the holders that
    /// no longer run: booting for one of them, or idle or stale for longer
    /// than its idle time.
    fn due(&self, now: u64, dead: &[u32]) -> bool {
        match (self.state, self.idle_since) {
            (State::Booting, _) => self.leased_by.is_some_and(|holder| dead.contains(&holder)),
            (State::Idle | State::Stale, Some(since)) => since.saturating_add(self.idle_for) <= now,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNTIME: &str = "com.apple.CoreSimulator.SimRuntime.iOS-27-2";
    const IPHONE: &str = "com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro";

    /// A pool holding `udid`, leased to `holder` with the apps `apps`.
    fn leased(udid: &str, holder: u32, apps: &[&str]) -> Pool {
        let mut pool = Pool::default();
        pool.booting(udid.into(), RUNTIME.into(), IPHONE.into(), holder);
        pool.leased(udid, apps.iter().map(|app| String::from(*app)).collect());
        pool
    }

    #[test]
    fn two_leases_at_once_create_two_devices_and_a_released_one_is_leased_again() {
        let mut pool = Pool::default();
        assert_eq!(pool.lease(RUNTIME, IPHONE, 10), Lease::Create);
        pool.booting("A".into(), RUNTIME.into(), IPHONE.into(), 10);
        assert_eq!(pool.lease(RUNTIME, IPHONE, 11), Lease::Create);
        pool.booting("B".into(), RUNTIME.into(), IPHONE.into(), 11);
        assert!(pool.leased("A", vec![]));
        assert_eq!(pool.releasing("A"), Some(vec![]));
        assert!(pool.release("A", 100, 600));
        assert_eq!(pool.lease(RUNTIME, IPHONE, 12), Lease::Ready("A".into()));
        assert_eq!(
            pool.lease("com.apple.CoreSimulator.SimRuntime.iOS-26-0", IPHONE, 13),
            Lease::Create
        );
    }

    #[test]
    fn a_dead_holders_lease_is_reset_then_leased_again() {
        let mut pool = leased("A", 10, &["com.apple.mobilesafari"]);
        assert_eq!(pool.settle(100, &[10]), Vec::<String>::new());
        assert_eq!(pool.devices[0].state, State::Stale);
        assert_eq!(pool.holders(), Vec::<u32>::new());
        assert_eq!(
            pool.lease(RUNTIME, IPHONE, 11),
            Lease::Reset {
                udid: "A".into(),
                apps: vec!["com.apple.mobilesafari".into()]
            }
        );
        assert_eq!(pool.holders(), vec![11]);
    }

    #[test]
    fn a_device_idle_past_its_time_is_dropped_and_one_within_it_kept() {
        let mut pool = leased("A", 10, &[]);
        pool.release("A", 100, 5);
        assert_eq!(pool.settle(104, &[]), Vec::<String>::new());
        assert_eq!(pool.settle(105, &[]), vec![String::from("A")]);
        assert!(pool.devices.is_empty());
    }

    #[test]
    fn a_device_booting_for_a_dead_holder_is_dropped() {
        let mut pool = Pool::default();
        pool.booting("A".into(), RUNTIME.into(), IPHONE.into(), 10);
        assert_eq!(pool.settle(100, &[11]), Vec::<String>::new());
        assert_eq!(pool.settle(100, &[10]), vec![String::from("A")]);
    }

    #[test]
    fn only_a_leased_device_is_released() {
        let mut pool = leased("A", 10, &[]);
        assert_eq!(pool.releasing("B"), None);
        pool.release("A", 100, 600);
        assert_eq!(pool.releasing("A"), None);
    }
}
