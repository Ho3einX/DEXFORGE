use std::sync::{Arc, OnceLock, RwLock};

use regex::Regex;

pub const REDACTED: &str = "[REDACTED]";

struct Rule {
    pattern: Regex,
    replacement: &'static str,
}

fn rules() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(|| {
        let table: &[(&str, &'static str)] = &[
            (
                r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?(-----END [A-Z0-9 ]*PRIVATE KEY-----|$)",
                "[REDACTED PRIVATE KEY]",
            ),
            (r"(?i)\b(pass:)\S+", "${1}[REDACTED]"),
            (r"(?i)(-(?:storepass|keypass|srcstorepass|deststorepass|srckeypass|destkeypass)\s+)\S+", "${1}[REDACTED]"),
            (r"(?i)\b(bearer\s+)[A-Za-z0-9\-._~+/]+=*", "${1}[REDACTED]"),
            (
                r#"(?i)\b(password|passwd|pwd|passphrase|secret|client[_-]?secret|token|access[_-]?token|refresh[_-]?token|api[_-]?key|apikey|access[_-]?key|private[_-]?key|storepass|keypass|authorization)(\s*[=:]\s*)("[^"]*"|'[^']*'|[^\s,;&]+)"#,
                "${1}${2}[REDACTED]",
            ),
            (r"(://[^/\s:@]+:)[^@\s/]+@", "${1}[REDACTED]@"),
            (r"\bsk-[A-Za-z0-9_\-]{16,}", "[REDACTED]"),
            (r"\bgh[pousr]_[A-Za-z0-9]{20,}", "[REDACTED]"),
            (r"\bgithub_pat_[A-Za-z0-9_]{20,}", "[REDACTED]"),
            (r"\bAKIA[0-9A-Z]{16}\b", "[REDACTED]"),
            (r"\bAIza[0-9A-Za-z\-_]{35}\b", "[REDACTED]"),
            (r"\bxox[abprs]-[A-Za-z0-9\-]{10,}", "[REDACTED]"),
        ];
        table
            .iter()
            .map(|(pattern, replacement)| Rule {
                pattern: Regex::new(pattern).expect("redaction pattern must compile"),
                replacement,
            })
            .collect()
    })
}

#[derive(Clone, Default)]
pub struct Redactor {
    secrets: Arc<RwLock<Vec<String>>>,
}

impl Redactor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_secret(&self, secret: impl Into<String>) {
        let secret = secret.into();
        if secret.len() < 4 {
            return;
        }
        let mut secrets = self
            .secrets
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !secrets.contains(&secret) {
            secrets.push(secret);
            secrets.sort_by_key(|value| std::cmp::Reverse(value.len()));
        }
    }

    pub fn forget_secret(&self, secret: &str) {
        self.secrets
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|value| value != secret);
    }

    pub fn redact(&self, input: &str) -> String {
        let mut output = input.to_string();
        {
            let secrets = self
                .secrets
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for secret in secrets.iter() {
                if output.contains(secret.as_str()) {
                    output = output.replace(secret.as_str(), REDACTED);
                }
            }
        }
        for rule in rules() {
            if rule.pattern.is_match(&output) {
                output = rule
                    .pattern
                    .replace_all(&output, rule.replacement)
                    .into_owned();
            }
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn redact(input: &str) -> String {
        Redactor::new().redact(input)
    }

    #[test]
    fn redacts_apksigner_passwords() {
        let line = "apksigner sign --ks release.jks --ks-pass pass:hunter22 --key-pass pass:s3cret out.apk";
        let redacted = redact(line);
        assert!(!redacted.contains("hunter22"));
        assert!(!redacted.contains("s3cret"));
        assert!(redacted.contains("--ks release.jks"));
        assert!(redacted.contains("pass:[REDACTED]"));
    }

    #[test]
    fn redacts_keytool_passwords() {
        let redacted =
            redact("keytool -genkey -storepass topsecret -keypass other1234 -alias key0");
        assert!(!redacted.contains("topsecret"));
        assert!(!redacted.contains("other1234"));
        assert!(redacted.contains("-alias key0"));
    }

    #[test]
    fn redacts_key_value_pairs() {
        let redacted = redact(r#"password=abc123 api_key: "xyz-789" token=t0k3n user=alice"#);
        assert!(!redacted.contains("abc123"));
        assert!(!redacted.contains("xyz-789"));
        assert!(!redacted.contains("t0k3n"));
        assert!(redacted.contains("user=alice"));
    }

    #[test]
    fn redacts_bearer_and_known_token_shapes() {
        let aws = ["AK", "IA", "ABCDEFGHIJKLMNOP"].concat();
        let openai = ["s", "k-", "abcdefghijklmnopqrstuvwx"].concat();
        let github = ["gh", "p_", "abcdefghijklmnopqrstuvwxyz0123"].concat();
        let line = format!("Authorization: Bearer abc.def.ghi key {aws} and {openai} and {github}");
        let redacted = redact(&line);
        for secret in [
            "abc.def.ghi",
            aws.as_str(),
            openai.as_str(),
            github.as_str(),
        ] {
            assert!(!redacted.contains(secret), "{secret} leaked in {redacted}");
        }
    }

    #[test]
    fn redacts_url_credentials() {
        let redacted = redact("fetching https://user:pa55word@example.com/tools.zip");
        assert!(!redacted.contains("pa55word"));
        assert!(redacted.contains("https://user:[REDACTED]@example.com/tools.zip"));
    }

    #[test]
    fn redacts_private_key_blocks() {
        let redacted =
            redact("-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBg\n-----END PRIVATE KEY-----\nafter");
        assert!(!redacted.contains("MIIEvQIBADANBg"));
        assert!(redacted.contains("after"));
    }

    #[test]
    fn redacts_registered_runtime_secrets() {
        let redactor = Redactor::new();
        redactor.register_secret("correct horse battery");
        assert_eq!(
            redactor.redact("value is correct horse battery!"),
            "value is [REDACTED]!"
        );
        redactor.forget_secret("correct horse battery");
        assert!(redactor.redact("correct horse battery").contains("horse"));
    }

    #[test]
    fn leaves_ordinary_text_untouched() {
        let line = "Detected jadx 1.5.7 at C:\\tools\\jadx\\bin\\jadx.bat";
        assert_eq!(redact(line), line);
    }
}
