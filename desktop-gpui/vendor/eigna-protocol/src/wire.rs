//! Binary frame codec (`EIGP` magic) and authenticated encrypted framing helpers.

use crate::crypto::aead_tag_len;
use crate::handshake::SessionCipher;
use crate::{ProtocolError, PROTOCOL_VERSION};

/// Four-byte binary frame magic header (`EIGP`).
pub const FRAME_MAGIC: [u8; 4] = *b"EIGP";

/// Fixed binary frame header length in bytes (`4 + 1 + 1 + 2 + 8 + 4`).
pub const FRAME_HEADER_LEN: usize = 20;

/// Maximum permitted binary frame payload length in bytes (16 MiB).
pub const MAX_FRAME_PAYLOAD_LEN: usize = 16 * 1024 * 1024;

/// Flag bit indicating that the frame payload is encrypted with [`SessionCipher`] (`AES-256-GCM`).
pub const FLAG_ENCRYPTED: u16 = 0x0001;

const ALLOWED_FLAGS_MASK: u16 = FLAG_ENCRYPTED;

/// Binary frame type discriminator byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FrameKind {
    /// Initiator handshake message (`ClientHello` JSON payload).
    ClientHello = 0x01,
    /// Responder handshake message (`ServerHello` JSON payload).
    ServerHello = 0x02,
    /// Application data frame (typically encrypted with `FLAG_ENCRYPTED`).
    Data = 0x03,
    /// Self-contained `eigna-envelope-v1` JSON payload.
    Envelope = 0x04,
    /// Keepalive ping frame.
    Ping = 0x05,
    /// Keepalive pong response frame.
    Pong = 0x06,
    /// Symmetric session ratchet rekey signal.
    Rekey = 0x07,
    /// Graceful session termination frame.
    Close = 0x08,
    /// Protocol error notification frame.
    Error = 0x7F,
}

impl FrameKind {
    /// Converts a wire discriminator byte into a [`FrameKind`].
    pub const fn from_u8(raw: u8) -> Result<Self, ProtocolError> {
        match raw {
            0x01 => Ok(Self::ClientHello),
            0x02 => Ok(Self::ServerHello),
            0x03 => Ok(Self::Data),
            0x04 => Ok(Self::Envelope),
            0x05 => Ok(Self::Ping),
            0x06 => Ok(Self::Pong),
            0x07 => Ok(Self::Rekey),
            0x08 => Ok(Self::Close),
            0x7F => Ok(Self::Error),
            other => Err(ProtocolError::FrameUnknownKind(other)),
        }
    }

    /// Returns the wire discriminator byte for this frame kind.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Binary wire frame for `eigna://` stream and datagram transports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Wire protocol version (`1` for `eigna-v1`).
    pub version: u8,
    /// Frame kind discriminator.
    pub kind: FrameKind,
    /// Frame flags bitmask (only [`FLAG_ENCRYPTED`] is defined in v1).
    pub flags: u16,
    /// Monotonic 64-bit frame sequence counter.
    pub sequence: u64,
    /// Raw or encrypted payload bytes (bounded to [`MAX_FRAME_PAYLOAD_LEN`]).
    pub payload: Vec<u8>,
}

impl Frame {
    /// Constructs a v1 frame with the given kind, flags, sequence, and payload.
    #[must_use]
    pub const fn new(kind: FrameKind, flags: u16, sequence: u64, payload: Vec<u8>) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            kind,
            flags,
            sequence,
            payload,
        }
    }

    /// Serializes the 20-byte binary frame header (also used as AEAD AAD for encrypted frames).
    pub fn header_bytes(&self) -> Result<[u8; FRAME_HEADER_LEN], ProtocolError> {
        validate_header_fields(self.version, self.flags, self.payload.len())?;
        Ok(build_header_bytes(
            self.version,
            self.kind,
            self.flags,
            self.sequence,
            self.payload.len(),
        ))
    }
}

