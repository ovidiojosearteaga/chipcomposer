//! Serde adapters for hardware-owned names.
//!
//! `nes-hardware` stays free of project-format dependencies. The domain carries
//! the serialized spelling for channels and regions.

pub(crate) mod channel {
    use nes_hardware::Channel;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<S>(channel: &Channel, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(channel.as_str())
    }

    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Channel, D::Error>
    where
        D: Deserializer<'de>,
    {
        let name = String::deserialize(deserializer)?;
        Channel::from_name(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown channel `{name}`")))
    }
}

pub(crate) mod region {
    use nes_hardware::Region;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<S>(region: &Region, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(region.as_str())
    }

    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Region, D::Error>
    where
        D: Deserializer<'de>,
    {
        let name = String::deserialize(deserializer)?;
        Region::from_name(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown region `{name}`")))
    }
}

pub(crate) mod option_sha256 {
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<S>(value: &Option<[u8; 32]>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(bytes) => serializer.serialize_some(&hex::encode(bytes)),
            None => serializer.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Option<[u8; 32]>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Option::<String>::deserialize(deserializer)?;
        match value {
            None => Ok(None),
            Some(text) => {
                let mut bytes = [0u8; 32];
                hex::decode_to_slice(&text, &mut bytes).map_err(|_| {
                    serde::de::Error::custom("expected a 64-character SHA-256 hex string")
                })?;
                Ok(Some(bytes))
            }
        }
    }
}
