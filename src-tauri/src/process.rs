//! Running short-lived helper commands (`open`) without leaking zombies.
//!
//! A child started with `Command::spawn` stays in the process table as a
//! zombie after it exits until its parent waits on it. Dropping the `Child`
//! does not wait, so a long-running menu-bar app that spawns `open` on every
//! shortcut press accumulates one zombie per press until it hits the user's
//! process limit.

use std::process::Command;

/// Start `cmd` and reap it on a background thread once it exits, so the
/// caller never blocks and the child never lingers as a zombie.
pub fn spawn_and_reap(mut cmd: Command) {
    match cmd.spawn() {
        Ok(mut child) => {
            let spawned = std::thread::Builder::new()
                .name("reap-child".into())
                .spawn(move || {
                    let _ = child.wait();
                });
            if let Err(e) = spawned {
                dbg_log!("spawn_and_reap: reaper thread failed: {e}");
            }
        }
        Err(e) => {
            dbg_log!("spawn_and_reap: {:?} failed: {e}", cmd.get_program());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Zombie children of this test process, read from `ps`.
    fn zombie_children() -> usize {
        let me = std::process::id().to_string();
        let out = Command::new("ps")
            .args(["-A", "-o", "ppid=,stat="])
            .output()
            .expect("ps runs");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| {
                let mut f = l.split_whitespace();
                f.next() == Some(me.as_str()) && f.next().is_some_and(|s| s.starts_with('Z'))
            })
            .count()
    }

    #[test]
    fn finished_children_are_reaped() {
        for _ in 0..20 {
            spawn_and_reap(Command::new("/usr/bin/true"));
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while zombie_children() > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(zombie_children(), 0, "spawned children were left as zombies");
    }
}
