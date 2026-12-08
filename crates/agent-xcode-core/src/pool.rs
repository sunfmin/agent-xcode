//! The pool of booted simulators `agent-xcode simulator` leases to gates:
//! the file it keeps under the user's cache directory, and what each command
//! decides from it. The effect crate reads the file under its lock, with the
//! clock and which holders still run, and does what these decide: it creates,
//! boots, resets, shuts down and deletes; nothing here runs `simctl`.

use serde::{Deserialize, Serialize};

/// How long a released device sits idle, booted, before it is shut down
/// and deleted, in seconds, when `release --idle` is not given: 10 minutes.
pub const IDLE_SECONDS: u64 = 600;

/// How long `store shots` keeps the devices of its displays shut down
/// after their release (`release --off`), in seconds: a week, so one a
/// promotion leases a few times a day is booted again rather than made anew,
/// and one no longer leased gives back its disk.
pub const OFF_SECONDS: u64 = 7 * 86_400;

/// How long a lease waits for a device it created to finish booting
/// (`simctl bootstatus -b`), in seconds, when `lease --boot-within` is not
/// given: 5 minutes, room for a boot on a loaded host.
pub const BOOT_WITHIN: u64 = 300;

/// What the name of every device the pool creates starts with, its holder
/// after it.
const NAMED: &str = "agent-xcode pool ";

/// The name of a device created for `holder`.
pub fn name(holder: u32) -> String {
    format!("{NAMED}{holder}")
}

/// The holder a device named `name` was created for; none when the pool
/// did not name it.
fn named_for(name: &str) -> Option<u32> {
    let holder = name.strip_prefix(NAMED)?.parse().ok()?;
    (self::name(holder) == name).then_some(holder)
}

/// The pool: every device it holds, in the order they were created.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pool {
    pub devices: Vec<Device>,
}

/// What a lease asks for: a runtime and a device type, each by its
/// identifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    pub runtime: String,
    pub device_type: String,
}

