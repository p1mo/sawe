use std::fmt;
use std::str::FromStr;

use crate::SitemapError;

/// `<changefreq>` value from the sitemap protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeFreq {
    /// The page changes on every access.
    Always,
    /// The page changes hourly.
    Hourly,
    /// The page changes daily.
    Daily,
    /// The page changes weekly.
    Weekly,
    /// The page changes monthly.
    Monthly,
    /// The page changes yearly.
    Yearly,
    /// The page is archived.
    Never,
}

impl ChangeFreq {
    /// Protocol spelling (`weekly`, not `Weekly`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Hourly => "hourly",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
            Self::Never => "never",
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "always" => Self::Always,
            "hourly" => Self::Hourly,
            "daily" => Self::Daily,
            "weekly" => Self::Weekly,
            "monthly" => Self::Monthly,
            "yearly" => Self::Yearly,
            "never" => Self::Never,
            _ => return None,
        })
    }
}

impl fmt::Display for ChangeFreq {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for ChangeFreq {
    type Err = SitemapError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value).ok_or_else(|| SitemapError::ChangeFreq {
            value: value.to_owned(),
        })
    }
}

/// A sitemap `<priority>` in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Priority(f32);

impl Priority {
    /// Accept a finite priority in the protocol range.
    ///
    /// # Errors
    ///
    /// Returns [`SitemapError::Priority`] when `value` is non-finite or outside `0.0..=1.0`.
    pub fn new(value: f32) -> Result<Self, SitemapError> {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(SitemapError::Priority { priority: value })
        }
    }

    /// The numeric priority.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    pub(crate) fn format(self) -> String {
        let scaled = (self.0 * 1000.0).round() / 1000.0;
        let mut text = format!("{scaled:.3}");
        while text.contains('.') && text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.push('0');
        }
        text
    }
}

/// `YYYY-MM-DD` or a W3C datetime as required by sitemaps.org.
#[must_use]
pub fn is_w3c_datetime(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 10 || !is_date(&bytes[..10]) {
        return false;
    }
    if bytes.len() == 10 {
        return true;
    }
    if bytes.get(10) != Some(&b'T') || bytes.len() < 16 || !is_hhmm(&bytes[11..16]) {
        return false;
    }
    let mut index = 16;
    if bytes.get(index) == Some(&b':') {
        if bytes.len() < index + 3 || !is_digits(&bytes[index + 1..index + 3]) {
            return false;
        }
        index += 3;
        if bytes.get(index) == Some(&b'.') {
            index += 1;
            let start = index;
            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
            if index == start {
                return false;
            }
        }
    }
    timezone(&bytes[index..])
}

fn is_date(bytes: &[u8]) -> bool {
    bytes.len() == 10
        && is_digits(&bytes[0..4])
        && bytes[4] == b'-'
        && is_month(&bytes[5..7])
        && bytes[7] == b'-'
        && is_day(&bytes[8..10])
}

fn is_month(bytes: &[u8]) -> bool {
    matches!(bytes, [b'0', b'1'..=b'9'] | [b'1', b'0'..=b'2'])
}

fn is_day(bytes: &[u8]) -> bool {
    matches!(
        bytes,
        [b'0', b'1'..=b'9'] | [b'1'..=b'2', b'0'..=b'9'] | [b'3', b'0'..=b'1']
    )
}

fn is_hhmm(bytes: &[u8]) -> bool {
    bytes.len() == 5 && is_hour(&bytes[0..2]) && bytes[2] == b':' && is_minute(&bytes[3..5])
}

fn is_hour(bytes: &[u8]) -> bool {
    matches!(bytes, [b'0'..=b'1', b'0'..=b'9'] | [b'2', b'0'..=b'3'])
}

fn is_minute(bytes: &[u8]) -> bool {
    matches!(bytes, [b'0'..=b'5', b'0'..=b'9'])
}

fn is_digits(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit)
}

fn timezone(bytes: &[u8]) -> bool {
    if bytes == b"Z" {
        return true;
    }
    if bytes.len() != 6 || !matches!(bytes[0], b'+' | b'-') {
        return false;
    }
    is_hhmm(&bytes[1..])
}