/// Encodes a [`Frame`] into its canonical binary wire representation.
pub fn encode_frame(frame: &Frame) -> Result<Vec<u8>, ProtocolError> {
    let header = frame.header_bytes()?;
    let mut out = Vec::with_capacity(FRAME_HEADER_LEN + frame.payload.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&frame.payload);
    Ok(out)
}

/// Decodes a single [`Frame`] from an exact byte slice, rejecting any trailing bytes.
pub fn decode_frame(bytes: &[u8]) -> Result<Frame, ProtocolError> {
    let (frame, consumed) = decode_frame_prefix(bytes)?;
    if consumed != bytes.len() {
        return Err(ProtocolError::FrameTrailingBytes);
    }
    Ok(frame)
}

/// Decodes the next [`Frame`] from the start of a stream buffer, returning `(frame, bytes_consumed)`.
pub fn decode_frame_prefix(bytes: &[u8]) -> Result<(Frame, usize), ProtocolError> {
    if bytes.len() < FRAME_HEADER_LEN {
        return Err(ProtocolError::FrameTruncated);
    }
    if bytes[0..4] != FRAME_MAGIC {
        return Err(ProtocolError::FrameBadMagic);
    }

    let version = bytes[4];
    if version != PROTOCOL_VERSION {
        return Err(ProtocolError::UnsupportedVersion {
            expected: PROTOCOL_VERSION,
            received: version,
        });
    }

    let kind = FrameKind::from_u8(bytes[5])?;
    let flags = u16::from_be_bytes([bytes[6], bytes[7]]);
    if (flags & !ALLOWED_FLAGS_MASK) != 0 {
        return Err(ProtocolError::FrameInvalidFlags(flags));
    }

    let sequence = u64::from_be_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    ]);
    let payload_len = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as usize;
    if payload_len > MAX_FRAME_PAYLOAD_LEN {
        return Err(ProtocolError::FrameOversized {
            len: payload_len,
            max: MAX_FRAME_PAYLOAD_LEN,
        });
    }

    let total_len =
        FRAME_HEADER_LEN
            .checked_add(payload_len)
            .ok_or(ProtocolError::FrameOversized {
                len: payload_len,
                max: MAX_FRAME_PAYLOAD_LEN,
            })?;
    if bytes.len() < total_len {
        return Err(ProtocolError::FrameTruncated);
    }

    let payload = bytes[FRAME_HEADER_LEN..total_len].to_vec();
    Ok((
        Frame {
            version,
            kind,
            flags,
            sequence,
            payload,
        },
        total_len,
    ))
}

/// Encrypts `plaintext` into an authenticated [`Frame`] bound to its 20-byte header as AAD.
pub fn encrypt_frame(
    cipher: &mut SessionCipher,
    kind: FrameKind,
    flags: u16,
    plaintext: &[u8],
) -> Result<Frame, ProtocolError> {
    let effective_flags = flags | FLAG_ENCRYPTED;
    if (effective_flags & !ALLOWED_FLAGS_MASK) != 0 {
        return Err(ProtocolError::FrameInvalidFlags(effective_flags));
    }

    let ciphertext_len =
        plaintext
            .len()
            .checked_add(aead_tag_len())
            .ok_or(ProtocolError::FrameOversized {
                len: usize::MAX,
                max: MAX_FRAME_PAYLOAD_LEN,
            })?;
    if ciphertext_len > MAX_FRAME_PAYLOAD_LEN {
        return Err(ProtocolError::FrameOversized {
            len: ciphertext_len,
            max: MAX_FRAME_PAYLOAD_LEN,
        });
    }

    let expected_seq = cipher.next_sequence();
    let header_aad = build_header_bytes(
        PROTOCOL_VERSION,
        kind,
        effective_flags,
        expected_seq,
        ciphertext_len,
    );

    let (seq, ciphertext) = cipher.seal_next(&header_aad, plaintext)?;
    debug_assert_eq!(seq, expected_seq);
    debug_assert_eq!(ciphertext.len(), ciphertext_len);

    Ok(Frame {
        version: PROTOCOL_VERSION,
        kind,
        flags: effective_flags,
        sequence: seq,
        payload: ciphertext,
    })
}

