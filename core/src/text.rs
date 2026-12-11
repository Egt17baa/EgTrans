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

/// Palabras que no cuentan al buscar («Puente de Alcocer» encuentra «Puente Alcocer»).
const FILLER: [&str; 9] = ["de", "del", "la", "las", "los", "el", "y", "a", "en"];
/// Como mucho tantas palabras por búsqueda.
const MAX_WORDS: usize = 8;

/// Palabras de una búsqueda, normalizadas y sin las de relleno (salvo que solo haya esas).
pub fn search_words(query: &str) -> Vec<String> {
    let all: Vec<String> = normalize(query)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    let kept: Vec<String> = all
        .iter()
        .filter(|w| !FILLER.contains(&w.as_str()))
        .cloned()
        .collect();
    let mut words = if kept.is_empty() { all } else { kept };
    words.truncate(MAX_WORDS);
    words
}

/// Si cada palabra buscada es el principio de alguna palabra del nombre ya normalizado
/// (la misma regla que aplica el SQL de las búsquedas; la app tiene su copia en Kotlin).
#[cfg(test)]
pub fn matches_words(normalized_name: &str, words: &[String]) -> bool {
    !words.is_empty()
        && words.iter().all(|w| {
            normalized_name
                .split(' ')
                .any(|n| n.starts_with(w.as_str()))
        })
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
    fn search_words_skip_filler_words() {
        assert_eq!(search_words("Puente de Al"), ["puente", "al"]);
        assert_eq!(search_words("  Atocha-Cercanías "), ["atocha", "cercanias"]);
        // Si solo hay palabras de relleno, se buscan tal cual.
        assert_eq!(search_words("de la"), ["de", "la"]);
        assert!(search_words("  ").is_empty());
    }

    #[test]
    fn matches_every_word_anywhere() {
        let w = search_words("puente de al");
        assert!(matches_words("puente alcocer", &w));
        assert!(!matches_words("puente de vallecas", &w));
        assert!(matches_words("alcocer puente", &w));
    }

    #[test]
    fn prettifies() {
        assert_eq!(pretty_name("PLAZA DE CASTILLA"), "Plaza de Castilla");
        assert_eq!(pretty_name("Atocha"), "Atocha");
    }
}
