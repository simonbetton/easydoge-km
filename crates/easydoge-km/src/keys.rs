use bip39::{Language as Bip39Language, Mnemonic, WordCount};
use bitcoin::bip32::{DerivationPath, Xpriv as BtcXpriv, Xpub as BtcXpub};
use bitcoin::secp256k1::{All, PublicKey, Secp256k1, SecretKey};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::Deref;
use std::str::FromStr;
use unicode_normalization::UnicodeNormalization;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::encoding::{base58check_decode, p2pkh_address, wif};
use crate::{Error, Network, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    English,
    SimplifiedChinese,
    TraditionalChinese,
    Czech,
    French,
    Italian,
    Japanese,
    Korean,
    Portuguese,
    Spanish,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MnemonicOptions {
    pub language: Language,
    pub word_count: usize,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct GeneratedMnemonic {
    pub phrase: String,
    #[zeroize(skip)]
    pub language: Language,
    #[zeroize(skip)]
    pub word_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountKeySet {
    pub network: Network,
    pub account: u32,
    pub account_path: String,
    pub xpriv: Xpriv,
    pub xpub: Xpub,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathAddress {
    pub network: Network,
    pub path: String,
    pub public_key_hex: String,
    pub address: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AddressKind {
    P2pkh,
    P2sh,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressInfo {
    pub network: Network,
    pub kind: AddressKind,
    pub payload_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtendedKeyInfo {
    pub network: Network,
    pub depth: u8,
    pub parent_fingerprint_hex: String,
    pub child_number: u32,
    pub public_key_hex: Option<String>,
    pub private_key_redacted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifInfo {
    pub network: Network,
    pub public_key_hex: String,
    pub address: String,
    pub compressed: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Xpriv {
    #[zeroize(skip)]
    pub network: Network,
    pub encoded: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Xpub {
    pub network: Network,
    pub encoded: String,
}

// `Debug` never prints the Seed Phrase. Serialization is the explicit
// export path and still carries it.
impl fmt::Debug for GeneratedMnemonic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeneratedMnemonic")
            .field("phrase", &"[redacted]")
            .field("language", &self.language)
            .field("word_count", &self.word_count)
            .finish()
    }
}

impl fmt::Debug for Xpriv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Xpriv")
            .field("network", &self.network)
            .field("encoded", &"[redacted]")
            .finish()
    }
}

impl fmt::Debug for Xpub {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Xpub")
            .field("network", &self.network)
            .field("encoded", &self.encoded)
            .finish()
    }
}

impl Default for MnemonicOptions {
    fn default() -> Self {
        Self {
            language: Language::English,
            word_count: 24,
        }
    }
}

impl Language {
    fn to_bip39(self) -> Bip39Language {
        match self {
            Language::English => Bip39Language::English,
            Language::SimplifiedChinese => Bip39Language::SimplifiedChinese,
            Language::TraditionalChinese => Bip39Language::TraditionalChinese,
            Language::Czech => Bip39Language::Czech,
            Language::French => Bip39Language::French,
            Language::Italian => Bip39Language::Italian,
            Language::Japanese => Bip39Language::Japanese,
            Language::Korean => Bip39Language::Korean,
            Language::Portuguese => Bip39Language::Portuguese,
            Language::Spanish => Bip39Language::Spanish,
        }
    }
}

impl FromStr for Language {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().replace('_', "-").as_str() {
            "english" | "en" => Ok(Language::English),
            "simplified-chinese" | "chinese-simplified" | "zh-hans" => {
                Ok(Language::SimplifiedChinese)
            }
            "traditional-chinese" | "chinese-traditional" | "zh-hant" => {
                Ok(Language::TraditionalChinese)
            }
            "czech" | "cs" => Ok(Language::Czech),
            "french" | "fr" => Ok(Language::French),
            "italian" | "it" => Ok(Language::Italian),
            "japanese" | "ja" => Ok(Language::Japanese),
            "korean" | "ko" => Ok(Language::Korean),
            "portuguese" | "pt" => Ok(Language::Portuguese),
            "spanish" | "es" => Ok(Language::Spanish),
            other => Err(Error::InvalidLanguage(other.to_owned())),
        }
    }
}

pub fn generate_mnemonic(options: MnemonicOptions) -> Result<GeneratedMnemonic> {
    let word_count = match options.word_count {
        12 => WordCount::Words12,
        15 => WordCount::Words15,
        18 => WordCount::Words18,
        21 => WordCount::Words21,
        24 => WordCount::Words24,
        count => return Err(Error::InvalidWordCount(count)),
    };
    let mnemonic = Mnemonic::generate_in(options.language.to_bip39(), word_count)
        .map_err(|err| Error::Crypto(err.to_string()))?;
    Ok(GeneratedMnemonic {
        phrase: mnemonic_phrase(&mnemonic),
        language: options.language,
        word_count: options.word_count,
    })
}

pub fn validate_mnemonic(phrase: &str, language: Language) -> Result<bool> {
    let normalized = normalize(phrase);
    Ok(Mnemonic::parse_in_normalized(language.to_bip39(), normalized.as_str()).is_ok())
}

pub fn mnemonic_to_seed_hex(
    phrase: &str,
    passphrase: Option<&str>,
    language: Language,
) -> Result<String> {
    let mnemonic = parse_mnemonic(phrase, language)?;
    let passphrase = normalize(passphrase.unwrap_or_default());
    let seed = Zeroizing::new(mnemonic.to_seed_normalized(&passphrase));
    Ok(hex::encode(seed.as_slice()))
}

pub fn account_xpriv_from_mnemonic(
    phrase: &str,
    passphrase: Option<&str>,
    language: Language,
    network: Network,
    account: u32,
) -> Result<AccountKeySet> {
    let mnemonic = parse_mnemonic(phrase, language)?;
    let passphrase = normalize(passphrase.unwrap_or_default());
    let seed = Zeroizing::new(mnemonic.to_seed_normalized(&passphrase));
    let secp = Secp256k1::new();
    let master = ErasingXpriv::new(
        BtcXpriv::new_master(network.bip32_kind(), seed.as_slice())
            .map_err(|err| Error::Crypto(err.to_string()))?,
    );
    let account_path = format!("m/44'/3'/{}'", account);
    let path = DerivationPath::from_str(&account_path)
        .map_err(|err| Error::InvalidDerivationPath(err.to_string()))?;
    let account_key = ErasingXpriv::new(
        master
            .derive_priv(&secp, &path)
            .map_err(|err| Error::Crypto(err.to_string()))?,
    );
    let account_xpub = BtcXpub::from_priv(&secp, &account_key);
    Ok(AccountKeySet {
        network,
        account,
        account_path,
        xpriv: Xpriv {
            network,
            encoded: encode_xpriv(network, &account_key),
        },
        xpub: Xpub {
            network,
            encoded: encode_xpub(network, &account_xpub),
        },
    })
}

pub fn derive_path_from_xpriv(xpriv: &Xpriv, path: &str) -> Result<Xpriv> {
    let key = decode_xpriv(xpriv.network, &xpriv.encoded)?;
    let secp = Secp256k1::new();
    let path = parse_path(path)?;
    let child = ErasingXpriv::new(
        key.derive_priv(&secp, &path)
            .map_err(|err| Error::Crypto(err.to_string()))?,
    );
    Ok(Xpriv {
        network: xpriv.network,
        encoded: encode_xpriv(xpriv.network, &child),
    })
}

pub fn derive_path_from_xpub(xpub: &Xpub, path: &str) -> Result<Xpub> {
    if path_contains_hardened(path) {
        return Err(Error::HardenedPublicDerivation(path.to_owned()));
    }
    let key = decode_xpub(xpub.network, &xpub.encoded)?;
    let secp = Secp256k1::new();
    let path = parse_path(path)?;
    let child = key
        .derive_pub(&secp, &path)
        .map_err(|err| Error::Crypto(err.to_string()))?;
    Ok(Xpub {
        network: xpub.network,
        encoded: encode_xpub(xpub.network, &child),
    })
}

pub fn xpub_from_xpriv(xpriv: &Xpriv) -> Result<Xpub> {
    let key = decode_xpriv(xpriv.network, &xpriv.encoded)?;
    let secp = Secp256k1::new();
    let xpub = BtcXpub::from_priv(&secp, &key);
    Ok(Xpub {
        network: xpriv.network,
        encoded: encode_xpub(xpriv.network, &xpub),
    })
}

pub fn derive_address_from_xpriv(xpriv: &Xpriv, path: &str) -> Result<PathAddress> {
    let child = decode_xpriv(xpriv.network, &derive_path_from_xpriv(xpriv, path)?.encoded)?;
    let secp = Secp256k1::new();
    let public_key = PublicKey::from_secret_key(&secp, &child.private_key);
    let public_key_hex = hex::encode(public_key.serialize());
    Ok(PathAddress {
        network: xpriv.network,
        path: path.to_owned(),
        public_key_hex,
        address: p2pkh_address(xpriv.network, &public_key.serialize()),
    })
}

pub fn derive_address_from_xpub(xpub: &Xpub, path: &str) -> Result<PathAddress> {
    let child = decode_xpub(xpub.network, &derive_path_from_xpub(xpub, path)?.encoded)?;
    let public_key_hex = hex::encode(child.public_key.serialize());
    Ok(PathAddress {
        network: xpub.network,
        path: path.to_owned(),
        public_key_hex,
        address: p2pkh_address(xpub.network, &child.public_key.serialize()),
    })
}

pub fn wif_from_xpriv(xpriv: &Xpriv) -> Result<String> {
    let key = decode_xpriv(xpriv.network, &xpriv.encoded)?;
    let secret_bytes = Zeroizing::new(key.private_key.secret_bytes());
    Ok(wif(xpriv.network, &secret_bytes, true))
}

pub fn address_from_wif(network: Network, wif_value: &str) -> Result<WifInfo> {
    let key = WifKey::parse(wif_value, network)?;
    let secp = Secp256k1::new();
    let public_key_bytes = key.public_key_bytes(&secp);
    Ok(WifInfo {
        network,
        public_key_hex: hex::encode(&public_key_bytes),
        address: p2pkh_address(network, &public_key_bytes),
        compressed: key.compressed,
    })
}

pub fn validate_address(network: Network, address: &str) -> Result<bool> {
    let data = match base58check_decode(address) {
        Ok(data) => data,
        Err(_) => return Ok(false),
    };
    if data.len() != 21 {
        return Ok(false);
    }
    let prefix = data[0];
    let prefixes = network.prefixes();
    Ok(prefix == prefixes.p2pkh || prefix == prefixes.p2sh)
}

pub fn inspect_address(address: &str) -> Result<Vec<AddressInfo>> {
    let data = match base58check_decode(address) {
        Ok(data) => data,
        Err(_) => return Ok(Vec::new()),
    };
    if data.len() != 21 {
        return Ok(Vec::new());
    }

    let prefix = data[0];
    let payload_hex = hex::encode(&data[1..]);
    let mut matches = Vec::new();
    for network in [Network::Mainnet, Network::Testnet, Network::Regtest] {
        let prefixes = network.prefixes();
        let kind = if prefix == prefixes.p2pkh {
            Some(AddressKind::P2pkh)
        } else if prefix == prefixes.p2sh {
            Some(AddressKind::P2sh)
        } else {
            None
        };
        if let Some(kind) = kind {
            matches.push(AddressInfo {
                network,
                kind,
                payload_hex: payload_hex.clone(),
            });
        }
    }
    Ok(matches)
}

pub fn inspect_xpriv(xpriv: &Xpriv) -> Result<ExtendedKeyInfo> {
    let key = decode_xpriv(xpriv.network, &xpriv.encoded)?;
    let secp = Secp256k1::new();
    let public = PublicKey::from_secret_key(&secp, &key.private_key);
    Ok(ExtendedKeyInfo {
        network: xpriv.network,
        depth: key.depth,
        parent_fingerprint_hex: hex::encode(key.parent_fingerprint),
        child_number: key.child_number.into(),
        public_key_hex: Some(hex::encode(public.serialize())),
        private_key_redacted: true,
    })
}

pub fn inspect_xpub(xpub: &Xpub) -> Result<ExtendedKeyInfo> {
    let key = decode_xpub(xpub.network, &xpub.encoded)?;
    Ok(ExtendedKeyInfo {
        network: xpub.network,
        depth: key.depth,
        parent_fingerprint_hex: hex::encode(key.parent_fingerprint),
        child_number: key.child_number.into(),
        public_key_hex: Some(hex::encode(key.public_key.serialize())),
        private_key_redacted: false,
    })
}

pub(crate) fn parse_mnemonic(phrase: &str, language: Language) -> Result<Mnemonic> {
    let normalized = normalize(phrase);
    Mnemonic::parse_in_normalized(language.to_bip39(), normalized.as_str())
        .map_err(|err| Error::InvalidKey(err.to_string()))
}

/// NFKD-normalizes a Seed Phrase or passphrase into a buffer that is wiped
/// when dropped. The buffer is sized before it is filled, so it never
/// reallocates and leaves no partial copy of the secret on the heap.
pub(crate) fn normalize(value: &str) -> Zeroizing<String> {
    let len = value.nfkd().map(char::len_utf8).sum();
    let mut normalized = Zeroizing::new(String::with_capacity(len));
    normalized.extend(value.nfkd());
    normalized
}

/// Renders the Seed Phrase as space-separated words into a buffer sized
/// before it is filled, so no partial copy of the phrase is left behind by a
/// reallocation. The caller owns the returned text.
fn mnemonic_phrase(mnemonic: &Mnemonic) -> String {
    let len = mnemonic.words().map(|word| word.len() + 1).sum::<usize>();
    let mut phrase = String::with_capacity(len);
    for word in mnemonic.words() {
        if !phrase.is_empty() {
            phrase.push(' ');
        }
        phrase.push_str(word);
    }
    phrase
}

pub(crate) fn parse_path(path: &str) -> Result<DerivationPath> {
    DerivationPath::from_str(path).map_err(|err| Error::InvalidDerivationPath(err.to_string()))
}

fn path_contains_hardened(path: &str) -> bool {
    path.split('/')
        .skip(1)
        .any(|segment| segment.ends_with('\'') || segment.ends_with('h') || segment.ends_with('H'))
}

pub(crate) fn encode_xpriv(network: Network, xpriv: &BtcXpriv) -> String {
    let mut data = Zeroizing::new(xpriv.encode());
    data[0..4].copy_from_slice(&network.prefixes().xpriv);
    bs58::encode(data.as_slice()).with_check().into_string()
}

pub(crate) fn encode_xpub(network: Network, xpub: &BtcXpub) -> String {
    let mut data = xpub.encode();
    data[0..4].copy_from_slice(&network.prefixes().xpub);
    bs58::encode(data).with_check().into_string()
}

/// A decoded Extended Private Key that erases its private key and chain code
/// when dropped. `bitcoin::bip32::Xpriv` is `Copy` and has no destructor, so
/// every decoded or derived key is held in this wrapper. Borrow through it;
/// never copy the inner value out with `*`.
pub(crate) struct ErasingXpriv(BtcXpriv);

impl ErasingXpriv {
    pub(crate) fn new(key: BtcXpriv) -> Self {
        Self(key)
    }
}

impl Deref for ErasingXpriv {
    type Target = BtcXpriv;

    fn deref(&self) -> &BtcXpriv {
        &self.0
    }
}

impl Drop for ErasingXpriv {
    fn drop(&mut self) {
        self.0.private_key.non_secure_erase();
        let chain_code: &mut [u8] = self.0.chain_code.as_mut();
        chain_code.zeroize();
    }
}

pub(crate) fn decode_xpriv(network: Network, encoded: &str) -> Result<ErasingXpriv> {
    let mut data = decode_extended_key_bytes(encoded)?;
    // BIP32 serializes private key data as a zero marker followed by the scalar.
    if data[45] != 0 {
        return Err(Error::InvalidKey(
            "extended private key payload must use the zero key marker".to_owned(),
        ));
    }
    let prefixes = network.prefixes();
    if data[0..4] == prefixes.xpriv {
        data[0..4].copy_from_slice(match network {
            Network::Mainnet => &[0x04, 0x88, 0xad, 0xe4],
            Network::Testnet | Network::Regtest => &[0x04, 0x35, 0x83, 0x94],
        });
        BtcXpriv::decode(&data)
            .map(ErasingXpriv::new)
            .map_err(|err| Error::InvalidKey(err.to_string()))
    } else if is_legacy_xpriv(&data[0..4]) {
        data[0..4].copy_from_slice(match network {
            Network::Mainnet => &[0x04, 0x88, 0xad, 0xe4],
            Network::Testnet | Network::Regtest => &[0x04, 0x35, 0x83, 0x94],
        });
        BtcXpriv::decode(&data)
            .map(ErasingXpriv::new)
            .map_err(|err| Error::InvalidKey(err.to_string()))
    } else {
        Err(Error::InvalidKey(
            "extended private key prefix does not match network".to_owned(),
        ))
    }
}

pub(crate) fn decode_xpub(network: Network, encoded: &str) -> Result<BtcXpub> {
    let mut data = decode_extended_key_bytes(encoded)?;
    let prefixes = network.prefixes();
    if data[0..4] == prefixes.xpub {
        data[0..4].copy_from_slice(match network {
            Network::Mainnet => &[0x04, 0x88, 0xb2, 0x1e],
            Network::Testnet | Network::Regtest => &[0x04, 0x35, 0x87, 0xcf],
        });
        BtcXpub::decode(&data).map_err(|err| Error::InvalidKey(err.to_string()))
    } else if is_legacy_xpub(&data[0..4]) {
        data[0..4].copy_from_slice(match network {
            Network::Mainnet => &[0x04, 0x88, 0xb2, 0x1e],
            Network::Testnet | Network::Regtest => &[0x04, 0x35, 0x87, 0xcf],
        });
        BtcXpub::decode(&data).map_err(|err| Error::InvalidKey(err.to_string()))
    } else {
        Err(Error::InvalidKey(
            "extended public key prefix does not match network".to_owned(),
        ))
    }
}

fn decode_extended_key_bytes(encoded: &str) -> Result<Zeroizing<Vec<u8>>> {
    let data = Zeroizing::new(base58check_decode(encoded)?);
    if data.len() != 78 {
        return Err(Error::InvalidKey(format!(
            "extended key payload must be 78 bytes, got {}",
            data.len()
        )));
    }
    // The parent fingerprint and child number are both zero for a master key.
    if data[4] == 0 && data[5..13] != [0; 8] {
        return Err(Error::InvalidKey(
            "master extended key must have zero parent fingerprint and child number".to_owned(),
        ));
    }
    Ok(data)
}

fn is_legacy_xpriv(prefix: &[u8]) -> bool {
    prefix == [0x04, 0x88, 0xad, 0xe4] || prefix == [0x04, 0x35, 0x83, 0x94]
}

fn is_legacy_xpub(prefix: &[u8]) -> bool {
    prefix == [0x04, 0x88, 0xb2, 0x1e] || prefix == [0x04, 0x35, 0x87, 0xcf]
}

/// A private key imported from WIF, together with the public-key form the
/// WIF commits to. A WIF without the `0x01` suffix owns the address of the
/// 65-byte uncompressed public key, so the flag must travel with the key.
pub(crate) struct WifKey {
    pub(crate) secret_key: SecretKey,
    pub(crate) compressed: bool,
}

impl WifKey {
    pub(crate) fn parse(value: &str, network: Network) -> Result<Self> {
        let data = Zeroizing::new(base58check_decode(value)?);
        if data.first().copied() != Some(network.prefixes().wif) {
            return Err(Error::InvalidKey(
                "WIF prefix does not match network".to_owned(),
            ));
        }
        let compressed = match data.len() {
            33 => false,
            34 if data[33] == 1 => true,
            _ => return Err(Error::InvalidKey("invalid WIF payload length".to_owned())),
        };
        let secret_key = SecretKey::from_slice(&data[1..33])
            .map_err(|err| Error::InvalidKey(err.to_string()))?;
        Ok(Self {
            secret_key,
            compressed,
        })
    }

    /// The public key serialized in the WIF's own form: 33 bytes (prefix
    /// `02`/`03`) when compressed, 65 bytes (prefix `04`) otherwise.
    pub(crate) fn public_key_bytes(&self, secp: &Secp256k1<All>) -> Vec<u8> {
        serialize_public_key(
            &PublicKey::from_secret_key(secp, &self.secret_key),
            self.compressed,
        )
    }
}

impl Drop for WifKey {
    fn drop(&mut self) {
        self.secret_key.non_secure_erase();
    }
}

/// Serializes a public key as 33 compressed bytes or 65 uncompressed bytes.
pub(crate) fn serialize_public_key(public_key: &PublicKey, compressed: bool) -> Vec<u8> {
    if compressed {
        public_key.serialize().to_vec()
    } else {
        public_key.serialize_uncompressed().to_vec()
    }
}
