use std::io::{Read, Write};
use anyhow::{Result, Context, bail};

/// Trait for types that can be encoded/decoded as binary data
pub trait BinaryData: Sized {
    /// Encode this value into binary format
    fn encode(&self, writer: &mut dyn Write) -> Result<()>;

    /// Decode a value from binary format
    fn decode(reader: &mut dyn Read) -> Result<Self>;
}

/// Write a u64 value using ULEB128 (unsigned Little Endian Base 128) encoding
///
/// ULEB128 uses 7 bits per byte for data, with the high bit indicating continuation:
/// - High bit = 1: more bytes follow
/// - High bit = 0: this is the last byte
pub fn write_uleb128(writer: &mut dyn Write, mut value: u64) -> Result<()> {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;

        if value != 0 {
            byte |= 0x80; // Set continuation bit
        }

        writer.write_all(&[byte])?;

        if value == 0 {
            break;
        }
    }
    Ok(())
}

/// Read a u64 value using ULEB128 encoding
pub fn read_uleb128(reader: &mut dyn Read) -> Result<u64> {
    let mut result = 0u64;
    let mut shift = 0;

    loop {
        if shift >= 64 {
            bail!("ULEB128 value too large");
        }

        let mut byte = [0u8];
        reader.read_exact(&mut byte)
            .context("Failed to read ULEB128 byte")?;

        let byte = byte[0];
        result |= ((byte & 0x7F) as u64) << shift;

        if byte & 0x80 == 0 {
            break;
        }

        shift += 7;
    }

    Ok(result)
}

// Implement BinaryData for primitive types

impl BinaryData for u8 {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        writer.write_all(&[*self])?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut buf = [0u8];
        reader.read_exact(&mut buf)?;
        Ok(buf[0])
    }
}

impl BinaryData for u16 {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        write_uleb128(writer, *self as u64)
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let val = read_uleb128(reader)?;
        Ok(val as u16)
    }
}

impl BinaryData for u32 {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        write_uleb128(writer, *self as u64)
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let val = read_uleb128(reader)?;
        Ok(val as u32)
    }
}

impl BinaryData for u64 {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        write_uleb128(writer, *self)
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        read_uleb128(reader)
    }
}

impl BinaryData for i32 {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        writer.write_all(&self.to_le_bytes())?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut buf = [0u8; 4];
        reader.read_exact(&mut buf)?;
        Ok(i32::from_le_bytes(buf))
    }
}

impl BinaryData for f32 {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        writer.write_all(&self.to_le_bytes())?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut buf = [0u8; 4];
        reader.read_exact(&mut buf)?;
        Ok(f32::from_le_bytes(buf))
    }
}

impl BinaryData for f64 {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        writer.write_all(&self.to_le_bytes())?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut buf = [0u8; 8];
        reader.read_exact(&mut buf)?;
        Ok(f64::from_le_bytes(buf))
    }
}

impl BinaryData for bool {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        writer.write_all(&[if *self { 1 } else { 0 }])?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut buf = [0u8];
        reader.read_exact(&mut buf)?;
        Ok(buf[0] != 0)
    }
}

impl BinaryData for String {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        let bytes = self.as_bytes();
        write_uleb128(writer, bytes.len() as u64)?;
        writer.write_all(bytes)?;
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let len = read_uleb128(reader)? as usize;
        let mut buf = vec![0u8; len];
        reader.read_exact(&mut buf)?;
        String::from_utf8(buf).context("Invalid UTF-8 string")
    }
}

impl<T: BinaryData> BinaryData for Vec<T> {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        write_uleb128(writer, self.len() as u64)?;
        for item in self {
            item.encode(writer)?;
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let len = read_uleb128(reader)? as usize;
        let mut vec = Vec::with_capacity(len);
        for _ in 0..len {
            vec.push(T::decode(reader)?);
        }
        Ok(vec)
    }
}

