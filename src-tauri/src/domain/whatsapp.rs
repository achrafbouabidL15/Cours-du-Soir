/// Converts a Moroccan phone number (06/07/05 or +212/00212) to international `212...` format.
pub fn moroccan_whatsapp_phone(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    if let Some(rest) = digits.strip_prefix("00212") {
        let rest = rest.trim_start_matches('0');
        return if rest.len() == 9 {
            Some(format!("212{rest}"))
        } else {
            None
        };
    }
    if let Some(rest) = digits.strip_prefix("212") {
        let rest = rest.trim_start_matches('0');
        return if rest.len() == 9 {
            Some(format!("212{rest}"))
        } else {
            None
        };
    }
    if (digits.starts_with("06") || digits.starts_with("07") || digits.starts_with("05"))
        && digits.len() == 10
    {
        return Some(format!("212{}", &digits[1..]));
    }
    if (digits.starts_with('6') || digits.starts_with('7')) && digits.len() == 9 {
        return Some(format!("212{digits}"));
    }
    if digits.len() >= 10 {
        Some(digits)
    } else {
        None
    }
}

pub fn render_template(
    template: &str,
    name: &str,
    from_dmy: &str,
    to_dmy: &str,
    amount_str: &str,
) -> String {
    template
        .replace("{الاسم}", name)
        .replace("{من}", from_dmy)
        .replace("{إلى}", to_dmy)
        .replace("{المبلغ}", amount_str)
        .replace("{nom}", name)
        .replace("{du}", from_dmy)
        .replace("{au}", to_dmy)
        .replace("{montant}", amount_str)
}

pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

pub fn build_wa_url(raw_phone: &str, message: &str) -> Option<String> {
    let intl = moroccan_whatsapp_phone(raw_phone)?;
    let encoded = percent_encode(message);
    Some(format!("https://wa.me/{intl}?text={encoded}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_moroccan_numbers_to_international() {
        assert_eq!(
            moroccan_whatsapp_phone("06 12 34 56 78"),
            Some("212612345678".into())
        );
        assert_eq!(
            moroccan_whatsapp_phone("07-98-76-54-32"),
            Some("212798765432".into())
        );
        assert_eq!(
            moroccan_whatsapp_phone("+212 6 12 34 56 78"),
            Some("212612345678".into())
        );
        assert_eq!(
            moroccan_whatsapp_phone("00212712345678"),
            Some("212712345678".into())
        );
        assert_eq!(moroccan_whatsapp_phone(""), None);
    }

    #[test]
    fn builds_encoded_wa_me_link() {
        let url = build_wa_url("0612345678", "سلام 200").unwrap();
        assert!(url.starts_with("https://wa.me/212612345678?text="));
        assert!(url.contains("200"));
    }
}
