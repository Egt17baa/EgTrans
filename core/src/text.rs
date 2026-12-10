//! Normalización de texto para búsquedas sin acentos ni mayúsculas.

pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true;
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if c == ' ' {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim_end().to_string()
}

/// Pone en formato título los nombres que algunos feeds dan en MAYÚSCULAS.
pub fn pretty_name(s: &str) -> String {
    let s = s.trim();
    let has_lower = s.chars().any(char::is_lowercase);
    if has_lower {
        return s.to_string();
    }
    const SMALL: [&str; 9] = ["de", "del", "la", "las", "los", "el", "y", "a", "en"];
    s.split(' ')
        .enumerate()
        .map(|(i, w)| {
            let lw = w.to_lowercase();
            if i > 0 && SMALL.contains(&lw.as_str()) {
                lw
            } else {
                let mut cs = lw.chars();
                match cs.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes() {
        assert_eq!(normalize("  Atocha-Cercanías  "), "atocha cercanias");
        assert_eq!(normalize("ALCALÁ DE HENARES"), "alcala de henares");
        assert_eq!(normalize("Logroño"), "logrono");
    }

    #[test]
    fn prettifies() {
        assert_eq!(pretty_name("PLAZA DE CASTILLA"), "Plaza de Castilla");
        assert_eq!(pretty_name("Atocha"), "Atocha");
    }
}
