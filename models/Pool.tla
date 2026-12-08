-------------------------------- MODULE Pool --------------------------------
(* The pool of simulators every agent-xcode of the user shares (ADRs 0003   *)
(* and 0020): gates that lease and release devices at once, each dying at   *)
(* any moment, the command it runs dying or going on without it, beside a   *)
(* newer agent-xcode that keeps devices in a state this one does not know.  *)
(*                                                                          *)
(* One action for each hold of the pool's lock (`locked`), which reads the  *)
(* file and writes it whole. What a command does to its device between two  *)
(* (a boot, a check, a reset) is the time between two actions. A device     *)
(* dropped is deleted after the lock is let go: its udid never comes back,  *)
(* so the model only drops it. A lease that has to wait for its turn to     *)
(* boot settles the pool, which is Reap, and takes a device later.          *)
(*                                                                          *)
(* Each line crates/agent-xcode/examples/pool-sim.rs prints is one step.    *)
(* Not here: which of two devices of one rank was freed last (a test's).    *)
EXTENDS Naturals, FiniteSets

VARIABLES
    pool,     \* the file: the device in each place, or None
    alive,    \* whether each gate runs
    command,  \* what each gate's command is doing, "" when none runs
    at        \* the device each gate leased or its command works on, 0 for none

vars == <<pool, alive, command, at>>

Devices == 1..3
Gates == 1..2
Default == "iphone"
Kinds == {Default, "max", "ipad"}

(* The processes a device is leased to: a gate g, its command, and the      *)
(* newer agent-xcode, which never dies here. 0 is none.                     *)
Command(g) == g + 2
Newer == 9
Dead(by) == \/ by \in Gates /\ ~alive[by]
            \/ \E g \in Gates : by = Command(g) /\ command[g] = ""

None == [state |-> "none", kind |-> "none", by |-> 0, late |-> FALSE]
Device(state, kind, by) ==
    [state |-> state, kind |-> kind, by |-> by, late |-> FALSE]

Init ==
    /\ pool = [d \in Devices |-> None]
    /\ alive = [g \in Gates |-> FALSE]
    /\ command = [g \in Gates |-> ""]
    /\ at = [g \in Gates |-> 0]

Free(p) == {d \in Devices : p[d].state \in {"idle", "stale"}}

Expire(p) == [d \in Devices |->
    CASE p[d].state = "leased" /\ Dead(p[d].by) -> Device("stale", p[d].kind, 0)
      [] p[d].state = "booting" /\ Dead(p[d].by) -> None
      [] p[d].state \in {"idle", "stale", "off"} /\ p[d].late -> None
      [] OTHER -> p[d]]

(* Each pool `keep_one` may leave.                                          *)
KeepOne(p) ==
    LET likely == {d \in Free(p) : p[d].kind = Default}
        kept == IF likely # {} THEN likely ELSE Free(p)
    IN  IF Free(p) = {} THEN {p}
        ELSE {[d \in Devices |-> IF d \in Free(p) \ {k} THEN None ELSE p[d]] : k \in kept}

Reap ==
    /\ pool' \in KeepOne(Expire(pool))
    /\ UNCHANGED <<alive, command, at>>

(* A lease's first hold of the lock, by a gate or a new one in the place of *)
(* one that died: an idle device of the kind, else a stale one, else one    *)
(* off, else a new one once every free one is dropped.                      *)
Take(g, kind) ==
    /\ command[g] = "" /\ at[g] = 0
    /\ LET p == Expire(pool)
           In(state) == {d \in Devices : p[d].state = state /\ p[d].kind = kind}
           found == CASE In("idle") # {} -> In("idle")
                      [] In("stale") # {} -> In("stale")
                      [] OTHER -> In("off")
       IN  \E d \in Devices :
            /\ at' = [at EXCEPT ![g] = d]
            /\ IF found # {}
               THEN /\ d \in found
                    /\ pool' \in KeepOne([p EXCEPT ![d] = Device("leased", kind, Command(g))])
               ELSE /\ pool[d] = None /\ \A o \in Gates : at[o] # d
                    /\ pool' = [x \in Devices |->
                         IF x = d THEN Device("booting", kind, Command(g))
                         ELSE IF x \in Free(p) THEN None ELSE p[x]]
    /\ alive' = [alive EXCEPT ![g] = TRUE]
    /\ command' = [command EXCEPT ![g] = "leasing"]

(* Whether g's command still holds the device it works on.                  *)
Held(g) == /\ pool[at[g]].by = Command(g)
           /\ pool[at[g]].state \in {"booting", "leased"}

Ends(g) == command' = [command EXCEPT ![g] = ""]

(* A lease hands its device to its gate, which may have died.               *)
Leased(g) ==
    /\ command[g] = "leasing"
    /\ pool' = IF Held(g)
               THEN [pool EXCEPT ![at[g]] = Device("leased", @.kind, g)]
               ELSE pool
    /\ at' = IF Held(g) /\ alive[g] THEN at ELSE [at EXCEPT ![g] = 0]
    /\ Ends(g)
    /\ UNCHANGED alive

(* A release takes the device over from its gate, to reset it.              *)
Releasing(g) ==
    /\ alive[g] /\ command[g] = "" /\ at[g] # 0
    /\ \E p \in KeepOne(Expire(pool)) :
        IF p[at[g]].state = "leased"
        THEN /\ pool' = [p EXCEPT ![at[g]].by = Command(g)]
             /\ command' = [command EXCEPT ![g] = "releasing"]
             /\ at' = at
        ELSE /\ pool' = p
             /\ at' = [at EXCEPT ![g] = 0]
             /\ command' = command
    /\ UNCHANGED alive

Released(g) ==
    /\ command[g] = "releasing"
    /\ \E state \in {"idle", "off"} :
        pool' \in KeepOne(LET p == IF Held(g)
                                   THEN [pool EXCEPT ![at[g]] = Device(state, @.kind, 0)]
                                   ELSE pool
                          IN  [d \in Devices |->
                                IF p[d].state \in {"idle", "stale", "off"} /\ p[d].late
                                THEN None ELSE p[d]])
    /\ at' = [at EXCEPT ![g] = 0]
    /\ Ends(g)
    /\ UNCHANGED alive

(* The device failed its boot, its check or its reset.                      *)
Discard(g) ==
    /\ command[g] # ""
    /\ pool' = IF Held(g) THEN [pool EXCEPT ![at[g]] = None] ELSE pool
    /\ at' = [at EXCEPT ![g] = 0]
    /\ Ends(g)
    /\ UNCHANGED alive

(* The faults: a gate killed, its command going on; a command killed.       *)
GateDies(g) ==
    /\ alive[g]
    /\ alive' = [alive EXCEPT ![g] = FALSE]
    /\ at' = IF command[g] = "" THEN [at EXCEPT ![g] = 0] ELSE at
    /\ UNCHANGED <<pool, command>>

CommandDies(g) ==
    /\ command[g] # ""
    /\ at' = [at EXCEPT ![g] = 0]
    /\ Ends(g)
    /\ UNCHANGED <<pool, alive>>

TimePasses ==
    /\ \E late \in SUBSET {d \in Devices : pool[d].state \in {"idle", "stale", "off", "newer"}} :
        pool' = [d \in Devices |-> IF d \in late THEN [pool[d] EXCEPT !.late = TRUE] ELSE pool[d]]
    /\ UNCHANGED <<alive, command, at>>

(* The newer agent-xcode takes a device no process holds, its own state's   *)
(* among them, then keeps it in that state or releases it.                  *)
NewerTakes(d) ==
    /\ pool[d].state \in {"idle", "stale", "off", "newer"}
    /\ pool' = [pool EXCEPT ![d] = Device("leased", @.kind, Newer)]
    /\ UNCHANGED <<alive, command, at>>

NewerKeeps(d) ==
    /\ pool[d].by = Newer
    /\ pool' = [pool EXCEPT ![d] = Device("newer", @.kind, 0)]
    /\ UNCHANGED <<alive, command, at>>

NewerReleases(d) ==
    /\ pool[d].by = Newer
    /\ pool' \in KeepOne([x \in Devices |->
            IF x = d THEN Device("idle", pool[d].kind, 0)
            ELSE IF pool[x].state \in {"idle", "stale", "off"} /\ pool[x].late
                 THEN None ELSE pool[x]])
    /\ UNCHANGED <<alive, command, at>>

Next ==
    \/ \E g \in Gates :
        \/ \E kind \in Kinds : Take(g, kind)
        \/ Leased(g) \/ Releasing(g) \/ Released(g) \/ Discard(g)
        \/ GateDies(g) \/ CommandDies(g)
    \/ \E d \in Devices : NewerTakes(d) \/ NewerKeeps(d) \/ NewerReleases(d)
    \/ Reap \/ TimePasses

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ pool \in [Devices -> {None} \cup
            [state : {"booting", "leased", "idle", "stale", "off", "newer"},
             kind : Kinds, by : 0..4 \cup {Newer}, late : BOOLEAN]]
    /\ alive \in [Gates -> BOOLEAN]
    /\ command \in [Gates -> {"", "leasing", "releasing"}]
    /\ at \in [Gates -> 0..3]

(* After every step (none is idle before the first) at most one device is   *)
(* idle; and when one of another kind stays, no device of the default kind, *)
(* free within its time or left by a dead holder, was dropped for it.       *)
DefaultStays ==
    (\E k \in Free(pool') : pool'[k].kind # Default) =>
        \A d \in Devices :
            (/\ pool[d].kind = Default
             /\ \/ d \in Free(pool) /\ ~pool[d].late
                \/ pool[d].state = "leased" /\ Dead(pool[d].by))
            => pool'[d].kind = Default
PoolOneIdle == [][Cardinality(Free(pool')) <= 1 /\ DefaultStays]_vars

(* A device in a state only the newer agent-xcode knows stays as it is      *)
(* until that one takes it.                                                 *)
NewerStays ==
    \A d \in Devices : pool[d].state = "newer" =>
        \/ pool'[d].state = "newer" /\ pool'[d].kind = pool[d].kind
        \/ pool'[d] = Device("leased", pool[d].kind, Newer)
PoolNewerStateLeft == [][NewerStays]_vars
=============================================================================
