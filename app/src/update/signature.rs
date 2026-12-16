//! Whose file an update is (Part II §18, docs/self-update.md "The signature"): every release file comes with a
//! minisign signature, `<file>.minisig`, made on dunkelherzmann's Mac by `scripts/release.sh` with a key that never leaves
//! it. This copy carries the public halves (`keys/*.pub`) and takes an update only when one of them signed that very
//! file: its bytes, under its own name. The SHA-256 check says the file is whole; this says it is ours.

use std::io::Read;
use std::path::Path;

use minisign_verify::{PublicKey, Signature};

/// What a file's signature is named in its release: the file's name and this.
pub const SUFFIX: &str = ".minisig";
/// The most a signature file may hold. An Ed25519 one is about 300 bytes and an SLH-DSA one 11 KB.
pub const MAX_BYTES: usize = 32 * 1024;

/// The keys this copy takes updates from, as `minisign -G` writes them. Key 1 signs the releases. Key 2 is the
/// spare: it has signed nothing, and is here so that a release signed with it can drop a lost or leaked key 1
/// (docs/self-update.md, "Changing the key"). A key is removed only in a release that every copy can still check.
const OURS: &[&str] = &[include_str!("keys/hdm-update-1.pub"), include_str!("keys/hdm-update-2.pub")];

/// Public keys an update may be signed with.
#[derive(Clone, Debug)]
pub struct Keys(Vec<PublicKey>);

impl Keys {
    /// The keys built into this copy.
    pub fn ours() -> Keys {
        Keys::parse(OURS).expect("the built-in update keys are minisign public keys (update::signature's tests)")
    }

    /// Keys from the text of minisign public key files (a comment line, then the key).
    pub fn parse(files: &[&str]) -> Result<Keys, String> {
        let keys: Result<Vec<PublicKey>, String> = files.iter().map(|f| PublicKey::decode(f).map_err(|e| e.to_string())).collect();
        keys.map(Keys)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Reads a signature file's text for the release file `name`. None unless it is a signature by one of these
    /// keys that names that file: a signature we made for another file (an older version's, another system's)
    /// can't stand in for this one's. What it says is only proven by `Signed::is_for`.
    pub fn signature(&self, text: &str, name: &str) -> Option<Signed> {
        let signature = Signature::decode(text).ok()?;
        // Its key's number and kind; a legacy signature (the whole file signed, not its hash) is never ours.
        let keys: Vec<PublicKey> = self.0.iter().filter(|k| k.verify_stream(&signature).is_ok()).cloned().collect();
        let names_it = signature.trusted_comment().split('\t').any(|field| field.strip_prefix("file:") == Some(name));
        (!keys.is_empty() && names_it).then_some(Signed { keys, signature })
    }
}

/// A signature that says it is ours and for the file asked about, still to be proven against the file's bytes.
pub struct Signed {
    /// The keys with the signature's number: one, unless two keys ever share a number.
    keys: Vec<PublicKey>,
    signature: Signature,
}

impl Signed {
    /// Whether the file at `path` is the one signed: its bytes and the signature's own words about it (the name
    /// `Keys::signature` read) both carry the key's signature.
    pub fn is_for(&self, path: &Path) -> std::io::Result<bool> {
        for key in &self.keys {
            let Ok(mut verifier) = key.verify_stream(&self.signature) else { continue };
            let mut file = std::fs::File::open(path)?;
            let mut buffer = vec![0u8; 256 * 1024];
            loop {
                let n = file.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                verifier.update(&buffer[..n]);
            }
            if verifier.finalize().is_ok() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_copy_carries_two_different_ed25519_keys() {
        let keys = Keys::ours();
        assert_eq!(keys.len(), 2, "the key that signs releases and the spare");
        assert_ne!(keys.0[0], keys.0[1]);
        for file in OURS {
            let key = file.lines().nth(1).unwrap();
            assert!(key.starts_with("RW") && key.len() == 56, "an Ed25519 public key, never a secret one: {key}");
            assert_eq!(file.lines().count(), 2);
        }
    }

    #[test]
    fn text_that_is_no_key_is_refused() {
        assert!(Keys::parse(&["untrusted comment: x\nnot a key\n"]).is_err());
        assert!(Keys::parse(&[""]).is_err());
        assert!(Keys::parse(&[]).unwrap().is_empty());
    }
}