/// Authenticates and decrypts an encrypted [`Frame`] using `cipher`, verifying monotonic order
/// and header integrity via AEAD AAD.
pub fn decrypt_frame(cipher: &mut SessionCipher, frame: &Frame) -> Result<Vec<u8>, ProtocolError> {
    if (frame.flags & FLAG_ENCRYPTED) == 0 {
        return Err(ProtocolError::FrameInvalidFlags(frame.flags));
    }
    let header_aad = frame.header_bytes()?;
    cipher.open_at(frame.sequence, &header_aad, &frame.payload)
}

fn validate_header_fields(
    version: u8,
    flags: u16,
    payload_len: usize,
) -> Result<(), ProtocolError> {
    if version != PROTOCOL_VERSION {
        return Err(ProtocolError::UnsupportedVersion {
            expected: PROTOCOL_VERSION,
            received: version,
        });
    }
    if (flags & !ALLOWED_FLAGS_MASK) != 0 {
        return Err(ProtocolError::FrameInvalidFlags(flags));
    }
    if payload_len > MAX_FRAME_PAYLOAD_LEN {
        return Err(ProtocolError::FrameOversized {
            len: payload_len,
            max: MAX_FRAME_PAYLOAD_LEN,
        });
    }
    Ok(())
}

#[allow(clippy::cast_possible_truncation)]
fn build_header_bytes(
    version: u8,
    kind: FrameKind,
    flags: u16,
    sequence: u64,
    payload_len: usize,
) -> [u8; FRAME_HEADER_LEN] {
    let mut hdr = [0u8; FRAME_HEADER_LEN];
    hdr[0..4].copy_from_slice(&FRAME_MAGIC);
    hdr[4] = version;
    hdr[5] = kind.as_u8();
    hdr[6..8].copy_from_slice(&flags.to_be_bytes());
    hdr[8..16].copy_from_slice(&sequence.to_be_bytes());
    hdr[16..20].copy_from_slice(&(payload_len as u32).to_be_bytes());
    hdr
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::EignaIdentity;
    use crate::handshake::{ClientHandshakeState, ServerHello};
    use crate::uri::EignaUri;

    #[test]
    fn frame_encode_decode_roundtrip_and_prefix() {
        let frame = Frame::new(FrameKind::Ping, 0, 42, b"ping-body".to_vec());
        let encoded = encode_frame(&frame).expect("encode");
        assert_eq!(&encoded[0..4], b"EIGP");
        assert_eq!(encoded.len(), FRAME_HEADER_LEN + 9);

        let decoded = decode_frame(&encoded).expect("decode");
        assert_eq!(decoded, frame);

        // Stream prefix with trailing second frame
        let second = Frame::new(FrameKind::Pong, 0, 43, b"ok".to_vec());
        let mut stream = encoded.clone();
        stream.extend_from_slice(&encode_frame(&second).expect("encode 2"));

        assert_eq!(
            decode_frame(&stream).unwrap_err(),
            ProtocolError::FrameTrailingBytes
        );
        let (f1, n1) = decode_frame_prefix(&stream).expect("prefix 1");
        assert_eq!(f1, frame);
        let (f2, n2) = decode_frame_prefix(&stream[n1..]).expect("prefix 2");
        assert_eq!(f2, second);
        assert_eq!(n1 + n2, stream.len());
    }

    #[test]
    fn rejects_bad_magic_truncation_version_flags_kind_and_oversized() {
        let valid = encode_frame(&Frame::new(FrameKind::Data, 0, 0, b"abc".to_vec())).expect("enc");

        // Bad magic
        let mut bad_magic = valid.clone();
        bad_magic[0] = b'X';
        assert_eq!(
            decode_frame(&bad_magic).unwrap_err(),
            ProtocolError::FrameBadMagic
        );

        // Truncated header
        assert_eq!(
            decode_frame(&valid[..FRAME_HEADER_LEN - 1]).unwrap_err(),
            ProtocolError::FrameTruncated
        );

        // Truncated payload
        assert_eq!(
            decode_frame(&valid[..valid.len() - 1]).unwrap_err(),
            ProtocolError::FrameTruncated
        );

        // Unsupported version
        let mut bad_ver = valid.clone();
        bad_ver[4] = 2;
        assert_eq!(
            decode_frame(&bad_ver).unwrap_err(),
            ProtocolError::UnsupportedVersion {
                expected: 1,
                received: 2,
            }
        );

        // Unknown kind
        let mut bad_kind = valid.clone();
        bad_kind[5] = 0x55;
        assert_eq!(
            decode_frame(&bad_kind).unwrap_err(),
            ProtocolError::FrameUnknownKind(0x55)
        );

        // Reserved flag bit set
        let mut bad_flags = valid.clone();
        bad_flags[6] = 0x00;
        bad_flags[7] = 0x02;
        assert_eq!(
            decode_frame(&bad_flags).unwrap_err(),
            ProtocolError::FrameInvalidFlags(0x0002)
        );

        // Oversized declared payload length (> 16 MiB)
        let mut oversized = valid;
        let too_big = u32::try_from(MAX_FRAME_PAYLOAD_LEN).expect("max fits u32") + 1;
        oversized[16..20].copy_from_slice(&too_big.to_be_bytes());
        assert_eq!(
            decode_frame(&oversized).unwrap_err(),
            ProtocolError::FrameOversized {
                len: MAX_FRAME_PAYLOAD_LEN + 1,
                max: MAX_FRAME_PAYLOAD_LEN,
            }
        );
    }

    #[test]
    fn encrypted_frame_roundtrip_header_tamper_and_replay_rejection() {
        let client_id = EignaIdentity::generate().expect("client");
        let server_id = EignaIdentity::generate().expect("server");
        let uri: EignaUri = "eigna://base/coding-v1".parse().expect("uri");

        let (state, ch) = ClientHandshakeState::start(&client_id, &uri).expect("start");
        let (sh, mut server_sess) =
            ServerHello::respond(&server_id, &ch, &client_id.public_identity(), &uri)
                .expect("respond");
        let mut client_sess = state
            .finish(&sh, &server_id.public_identity())
            .expect("finish");

        let frame0 = encrypt_frame(&mut client_sess.tx, FrameKind::Data, 0, b"prompt payload")
            .expect("encrypt frame 0");
        assert_eq!(frame0.sequence, 0);
        assert_eq!(frame0.flags, FLAG_ENCRYPTED);

        let wire0 = encode_frame(&frame0).expect("encode 0");
        let decoded0 = decode_frame(&wire0).expect("decode 0");

        // Header tamper (change FrameKind from Data to Ping) MUST fail AEAD AAD check
        let mut tampered_header = decoded0.clone();
        tampered_header.kind = FrameKind::Ping;
        assert_eq!(
            decrypt_frame(&mut server_sess.rx, &tampered_header).unwrap_err(),
            ProtocolError::DecryptionFailed
        );

        // Valid decrypt succeeds
        let pt0 = decrypt_frame(&mut server_sess.rx, &decoded0).expect("decrypt 0");
        assert_eq!(pt0, b"prompt payload");

        // Replay of frame0 rejected
        assert_eq!(
            decrypt_frame(&mut server_sess.rx, &decoded0).unwrap_err(),
            ProtocolError::ReplayDetected {
                expected: 1,
                received: 0,
            }
        );

        // Unencrypted frame passed to decrypt_frame rejected
        let plain_frame = Frame::new(FrameKind::Data, 0, 1, b"not encrypted".to_vec());
        assert_eq!(
            decrypt_frame(&mut server_sess.rx, &plain_frame).unwrap_err(),
            ProtocolError::FrameInvalidFlags(0)
        );
    }
}
