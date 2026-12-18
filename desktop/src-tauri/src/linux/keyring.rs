//! The database key on Linux: 32 random bytes, hex-encoded, in the Secret
//! Service default collection (`service = tech.softnetics.laab`,
//! `account = database-key`).
//!
//! A locked keyring is never the same as a missing key. A missing key with an
//! existing database needs the owner's word before a new key is made.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use secret_service::EncryptionType;
use secret_service::blocking::SecretService;

use super::dialog::ask_start_new;

const SERVICE: &str = "tech.softnetics.laab";
const ACCOUNT: &str = "database-key";

/// Set when the owner chose "start new" for a missing key. The database file
/// is then set aside once, and the owner is not asked again.
static STARTED_NEW: AtomicBool = AtomicBool::new(false);

/// The result of a keyring lookup that worked.
#[derive(Debug, PartialEq)]
pub enum Lookup {
    Found(String),
    Missing,
}

/// What `database_key` does next.
#[derive(Debug, PartialEq)]
pub enum Decision {
    Use(String),
    MakeNew,
    Ask,
    Fail(String),
}

/// Pure rule: from the lookup and the database file, choose the next step.
pub fn decide(lookup: Result<Lookup>, db_exists: bool) -> Decision {
    match lookup {
        Ok(Lookup::Found(key)) if is_key(&key) => Decision::Use(key),
        Ok(Lookup::Found(_)) => Decision::Fail(format!(
            "the keyring item {SERVICE}/{ACCOUNT} is not a database key"
        )),
        Ok(Lookup::Missing) if db_exists => Decision::Ask,
        Ok(Lookup::Missing) => Decision::MakeNew,
        Err(e) => Decision::Fail(e.to_string()),
    }
}

fn is_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

fn attributes() -> HashMap<&'static str, &'static str> {
    HashMap::from([("service", SERVICE), ("account", ACCOUNT)])
}

/// The stored key, or a new one if there is none.
pub fn database_key() -> Result<String> {
    let service = SecretService::connect(EncryptionType::Dh)
        .map_err(|e| anyhow::anyhow!("เชื่อมต่อ Secret Service ไม่ได้: {e}"))?;
    let lookup = lookup(&service);
    let db_path = crate::paths::Paths::root_for(false)?.join("laab.sqlite");
    // If we cannot tell whether the database exists, never make a key.
    let decision = match db_path.try_exists() {
        Ok(db_exists) => decide(lookup, db_exists),
        Err(e) => Decision::Fail(format!(
            "ตรวจไฟล์ฐานข้อมูล {} ไม่ได้: {e}",
            db_path.display()
        )),
    };
    match decision {
        Decision::Use(key) => Ok(key),
        Decision::MakeNew => make_new(&service),
        Decision::Ask => {
            let start_new = ask_start_new(
                "ไม่พบกุญแจฐานข้อมูล",
                "ไม่พบกุญแจของฐานข้อมูล LAAB ใน keyring จึงอ่านประวัติแชทเดิมไม่ได้\nถ้าเริ่มใหม่ ไฟล์เดิมจะถูกเก็บแยกไว้ ไม่ถูกลบ",
            );
            if !start_new {
                quit();
            }
            STARTED_NEW.store(true, Ordering::SeqCst);
            make_new(&service)
        }
        Decision::Fail(message) => bail!(message),
    }
}

/// Called before `open_store` sets the database aside because the key does
/// not match. The owner is asked once: not again after "start new".
pub fn confirm_set_aside() -> Result<()> {
    if STARTED_NEW.load(Ordering::SeqCst) {
        return Ok(());
    }
    if ask_start_new(
        "กุญแจไม่ตรงกับฐานข้อมูล",
        "กุญแจใน keyring เปิดฐานข้อมูล LAAB นี้ไม่ได้\nถ้าเริ่มใหม่ ไฟล์เดิมจะถูกเก็บแยกไว้ ไม่ถูกลบ",
    ) {
        Ok(())
    } else {
        quit()
    }
}

/// The owner chose to quit. Nothing changed, and no second alert shows.
fn quit() -> ! {
    tracing::info!("owner chose to quit at the database key dialog");
    std::process::exit(0)
}

