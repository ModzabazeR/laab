//! The system language on Linux, for LIFF apps.

use std::sync::OnceLock;

/// The first non-empty of `LC_ALL`, `LC_MESSAGES`, `LANG`, as `th_TH`.
/// `C`, `POSIX` and empty values are skipped.
pub fn locale_from(vars: [Option<&str>; 3]) -> Option<String> {
    vars.into_iter().flatten().map(str::trim).find_map(|raw| {
        let base = raw.split(['.', '@']).next().unwrap_or("");
        if matches!(base, "" | "C" | "POSIX") {
            return None;
        }
        crate::liff::normalize_locale(raw)
    })
}

/// The system locale, read once from the environment.
pub fn system_locale() -> Option<String> {
    static LOCALE: OnceLock<Option<String>> = OnceLock::new();
    LOCALE
        .get_or_init(|| {
            let get = |k: &str| std::env::var(k).ok();
            let (all, msg, lang) = (get("LC_ALL"), get("LC_MESSAGES"), get("LANG"));
            locale_from([all.as_deref(), msg.as_deref(), lang.as_deref()])
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lang() {
        assert_eq!(locale_from([None, None, Some("th_TH.UTF-8")]), Some("th_TH".into()));
    }

    #[test]
    fn strips_modifier() {
        assert_eq!(
            locale_from([Some("en_US.UTF-8@euro"), None, None]),
            Some("en_US".into())
        );
    }

    #[test]
    fn skips_c_and_posix() {
        assert_eq!(locale_from([Some("C"), None, Some("ja_JP.UTF-8")]), Some("ja_JP".into()));
    }

    #[test]
    fn nothing_is_none() {
        assert_eq!(locale_from([None, None, None]), None);
    }
}
