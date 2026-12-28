//! The password for uploads. It comes from the environment when Kinora starts, and there are no users.
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Write}, os::unix::fs::OpenOptionsExt, path::Path, sync::Mutex, time::Duration};

pub struct Door {
    /// None: no password was given, so nobody can upload.
    lock: Option<Lock>,
    guess: Mutex<()>,
}
struct Lock { password: [u8; 32], ticket: String }

pub enum Answer { Come(String), Wrong, /** Somebody else is trying at this moment. */ Busy }

fn digest(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts { h.update((p.len() as u64).to_be_bytes()); h.update(p) }
    h.finalize().into()
}
/// Takes the same time wherever the first difference is.
fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0, |n, (x, y)| n | (x ^ y)) == 0 }

impl Door {
    pub fn new(password: Option<String>, data: &Path) -> Result<Door> {
        let Some(password) = password else { return Ok(Door { lock: None, guess: Mutex::new(()) }) };
        let salt = salt(&data.join("secret")).context("cannot keep the secret for logins")?;
        // The ticket hangs on the password: it outlives a restart, and a new password ends all logins.
        // Without the salt, nobody could work out the password from a ticket.
        let ticket = digest(&[b"ticket", &salt, password.as_bytes()]).iter().map(|b| format!("{b:02x}")).collect();
        Ok(Door { lock: Some(Lock { password: digest(&[password.as_bytes()]), ticket }), guess: Mutex::new(()) })
    }
    pub fn exists(&self) -> bool { self.lock.is_some() }

    pub fn knows(&self, cookies: Option<&str>) -> bool {
        let Some(lock) = &self.lock else { return false };
        cookies.into_iter().flat_map(|c| c.split(';')).filter_map(|c| c.trim().strip_prefix("kinora=")).any(|t| same(t.as_bytes(), lock.ticket.as_bytes()))
    }

    /// One try at a time, and a wrong one costs a second, so guessing gets nowhere.
    pub fn knock(&self, password: &str) -> Answer {
        let Some(lock) = &self.lock else { return Answer::Wrong };
        let _one = match self.guess.try_lock() { Ok(g) => g, Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(), Err(_) => return Answer::Busy };
        if same(&digest(&[password.as_bytes()]), &lock.password) { return Answer::Come(lock.ticket.clone()) }
        std::thread::sleep(Duration::from_secs(1));
        Answer::Wrong
    }
}

fn salt(file: &Path) -> Result<Vec<u8>> {
    if let Ok(s) = fs::read(file) && s.len() == 32 { return Ok(s) }
    let mut s = vec![0; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut s)?;
    // only the user that Kinora runs as may read it
    let _ = fs::remove_file(file);
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file)?.write_all(&s)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_password_opens() {
        let dir = std::env::temp_dir().join(format!("kinora-door-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let door = |p: &str| Door::new(Some(p.into()), &dir).unwrap();
        let Answer::Come(ticket) = door("correct horse").knock("correct horse") else { panic!("the right password") };
        let cookie = format!("other=1; kinora={ticket}");
        assert!(matches!(door("correct horse").knock("correct hors"), Answer::Wrong));
        assert!(door("correct horse").knows(Some(&cookie)), "a restart keeps the login");
        assert!(!door("another").knows(Some(&cookie)), "a new password ends it");
        assert!(!door("correct horse").knows(Some("kinora=")) && !door("correct horse").knows(None));
        let closed = Door::new(None, &dir).unwrap();
        assert!(!closed.knows(Some(&cookie)) && !closed.knows(Some("kinora=")) && matches!(closed.knock(""), Answer::Wrong));
        fs::remove_dir_all(dir).unwrap();
    }
}