impl<T: BinaryData> BinaryData for Option<T> {
    fn encode(&self, writer: &mut dyn Write) -> Result<()> {
        match self {
            Some(val) => {
                writer.write_all(&[1])?;
                val.encode(writer)?;
            }
            None => {
                writer.write_all(&[0])?;
            }
        }
        Ok(())
    }

    fn decode(reader: &mut dyn Read) -> Result<Self> {
        let mut buf = [0u8];
        reader.read_exact(&mut buf)?;

        if buf[0] == 0 {
            Ok(None)
        } else {
            Ok(Some(T::decode(reader)?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uleb128_encoding() {
        let test_cases = vec![
            (0u64, vec![0x00]),
            (1u64, vec![0x01]),
            (127u64, vec![0x7F]),
            (128u64, vec![0x80, 0x01]),
            (129u64, vec![0x81, 0x01]),
            (16383u64, vec![0xFF, 0x7F]),
            (16384u64, vec![0x80, 0x80, 0x01]),
        ];

        for (value, expected) in test_cases {
            let mut buf = Vec::new();
            write_uleb128(&mut buf, value).unwrap();
            assert_eq!(buf, expected, "Encoding {} failed", value);
        }
    }

    #[test]
    fn test_uleb128_decoding() {
        let test_cases = vec![
            (vec![0x00], 0u64),
            (vec![0x7F], 127u64),
            (vec![0x80, 0x01], 128u64),
            (vec![0xFF, 0x7F], 16383u64),
            (vec![0x80, 0x80, 0x01], 16384u64),
        ];

        for (bytes, expected) in test_cases {
            let mut cursor = &bytes[..];
            let value = read_uleb128(&mut cursor).unwrap();
            assert_eq!(value, expected, "Decoding {:?} failed", bytes);
        }
    }

    #[test]
    fn test_uleb128_roundtrip() {
        let values = vec![0, 1, 127, 128, 255, 256, 16383, 16384, 65535, 65536, u32::MAX as u64];

        for value in values {
            let mut buf = Vec::new();
            write_uleb128(&mut buf, value).unwrap();

            let mut cursor = &buf[..];
            let decoded = read_uleb128(&mut cursor).unwrap();

            assert_eq!(value, decoded, "Roundtrip failed for {}", value);
        }
    }

    #[test]
    fn test_primitive_types() {
        // Test u32
        let mut buf = Vec::new();
        let val = 12345u32;
        val.encode(&mut buf).unwrap();
        let decoded = u32::decode(&mut &buf[..]).unwrap();
        assert_eq!(val, decoded);

        // Test String
        let mut buf = Vec::new();
        let val = "Hello, Rust!".to_string();
        val.encode(&mut buf).unwrap();
        let decoded = String::decode(&mut &buf[..]).unwrap();
        assert_eq!(val, decoded);

        // Test bool
        let mut buf = Vec::new();
        true.encode(&mut buf).unwrap();
        let decoded = bool::decode(&mut &buf[..]).unwrap();
        assert_eq!(true, decoded);
    }

    #[test]
    fn test_vec_encoding() {
        let mut buf = Vec::new();
        let values = vec![1u32, 2, 3, 100, 200];
        values.encode(&mut buf).unwrap();

        let decoded = Vec::<u32>::decode(&mut &buf[..]).unwrap();
        assert_eq!(values, decoded);
    }

    #[test]
    fn test_option_encoding() {
        // Test Some
        let mut buf = Vec::new();
        let val = Some(42u32);
        val.encode(&mut buf).unwrap();
        let decoded = Option::<u32>::decode(&mut &buf[..]).unwrap();
        assert_eq!(val, decoded);

        // Test None
        let mut buf = Vec::new();
        let val: Option<u32> = None;
        val.encode(&mut buf).unwrap();
        let decoded = Option::<u32>::decode(&mut &buf[..]).unwrap();
        assert_eq!(val, decoded);
    }
}
