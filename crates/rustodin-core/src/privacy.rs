//! Removes personal identifiers from anything that may be copied or exported.

/// Masks identifiers in free text.
///
/// It knows a few shapes (IMEI, MAC, Samsung serial, e-mail, home folder) and
/// any exact secret registered with [`Sanitizer::add_secret`].
#[derive(Debug, Clone, Default)]
pub struct Sanitizer {
    secrets: Vec<String>,
    home: Option<String>,
}

/// Keeps the first two and last two characters: `R5CT1234XYZ` -> `R5•••••••YZ`.
#[must_use]
pub fn mask(value: &str) -> String {
    let count = value.chars().count();
    if count <= 4 {
        return "•".repeat(count);
    }
    value
        .chars()
        .enumerate()
        .map(|(i, c)| if i < 2 || i >= count - 2 { c } else { '•' })
        .collect()
}

impl Sanitizer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Hides the user's folder, which usually contains their name.
    #[must_use]
    pub fn with_home(mut self, home: impl Into<String>) -> Self {
        let home = home.into();
        self.home = (home.chars().count() > 3).then_some(home);
        self
    }

    /// Registers an exact value to hide, such as the connected device's serial.
    pub fn add_secret(&mut self, secret: impl Into<String>) {
        let secret = secret.into();
        if secret.chars().count() >= 4 && !self.secrets.contains(&secret) {
            self.secrets.push(secret);
        }
    }

    #[must_use]
    pub fn clean(&self, text: &str) -> String {
        let mut text = text.to_owned();
        if let Some(home) = &self.home {
            text = text.replace(home.as_str(), "~");
        }
        for secret in &self.secrets {
            text = text.replace(secret.as_str(), &mask(secret));
        }
        mask_tokens(&text)
    }
}

fn mask_tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, ':' | '@' | '.' | '-' | '_' | '+') {
            token.push(c);
        } else {
            push_token(&mut out, &token);
            token.clear();
            out.push(c);
        }
    }
    push_token(&mut out, &token);
    out
}

fn push_token(out: &mut String, token: &str) {
    let core = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    if core.is_empty() || !is_identifier(core) {
        out.push_str(token);
        return;
    }
    let start = token.find(core).unwrap_or(0);
    out.push_str(&token[..start]);
    out.push_str(&mask(core));
    out.push_str(&token[start + core.len()..]);
}

fn is_identifier(token: &str) -> bool {
    is_imei(token) || is_mac(token) || is_email(token) || is_samsung_serial(token)
}

fn is_imei(token: &str) -> bool {
    let digits: String = token.chars().filter(|c| *c != '-').collect();
    digits.len() == 15 && digits.bytes().all(|b| b.is_ascii_digit())
}

fn is_mac(token: &str) -> bool {
    let parts: Vec<&str> = token.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_email(token: &str) -> bool {
    token
        .split_once('@')
        .is_some_and(|(user, host)| !user.is_empty() && host.contains('.'))
}

/// Retail serials look like `R5CT1234XYZ`: an `R` followed by ten characters.
fn is_samsung_serial(token: &str) -> bool {
    token.len() == 11
        && token.starts_with('R')
        && token
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && token.bytes().filter(u8::is_ascii_digit).count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_the_known_shapes() {
        let clean = Sanitizer::new().clean(
            "serial=R5CT1234XYZ imei 356938035643809, mac A4:5E:60:C2:11:0F (user@example.com)",
        );
        for secret in [
            "R5CT1234XYZ",
            "356938035643809",
            "A4:5E:60:C2:11:0F",
            "user@example.com",
        ] {
            assert!(!clean.contains(secret), "{secret} leaked in {clean}");
        }
        assert!(clean.contains("serial=R5•••••••YZ"), "{clean}");
    }

    #[test]
    fn keeps_the_technical_details_that_support_needs() {
        let text =
            "SM-S918B S918BXXU3BWK5 boot.img 04E8:685D 2023-11 0x12349876 FW-BOOT-002 [14:32:01]";
        assert_eq!(Sanitizer::new().clean(text), text);
    }

    #[test]
    fn hides_registered_secrets_and_the_home_folder() {
        let mut sanitizer = Sanitizer::new().with_home("/home/someone");
        sanitizer.add_secret("ce0718271a2b");
        let clean = sanitizer.clean("/home/someone/Downloads ce0718271a2b");
        assert_eq!(clean, "~/Downloads ce••••••••2b");
    }

    #[test]
    fn short_values_are_hidden_completely() {
        assert_eq!(mask("abc"), "•••");
        assert_eq!(mask(""), "");
    }

    #[test]
    fn non_ascii_text_survives() {
        let text = "Memória • partição ção 日本";
        assert_eq!(Sanitizer::new().clean(text), text);
    }
}