/// Find the item. If the keyring is locked, unlock it first (this shows the
/// keyring prompt and waits). A refused unlock is an error, never `Missing`.
fn lookup(service: &SecretService<'_>) -> Result<Lookup> {
    let collection = service
        .get_default_collection()
        .map_err(|e| anyhow::anyhow!("เปิด keyring ไม่ได้: {e}"))?;
    if collection.is_locked().map_err(|e| anyhow::anyhow!("keyring is locked or unreadable: {e}"))? {
        collection
            .unlock()
            .map_err(|e| anyhow::anyhow!("the keyring is locked: {e}"))?;
        if collection.is_locked().unwrap_or(true) {
            bail!("the keyring is locked");
        }
    }
    let items = collection
        .search_items(attributes())
        .map_err(|e| anyhow::anyhow!("อ่านกุญแจฐานข้อมูลจาก keyring ไม่ได้: {e}"))?;
    let Some(item) = items.first() else {
        return Ok(Lookup::Missing);
    };
    if item.is_locked().unwrap_or(false) {
        item.unlock()
            .map_err(|e| anyhow::anyhow!("the keyring item is locked: {e}"))?;
    }
    let secret = item
        .get_secret()
        .map_err(|e| anyhow::anyhow!("อ่านกุญแจฐานข้อมูลจาก keyring ไม่ได้: {e}"))?;
    Ok(Lookup::Found(
        String::from_utf8(secret).context("the keyring item is not text")?,
    ))
}

/// Make a key and store it.
fn make_new(service: &SecretService<'_>) -> Result<String> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| anyhow::anyhow!("สุ่มกุญแจไม่ได้: {e}"))?;
    let key = hex::encode(raw);
    let collection = service
        .get_default_collection()
        .map_err(|e| anyhow::anyhow!("เปิด keyring ไม่ได้: {e}"))?;
    collection
        .create_item(
            "Laab database key",
            attributes(),
            key.as_bytes(),
            true,
            "text/plain",
        )
        .map_err(|e| anyhow::anyhow!("เก็บกุญแจฐานข้อมูลใน keyring ไม่ได้: {e}"))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn found_good_key_is_used() {
        for exists in [true, false] {
            assert_eq!(
                decide(Ok(Lookup::Found(KEY.into())), exists),
                Decision::Use(KEY.into())
            );
        }
    }

    #[test]
    fn found_bad_key_fails() {
        for exists in [true, false] {
            for bad in ["short", &KEY.replace('0', "g")] {
                assert_eq!(
                    decide(Ok(Lookup::Found(bad.into())), exists),
                    Decision::Fail(
                        "the keyring item tech.softnetics.laab/database-key is not a database key"
                            .into()
                    )
                );
            }
        }
    }

    #[test]
    fn missing_without_database_makes_new() {
        assert_eq!(decide(Ok(Lookup::Missing), false), Decision::MakeNew);
    }

    #[test]
    fn missing_with_database_asks() {
        assert_eq!(decide(Ok(Lookup::Missing), true), Decision::Ask);
    }

    #[test]
    fn lookup_error_fails_with_its_text() {
        for exists in [true, false] {
            assert_eq!(
                decide(Err(anyhow::anyhow!("boom")), exists),
                Decision::Fail("boom".into())
            );
        }
    }

    #[test]
    fn locked_keyring_is_an_error_not_missing() {
        // Review Focus 1: an unlock refusal comes in as Err and must never make a key.
        assert!(matches!(decide(Err(anyhow::anyhow!("the keyring is locked")), true), Decision::Fail(m) if m.contains("locked")));
        assert!(matches!(decide(Err(anyhow::anyhow!("the keyring is locked")), false), Decision::Fail(_)));
    }

    #[test]
    fn start_new_skips_the_second_dialog() {
        // Review Focus 2.
        STARTED_NEW.store(true, Ordering::SeqCst);
        assert!(confirm_set_aside().is_ok());
        STARTED_NEW.store(false, Ordering::SeqCst);
    }
}
