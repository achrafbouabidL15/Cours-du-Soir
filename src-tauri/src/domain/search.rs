/// Normalizes Arabic and French text for instant forgiving search.
/// Strips Arabic diacritics/tatweel, unifies alef/ya/ta-marbuta/hamza variants,
/// removes French accents, lowercases, and collapses spaces.
pub fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;

    for ch in input.chars() {
        // Strip Arabic tashkeel / diacritics / tatweel
        if matches!(ch, '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}') {
            continue;
        }
        // Strip common Unicode combining marks
        if matches!(ch, '\u{0300}'..='\u{036F}') {
            continue;
        }

        let mapped: &str = match ch {
            'أ' | 'إ' | 'آ' | 'ٱ' | 'ٲ' | 'ٳ' => "ا",
            'ى' => "ي",
            'ة' => "ه",
            'ؤ' => "و",
            'ئ' => "ي",
            'ء' => "",
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' | 'À' | 'Â' | 'Ä' | 'Á' | 'Ã' | 'Å' => "a",
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => "e",
            'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => "i",
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' => "o",
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "u",
            'ç' | 'Ç' => "c",
            'ñ' | 'Ñ' => "n",
            'ÿ' | 'Ÿ' => "y",
            'œ' | 'Œ' => "oe",
            'æ' | 'Æ' => "ae",
            c if c.is_whitespace() => " ",
            _ => {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
                prev_space = false;
                continue;
            }
        };

        if mapped == " " {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else if !mapped.is_empty() {
            out.push_str(mapped);
            prev_space = false;
        }
    }

    out.trim_end().to_string()
}

/// Normalizes a phone number to digits (converting +212/00212 prefixes to leading 0).
pub fn normalize_phone(input: &str) -> String {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if let Some(rest) = digits.strip_prefix("00212") {
        format!("0{rest}")
    } else if digits.starts_with("212") && digits.len() >= 11 {
        format!("0{}", &digits[3..])
    } else {
        digits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_arabic_hamza_and_tashkeel() {
        assert_eq!(normalize_text("أَحْمَدُ"), normalize_text("احمد"));
        assert_eq!(normalize_text("إِبْرَاهِيم"), normalize_text("ابراهيم"));
        assert_eq!(normalize_text("فاطِمةُ"), normalize_text("فاطمه"));
        assert_eq!(normalize_text("مُصْطَفَى"), normalize_text("مصطفي"));
    }

    #[test]
    fn normalizes_french_accents() {
        assert_eq!(normalize_text("Élodie François"), "elodie francois");
        assert_eq!(normalize_text("Céline  Noël"), "celine noel");
    }

    #[test]
    fn normalizes_moroccan_phones() {
        assert_eq!(normalize_phone("06 12-34 56 78"), "0612345678");
        assert_eq!(normalize_phone("+212 6 12 34 56 78"), "0612345678");
        assert_eq!(normalize_phone("00212712345678"), "0712345678");
    }
}
