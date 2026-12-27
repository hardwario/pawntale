// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An invitation as a short text that can be sent in any chat program, read aloud or shown as a QR code.
use std::{fmt, str::FromStr, sync::LazyLock};

use data_encoding::{Encoding, Specification};

use crate::PeerId;

const PREFIX: &str = "pawntale:";
/// The first byte, so that later programs can write other invitations.
const FORMAT: u8 = 1;
const SECRET: usize = 10;
const BYTES: usize = 1 + 32 + SECRET + 2;
/// Five bits for each letter. The numbers are chosen so that nothing is left over.
const LETTERS: usize = BYTES * 8 / 5;

/// Base32 with the letters of Crockford: no I, L, O and U, and whoever types them gets the digit that looks like it.
static LETTERING: LazyLock<Encoding> = LazyLock::new(|| {
    let mut s = Specification::new();
    s.symbols.push_str("0123456789ABCDEFGHJKMNPQRSTVWXYZ");
    s.translate.from.push_str("abcdefghjkmnpqrstvwxyzoOiIlL");
    s.translate.to.push_str("ABCDEFGHJKMNPQRSTVWXYZ001111");
    s.encoding().expect("the alphabet is valid")
});

/// Lets whoever has it play one game with the player who made it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Invitation {
    pub peer: PeerId,
    pub(crate) secret: [u8; SECRET],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadInvitation {
    /// There is no invitation in this text.
    NotFound,
    /// The end is missing.
    TooShort,
    /// At least one letter is wrong.
    Mistyped,
    /// Made by a newer version of the game.
    TooNew,
}

impl fmt::Display for BadInvitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotFound => "this is not an invitation",
            Self::TooShort => "the invitation is not complete",
            Self::Mistyped => "the invitation has a typing error",
            Self::TooNew => "the invitation comes from a newer version",
        })
    }
}
impl std::error::Error for BadInvitation {}

/// CRC-16/CCITT finds every wrong letter and every two letters that changed places.
fn checksum(bytes: &[u8]) -> [u8; 2] {
    let mut crc = 0xffff_u16;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 == 0 { crc << 1 } else { crc << 1 ^ 0x1021 };
        }
    }
    crc.to_be_bytes()
}

impl Invitation {
    pub(crate) fn new(peer: PeerId) -> Self {
        let mut secret = [0; SECRET];
        getrandom::fill(&mut secret).expect("the system has random numbers");
        Self { peer, secret }
    }

    pub(crate) fn secret(&self) -> String {
        LETTERING.encode(&self.secret)
    }
}

impl fmt::Display for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut bytes = vec![FORMAT];
        bytes.extend(self.peer.as_bytes());
        bytes.extend(self.secret);
        bytes.extend(checksum(&bytes));
        write!(f, "{PREFIX}{}", LETTERING.encode(&bytes))
    }
}

/// The secret must not end up in a log.
impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Invitation({})", self.peer.fmt_short())
    }
}

impl FromStr for Invitation {
    type Err = BadInvitation;

    fn from_str(s: &str) -> Result<Self, BadInvitation> {
        parse_invitation(s)
    }
}

/// Finds an invitation in a text. Capital letters, spaces, line breaks and hyphens do not matter, and there may be
/// other text around it.
pub fn parse_invitation(text: &str) -> Result<Invitation, BadInvitation> {
    let lower = text.to_ascii_lowercase();
    let start = lower.rfind(PREFIX).map(|i| i + PREFIX.len());
    let letters: String = lower[start.unwrap_or(0)..]
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .take_while(char::is_ascii_alphanumeric)
        .take(LETTERS)
        .collect();
    if letters.len() < LETTERS {
        // Without the word in front it could be anything.
        return Err(if start.is_some() { BadInvitation::TooShort } else { BadInvitation::NotFound });
    }
    let wrong = if start.is_some() { BadInvitation::Mistyped } else { BadInvitation::NotFound };
    let bytes = LETTERING.decode(letters.as_bytes()).map_err(|_| wrong)?;
    let (content, sum) = bytes.split_at(BYTES - 2);
    if checksum(content) != sum {
        return Err(wrong);
    }
    if content[0] != FORMAT {
        return Err(BadInvitation::TooNew);
    }
    let peer =
        content[1..33].try_into().ok().and_then(|id| PeerId::from_bytes(id).ok()).ok_or(BadInvitation::Mistyped)?;
    let secret = content[33..].try_into().map_err(|_| BadInvitation::Mistyped)?;
    Ok(Invitation { peer, secret })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invitation() -> Invitation {
        Invitation { peer: iroh::SecretKey::from_bytes(&[7; 32]).public(), secret: *b"0123456789" }
    }

    #[test]
    fn there_and_back() {
        let text = invitation().to_string();
        assert_eq!(text.len(), PREFIX.len() + 72);
        assert_eq!(parse_invitation(&text), Ok(invitation()));
        assert_ne!(Invitation::new(invitation().peer).secret, Invitation::new(invitation().peer).secret);
    }

    #[test]
    fn it_does_not_matter_how_it_was_pasted() {
        let text = invitation().to_string();
        let code = &text[PREFIX.len()..];
        let groups: Vec<_> = code.as_bytes().chunks(6).map(|c| String::from_utf8_lossy(c)).collect();
        for pasted in [
            text.to_uppercase(),
            text.to_lowercase(),
            format!("Come and play! {text}\nSee you, Ema"),
            format!("PAWNTALE: {}", groups.join(" ")),
            format!("  {}-\r\n{}  ", &text[..40], &text[40..]),
            format!("{PREFIX}{}", code.replace('0', "o").replace('1', "l")),
            code.to_owned(),
        ] {
            assert_eq!(parse_invitation(&pasted), Ok(invitation()), "{pasted}");
        }
    }

    #[test]
    fn typing_errors_are_recognised() {
        let text = invitation().to_string();
        let letters: Vec<char> = text.chars().collect();
        for i in PREFIX.len()..letters.len() {
            for wrong in ['0', 'A', 'Z', '7'] {
                let mut t = letters.clone();
                t[i] = wrong;
                if t != letters {
                    assert_eq!(parse_invitation(&t.iter().collect::<String>()), Err(BadInvitation::Mistyped));
                }
            }
            if i + 1 < letters.len() && letters[i] != letters[i + 1] {
                let mut t = letters.clone();
                t.swap(i, i + 1);
                assert_eq!(parse_invitation(&t.iter().collect::<String>()), Err(BadInvitation::Mistyped));
            }
        }
    }

    #[test]
    fn other_texts_are_not_invitations() {
        let text = invitation().to_string();
        assert_eq!(parse_invitation(""), Err(BadInvitation::NotFound));
        assert_eq!(parse_invitation("Ahoj, čau, ěščřžý"), Err(BadInvitation::NotFound));
        assert_eq!(parse_invitation(&"word ".repeat(40)), Err(BadInvitation::NotFound));
        assert_eq!(parse_invitation(&text[..text.len() - 1]), Err(BadInvitation::TooShort));
        assert_eq!(parse_invitation("pawntale:"), Err(BadInvitation::TooShort));
        let mut bytes = vec![2];
        bytes.extend([5; 42]);
        bytes.extend(checksum(&bytes));
        assert_eq!(parse_invitation(&format!("{PREFIX}{}", LETTERING.encode(&bytes))), Err(BadInvitation::TooNew));
    }

    #[test]
    fn the_secret_stays_out_of_logs() {
        assert!(!format!("{:?}", invitation()).contains(&invitation().secret()));
    }
}
