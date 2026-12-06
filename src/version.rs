//! Version parsing, comparison and date formatting.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub core: (u64, u64, u64),
    pub pre: Option<Vec<PrePart>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrePart {
    Num(u64),
    Text(String),
}

impl Ord for PrePart {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (PrePart::Num(a), PrePart::Num(b)) => a.cmp(b),
            (PrePart::Num(_), PrePart::Text(_)) => std::cmp::Ordering::Less,
            (PrePart::Text(_), PrePart::Num(_)) => std::cmp::Ordering::Greater,
            (PrePart::Text(a), PrePart::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PrePart {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.core
            .cmp(&other.core)
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => std::cmp::Ordering::Equal,
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn is_platform_suffix(s: &str) -> bool {
    matches!(
        s,
        "macos" | "mac" | "darwin" | "arm64" | "aarch64" | "universal" | "x86_64" | "amd64"
            | "x64" | "osx" | "apple"
    )
}

pub fn parse_version(s: &str) -> Option<Version> {
    let bytes = s.as_bytes();
    let mut i = bytes.iter().position(|b| b.is_ascii_digit())?;
    let mut parts = [0u64; 3];
    let mut used = 0usize;
    while i < bytes.len() && used < 3 {
        if bytes[i].is_ascii_digit() {
            let mut n = 0u64;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                n = n.saturating_mul(10).saturating_add((bytes[i] - b'0') as u64);
                i += 1;
            }
            parts[used] = n;
            used += 1;
        } else if bytes[i] == b'.' && used > 0 && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            i += 1;
        } else {
            break;
        }
    }
    if used == 0 {
        return None;
    }
    let pre = s[i..].trim().strip_prefix('-').and_then(|rest| {
        let tokens: Vec<PrePart> = rest
            .split('+')
            .next()
            .unwrap_or(rest)
            .trim()
            .to_ascii_lowercase()
            .split(|c: char| c == '.' || c == '-' || c == '_')
            .filter(|t| !t.is_empty() && !is_platform_suffix(t))
            .map(|t| t.parse::<u64>().map(PrePart::Num).unwrap_or_else(|_| PrePart::Text(t.to_string())))
            .collect();
        (!tokens.is_empty()).then_some(tokens)
    });
    Some(Version {
        core: (parts[0], parts[1], parts[2]),
        pre,
    })
}

pub fn clean_tag(tag: &str) -> String {
    match parse_version(tag) {
        Some(v) => {
            let base = format!("{}.{}.{}", v.core.0, v.core.1, v.core.2);
            match v.pre {
                Some(parts) => {
                    let s: Vec<String> = parts
                        .iter()
                        .map(|p| match p {
                            PrePart::Num(n) => n.to_string(),
                            PrePart::Text(t) => t.clone(),
                        })
                        .collect();
                    format!("{base}-{}", s.join("."))
                }
                None => base,
            }
        }
        None => tag.trim_start_matches('v').to_string(),
    }
}

pub fn fmt_date(iso: &str) -> String {
    let mut parts = iso.splitn(3, '-');
    let (Some(y), Some(m), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
        return "未知".to_string();
    };
    let d = rest.split(|c: char| !c.is_ascii_digit()).next().unwrap_or("");
    if y.is_empty() || m.is_empty() || d.is_empty() {
        return "未知".to_string();
    }
    format!("{y}年{}月{}日", m.trim_start_matches('0'), d.trim_start_matches('0'))
}