/// One device of the pool, as the file and `simulator status` hold it. Every
/// agent-xcode of the user reads the file, older ones too: a field added here
/// has a default, and none is removed or given another meaning
/// (docs/adr/0020-one-simulator-pool-for-every-version.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub udid: String,
    /// Its runtime's identifier, `com.apple.CoreSimulator.SimRuntime.iOS-…`.
    pub runtime: String,
    /// Its device type's identifier, `com.apple.CoreSimulator.SimDeviceType.…`.
    pub device_type: String,
    pub state: State,
    /// The process it is leased to, while booting or leased: the `lease` or
    /// the `release` at work on it, between the two its holder. So a device is
    /// never free while a command still changes it, whoever died meanwhile.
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Released and reset, then shut down and kept: the next lease of its
    /// kind boots it again, cheaper than a new device's first boot.
    Off,
    /// A state a newer agent-xcode wrote, kept as its word: the device is
    /// that one's, never leased, changed or dropped here.
    #[serde(untagged)]
    Newer(String),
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
    /// A device of its kind kept shut down: boot it.
    Boot(String),
    /// No device of its kind is free or kept: create one, once these are shut down
    /// and deleted, the free devices of other kinds, dropped from the pool.
    Create(Vec<String>),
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

    /// Of the devices `simctl` lists, each `(udid, name)`, those the pool
    /// named and does not hold, each with the holder in its name: lost when
    /// a lease died between creating one and recording it, or `simctl` failed
    /// to delete one dropped. Each is to delete once that holder is gone.
    pub fn lost(&self, listed: Vec<(String, String)>) -> Vec<(String, u32)> {
        let mut lost = Vec::new();
        for (udid, name) in listed {
            if let Some(holder) = named_for(&name)
                && !self.devices.iter().any(|device| device.udid == udid)
            {
                lost.push((udid, holder));
            }
        }
        lost
    }

    /// Settles the pool: [`Pool::expire`], then [`Pool::keep_one`]. Answers
    /// the devices dropped, to shut down and delete.
    pub fn settle(&mut self, now: u64, dead: &[u32], likely: Option<&Kind>) -> Vec<String> {
        let mut dropped = self.expire(now, dead);
        dropped.extend(self.keep_one(likely));
        dropped
    }

    /// Frees and drops what is due at `now`, `dead` the holders that no
    /// longer run: a device leased to one becomes stale, idle from now; one
    /// booting for one is dropped, as is each idle, stale or off device whose
    /// idle time has passed. Answers the devices dropped. A lease looks for its
    /// device between this and [`Pool::keep_one`], so it takes one of its own
    /// kind before the pool drops all but the likely one.
    pub fn expire(&mut self, now: u64, dead: &[u32]) -> Vec<String> {
        for device in &mut self.devices {
            let died = device
                .leased_by
                .is_some_and(|holder| dead.contains(&holder));
            if died && device.state == State::Leased {
                device.state = State::Stale;
                device.leased_by = None;
                device.idle_since = Some(now);
            }
        }
        self.drop_where(|device| device.due(now, dead))
    }

    /// Of the devices free, idle or stale, one stays booted, the one the next
    /// lease most likely takes: of the kind `likely` before any other, then
    /// the last one freed. Answers the others, dropped.
    pub fn keep_one(&mut self, likely: Option<&Kind>) -> Vec<String> {
        // A loop, not `filter` and `max_by_key`: Flux panics on those two.
        let mut kept: Option<&Device> = None;
        for device in &self.devices {
            let rank = device.rank(likely);
            if device.free() && kept.is_none_or(|kept| kept.rank(likely) <= rank) {
                kept = Some(device);
            }
        }
        let kept = kept.map(|device| device.udid.clone());
        self.drop_where(|device| device.free() && Some(&device.udid) != kept.as_ref())
    }

    /// A lease of a device of `kind` by the process `command`: an idle one
    /// first, then a stale one, then one kept off, each leased to `command` at
    /// once so no other lease takes it, until [`Pool::leased`] hands it over;
    /// else `Create`, and the effect crate adds what it created with
    /// [`Pool::booting`].
    pub fn lease(&mut self, kind: &Kind, command: u32) -> Lease {
        for wanted in [State::Idle, State::Stale, State::Off] {
            let found = self
                .devices
                .iter_mut()
                .find(|device| device.state == wanted && device.is(kind));
            if let Some(device) = found {
                device.state = State::Leased;
                device.leased_by = Some(command);
                device.idle_since = None;
                return match wanted {
                    State::Idle => Lease::Ready(device.udid.clone()),
                    State::Off => Lease::Boot(device.udid.clone()),
                    _ => Lease::Reset {
                        udid: device.udid.clone(),
                        apps: device.apps.clone(),
                    },
                };
            }
        }
        Lease::Create(self.drop_where(Device::free))
    }

    /// Adds a device the lease `command` just created, booting.
    pub fn booting(&mut self, udid: String, kind: &Kind, command: u32) {
        self.devices.push(Device {
            udid,
            runtime: kind.runtime.clone(),
            device_type: kind.device_type.clone(),
            state: State::Booting,
            leased_by: Some(command),
            idle_since: None,
            idle_for: IDLE_SECONDS,
            apps: Vec::new(),
        });
    }

    /// Hands `udid`, booted and checked by the lease `command`, to `holder`,
    /// with the apps it lists now; false, and nothing changed, when `command`
    /// no longer holds it.
    pub fn leased(&mut self, udid: &str, command: u32, holder: u32, apps: Vec<String>) -> bool {
        match self.held(udid, command) {
            Some(device) => {
                device.state = State::Leased;
                device.leased_by = Some(holder);
                device.apps = apps;
                true
            }
            None => false,
        }
    }

    /// Takes `udid` over from its holder for the release `command`, which
    /// resets it: the apps it listed when it was leased, for the reset to keep;
    /// none when the pool holds no lease of it.
    pub fn releasing(&mut self, udid: &str, command: u32) -> Option<Vec<String>> {
        let device = self
            .devices
            .iter_mut()
            .find(|device| device.udid == udid && device.state == State::Leased)?;
        device.leased_by = Some(command);
        Some(device.apps.clone())
    }

    /// Marks `udid`, reset by the release `command`, idle from `now` for
    /// `idle_for` seconds, or `off`, shut down and kept that long, or leaves it
    /// when `command` no longer holds it, and settles the pool: answers the
    /// devices dropped, `udid` among them when it is idle and another stays
    /// in its place, or `idle_for` is 0.
    pub fn release(
        &mut self,
        udid: &str,
        command: u32,
        now: u64,
        idle_for: u64,
        off: bool,
        likely: Option<&Kind>,
    ) -> Vec<String> {
        if let Some(device) = self.held(udid, command) {
            device.state = if off { State::Off } else { State::Idle };
            device.leased_by = None;
            device.idle_since = Some(now);
            device.idle_for = idle_for;
        }
        self.settle(now, &[], likely)
    }

    /// Drops `udid`, which failed its check or its reset, from the pool:
    /// whether `command` still held it, and so is to delete it.
    pub fn remove(&mut self, udid: &str, command: u32) -> bool {
        let held = self.held(udid, command).is_some();
        if held {
            self.devices.retain(|device| device.udid != udid);
        }
        held
    }

    /// Drops each device `which` picks from the pool: their udids.
    fn drop_where(&mut self, which: impl Fn(&Device) -> bool) -> Vec<String> {
        let mut dropped = Vec::new();
        self.devices.retain(|device| {
            let drop = which(device);
            if drop {
                dropped.push(device.udid.clone());
            }
            !drop
        });
        dropped
    }

    /// The device `udid`, to change, while `command` holds it.
    fn held(&mut self, udid: &str, command: u32) -> Option<&mut Device> {
        self.devices.iter_mut().find(|device| {
            device.udid == udid
                && device.leased_by == Some(command)
                && matches!(device.state, State::Booting | State::Leased)
        })
    }
}

impl Device {
    /// Whether it is of `kind`.
    fn is(&self, kind: &Kind) -> bool {
        self.runtime == kind.runtime && self.device_type == kind.device_type
    }

    /// Its rank among the free devices, the highest the one that stays: of
    /// the kind `likely` first, then by when it was freed.
    fn rank(&self, likely: Option<&Kind>) -> (bool, Option<u64>) {
        (likely.is_some_and(|kind| self.is(kind)), self.idle_since)
    }

    /// Whether it is booted with no holder, idle or stale.
    fn free(&self) -> bool {
        matches!(self.state, State::Idle | State::Stale)
    }

    /// Whether the pool drops this device at `now`, `dead` the holders that
    /// no longer run: booting for one of them, or idle, stale or off for
    /// longer than its idle time.
    fn due(&self, now: u64, dead: &[u32]) -> bool {
        match (&self.state, self.idle_since) {
            (State::Booting, _) => self.leased_by.is_some_and(|holder| dead.contains(&holder)),
            (State::Idle | State::Stale | State::Off, Some(since)) => {
                since.saturating_add(self.idle_for) <= now
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Vec<String> = Vec::new();

    /// The newest runtime and the device type `name`.
    fn kind(name: &str) -> Kind {
        Kind {
            runtime: "com.apple.CoreSimulator.SimRuntime.iOS-27-2".into(),
            device_type: format!("com.apple.CoreSimulator.SimDeviceType.{name}"),
        }
    }

    /// The kind a lease asks for when given none.
    fn iphone() -> Kind {
        kind("iPhone-18-Pro")
    }

    /// A pool holding each of `devices`, leased to holder 10, with the apps
    /// `apps`.
    fn leased(devices: &[(&str, Kind)], apps: &[&str]) -> Pool {
        let mut pool = Pool::default();
        for (udid, kind) in devices {
            pool.booting(String::from(*udid), kind, 10);
            pool.leased(
                udid,
                10,
                10,
                apps.iter().map(|app| String::from(*app)).collect(),
            );
        }
        pool
    }

    /// A pool of three types, each leased.
    fn three() -> Pool {
        leased(
            &[
                ("Max", kind("iPhone-18-Pro-Max")),
                ("Phone", iphone()),
                ("Pad", kind("iPad-Pro-13-inch")),
            ],
            &[],
        )
    }

    /// The devices `pool` holds.
    fn held(pool: &Pool) -> Vec<&str> {
        pool.devices.iter().map(|d| d.udid.as_str()).collect()
    }

    #[test]
    fn two_leases_at_once_create_two_devices_and_a_released_one_is_leased_again() {
        let mut pool = Pool::default();
        assert_eq!(pool.lease(&iphone(), 10), Lease::Create(NONE));
        pool.booting("A".into(), &iphone(), 10);
        assert_eq!(pool.lease(&iphone(), 11), Lease::Create(NONE));
        pool.booting("B".into(), &iphone(), 11);
        assert!(pool.leased("A", 10, 10, vec![]));
        assert_eq!(pool.releasing("A", 10), Some(vec![]));
        assert_eq!(
            pool.release("A", 10, 100, 600, false, Some(&iphone())),
            NONE
        );
        assert_eq!(pool.lease(&iphone(), 12), Lease::Ready("A".into()));
        let older = Kind {
            runtime: "com.apple.CoreSimulator.SimRuntime.iOS-26-0".into(),
            ..iphone()
        };
        assert_eq!(pool.lease(&older, 13), Lease::Create(NONE));
    }

    #[test]
    fn of_three_types_released_in_any_order_only_the_likely_one_stays() {
        for order in [
            ["Phone", "Max", "Pad"],
            ["Max", "Phone", "Pad"],
            ["Max", "Pad", "Phone"],
        ] {
            let mut pool = three();
            for (now, udid) in (100..).zip(order) {
                pool.release(udid, 10, now, 600, false, Some(&iphone()));
                let idle = pool.devices.iter().filter(|d| d.free()).count();
                assert_eq!(idle, 1, "{order:?} at {udid}");
            }
            assert_eq!(held(&pool), ["Phone"], "{order:?}");
            assert_eq!(pool.lease(&iphone(), 11), Lease::Ready("Phone".into()));
        }
    }

    #[test]
    fn of_three_devices_of_the_likely_kind_released_one_stays() {
        let mut pool = leased(&[("A", iphone()), ("B", iphone()), ("C", iphone())], &[]);
        assert_eq!(
            pool.release("A", 10, 100, 600, false, Some(&iphone())),
            NONE
        );
        assert_eq!(
            pool.release("B", 10, 101, 600, false, Some(&iphone())),
            ["A"]
        );
        assert_eq!(
            pool.release("C", 10, 102, 600, false, Some(&iphone())),
            ["B"]
        );
        assert_eq!(held(&pool), ["C"]);
    }

    #[test]
    fn with_none_of_the_likely_kind_the_last_one_freed_stays() {
        let mut pool = three();
        assert_eq!(
            pool.release("Pad", 10, 100, 600, false, Some(&iphone())),
            NONE
        );
        assert_eq!(
            pool.release("Max", 10, 101, 600, false, Some(&iphone())),
            ["Pad"]
        );
        assert_eq!(held(&pool), ["Max", "Phone"]);
    }

    #[test]
    fn creating_a_device_drops_the_free_ones_of_other_kinds_and_no_leased_one() {
        let mut pool = three();
        pool.release("Phone", 10, 100, 600, false, Some(&iphone()));
        pool.booting("Booting".into(), &iphone(), 12);
        assert_eq!(
            pool.lease(&kind("iPad-mini"), 11),
            Lease::Create(vec!["Phone".into()])
        );
        assert_eq!(held(&pool), ["Max", "Pad", "Booting"]);
    }

    #[test]
    fn of_the_devices_dead_holders_leave_one_stays() {
        let mut pool = three();
        assert_eq!(pool.settle(100, &[10], Some(&iphone())), ["Max", "Pad"]);
        assert_eq!(held(&pool), ["Phone"]);
    }

    #[test]
    fn a_device_released_with_no_idle_time_is_dropped_at_once() {
        let mut pool = leased(&[("A", iphone())], &[]);
        assert_eq!(pool.release("A", 10, 100, 0, false, Some(&iphone())), ["A"]);
        assert_eq!(pool, Pool::default());
    }

    #[test]
    fn a_dead_holders_lease_is_reset_then_leased_again() {
        let mut pool = leased(&[("A", iphone())], &["com.apple.mobilesafari"]);
        assert_eq!(pool.settle(100, &[10], None), NONE);
        assert_eq!(pool.devices[0].state, State::Stale);
        assert_eq!(pool.holders(), Vec::<u32>::new());
        assert_eq!(
            pool.lease(&iphone(), 11),
            Lease::Reset {
                udid: "A".into(),
                apps: vec!["com.apple.mobilesafari".into()]
            }
        );
        assert_eq!(pool.holders(), vec![11]);
    }

    #[test]
    fn a_device_idle_past_its_time_is_dropped_and_one_within_it_kept() {
        let mut pool = leased(&[("A", iphone())], &[]);
        pool.release("A", 10, 100, 5, false, None);
        assert_eq!(pool.settle(104, &[], None), NONE);
        assert_eq!(pool.settle(105, &[], None), ["A"]);
        assert!(pool.devices.is_empty());
    }

    #[test]
    fn a_device_booting_for_a_dead_holder_is_dropped() {
        let mut pool = Pool::default();
        pool.booting("A".into(), &iphone(), 10);
        assert_eq!(pool.settle(100, &[11], None), NONE);
        assert_eq!(pool.settle(100, &[10], None), ["A"]);
    }

    #[test]
    fn only_a_device_the_pool_named_and_does_not_hold_is_lost() {
        let pool = leased(&[("Held", iphone())], &[]);
        let listed = [
            ("Held", name(10)),
            ("Lost", name(18664)),
            ("Phone", "iPhone 18 Pro".into()),
            ("Word", "agent-xcode pool mine".into()),
            ("Signed", "agent-xcode pool +7".into()),
        ];
        let listed = listed.map(|(udid, name)| (String::from(udid), name));
        assert_eq!(pool.lost(listed.into()), [("Lost".into(), 18664)]);
    }

    #[test]
    fn a_device_released_off_is_kept_shut_down_and_booted_again_by_a_lease_of_its_kind() {
        let mut pool = three();
        assert_eq!(
            pool.release("Max", 10, 100, 600, true, Some(&iphone())),
            NONE
        );
        assert_eq!(
            pool.release("Pad", 10, 101, 600, true, Some(&iphone())),
            NONE
        );
        assert_eq!(
            pool.release("Phone", 10, 102, 600, false, Some(&iphone())),
            NONE
        );
        assert_eq!(held(&pool), ["Max", "Phone", "Pad"]);
        assert_eq!(pool.devices[0].state, State::Off);
        assert_eq!(
            pool.lease(&kind("iPhone-18-Pro-Max"), 11),
            Lease::Boot("Max".into())
        );
        assert_eq!(held(&pool), ["Max", "Phone", "Pad"]);
        assert_eq!(
            pool.lease(&kind("iPad-mini"), 12),
            Lease::Create(vec!["Phone".into()])
        );
        assert_eq!(held(&pool), ["Max", "Pad"]);
    }

    #[test]
    fn a_device_off_past_its_time_is_dropped() {
        let mut pool = leased(&[("A", iphone())], &[]);
        pool.release("A", 10, 100, 5, true, None);
        assert_eq!(pool.settle(104, &[], None), NONE);
        assert_eq!(pool.settle(105, &[], None), ["A"]);
    }

    #[test]
    fn only_a_leased_device_is_released() {
        let mut pool = leased(&[("A", iphone())], &[]);
        assert_eq!(pool.releasing("B", 10), None);
        pool.release("A", 10, 100, 600, false, None);
        assert_eq!(pool.releasing("A", 10), None);
    }

    #[test]
    fn a_device_a_command_works_on_stays_its_own_when_the_holder_dies() {
        let mut pool = leased(&[("A", iphone())], &["com.apple.mobilesafari"]);
        let apps = Some(vec![String::from("com.apple.mobilesafari")]);
        assert_eq!(pool.releasing("A", 20), apps);
        assert_eq!(pool.settle(100, &[10], None), NONE);
        assert_eq!(pool.lease(&iphone(), 21), Lease::Create(NONE));
        pool.release("A", 20, 101, 600, false, None);
        assert_eq!(pool.lease(&iphone(), 21), Lease::Ready("A".into()));
        assert_eq!(pool.settle(102, &[10], None), NONE);
        assert!(pool.leased("A", 21, 11, vec![]));
        assert_eq!(pool.holders(), [11]);
    }

    #[test]
    fn a_command_changes_no_device_it_no_longer_holds() {
        for state in [State::Leased, State::Newer("hibernating".into())] {
            let mut pool = leased(&[("A", iphone())], &[]);
            pool.devices[0].state = state;
            let before = pool.clone();
            assert!(!pool.leased("A", 20, 11, vec!["com.example.tally".into()]));
            assert!(!pool.remove("A", 20));
            assert_eq!(pool.release("A", 20, 100, 0, false, None), NONE);
            assert_eq!(pool, before);
        }
        let mut pool = leased(&[("A", iphone())], &[]);
        pool.devices[0].state = State::Newer("hibernating".into());
        let before = pool.clone();
        assert!(!pool.remove("A", 10));
        assert_eq!(pool.releasing("A", 10), None);
        assert_eq!(pool, before);
    }
}
