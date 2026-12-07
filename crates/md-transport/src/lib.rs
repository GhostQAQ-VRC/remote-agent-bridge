use md_core::crypto::{
    self, CipherState, EphemeralKey, DIR_CONTROLLER, DIR_HOST, PROTOCOL_VERSION,
};
use md_core::error::{Error, Result};
use md_core::framing::{self, Frame, FrameType};
use md_core::identity::Identity;
use md_core::pb;
use md_core::protocol;
use md_core::util::platform_name;
use std::time::Duration;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;

pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct PeerHandshake {
    pub device_pub: [u8; 32],
    pub platform: String,
    pub sas: String,
    pub device_id: String,
}

pub struct SecureReader {
    stream: OwnedReadHalf,
    cipher: CipherState,
}

pub struct SecureWriter {
    stream: OwnedWriteHalf,
    cipher: CipherState,
}

impl SecureReader {
    pub async fn read_frame(&mut self) -> Result<Frame> {
        let frame = framing::read_frame(&mut self.stream).await?;
        let payload = self.cipher.open(&frame.payload)?;
        Ok(Frame {
            frame_type: frame.frame_type,
            flags: frame.flags,
            payload,
        })
    }

    pub async fn read_control(&mut self) -> Result<pb::Control> {
        let frame = self.read_frame().await?;
        if frame.frame_type != FrameType::Control {
            return Err(Error::Protocol(format!(
                "expected control frame, got {:?}",
                frame.frame_type
            )));
        }
        protocol::decode_control(&frame.payload)
    }
}

impl SecureWriter {
    pub async fn write_frame(
        &mut self,
        frame_type: FrameType,
        flags: u16,
        payload: &[u8],
    ) -> Result<()> {
        let sealed = self.cipher.seal(payload)?;
        framing::write_frame(&mut self.stream, frame_type, flags, &sealed).await
    }

    pub async fn write_control(&mut self, control: &pb::Control) -> Result<()> {
        let payload = protocol::encode_control(control)?;
        self.write_frame(FrameType::Control, 0, &payload).await
    }

    pub async fn write_video(&mut self, packet: &[u8]) -> Result<()> {
        self.write_frame(FrameType::Video, 0, packet).await
    }
}

pub struct SecureConnection {
    pub reader: SecureReader,
    pub writer: SecureWriter,
    pub peer: PeerHandshake,
}

fn to_array<const N: usize>(bytes: &[u8], what: &str) -> Result<[u8; N]> {
    bytes
        .try_into()
        .map_err(|_| Error::Protocol(format!("{what} must be {N} bytes")))
}

fn parse_hello(control: pb::Control) -> Result<(pb::Hello, [u8; 32])> {
    let pb::control::Msg::Hello(hello) = control
        .msg
        .ok_or_else(|| Error::Protocol("empty control message".into()))?
    else {
        return Err(Error::Protocol("expected Hello".into()));
    };
    if hello.version != PROTOCOL_VERSION {
        return Err(Error::Protocol(format!(
            "unsupported protocol version {}",
            hello.version
        )));
    }
    let pubkey: [u8; 32] = hello
        .device_pub
        .as_slice()
        .try_into()
        .map_err(|_| Error::Protocol("device public key must be 32 bytes".into()))?;
    if hello.ephemeral_pub.len() != 32 || hello.nonce.len() != 16 {
        return Err(Error::Protocol("malformed Hello key material".into()));
    }
    Ok((hello, pubkey))
}

fn parse_hello_ack(control: pb::Control) -> Result<pb::HelloAck> {
    let pb::control::Msg::HelloAck(ack) = control
        .msg
        .ok_or_else(|| Error::Protocol("empty control message".into()))?
    else {
        return Err(Error::Protocol("expected HelloAck".into()));
    };
    if ack.version != PROTOCOL_VERSION {
        return Err(Error::Protocol(format!(
            "unsupported protocol version {}",
            ack.version
        )));
    }
    if ack.device_pub.len() != 32
        || ack.ephemeral_pub.len() != 32
        || ack.nonce.len() != 16
        || ack.sig.len() != 64
    {
        return Err(Error::Protocol("malformed HelloAck key material".into()));
    }
    Ok(ack)
}

fn split(
    stream: TcpStream,
    session_key: [u8; 32],
    send_dir: u8,
    recv_dir: u8,
) -> (SecureReader, SecureWriter) {
    let (read_half, write_half) = stream.into_split();
    (
        SecureReader {
            stream: read_half,
            cipher: CipherState::new(&session_key, recv_dir),
        },
        SecureWriter {
            stream: write_half,
            cipher: CipherState::new(&session_key, send_dir),
        },
    )
}

/// Controller side: sends Hello, verifies the host's signature, returns a secure channel.
pub async fn client_handshake(
    mut stream: TcpStream,
    identity: &Identity,
) -> Result<SecureConnection> {
    let ephemeral = EphemeralKey::generate();
    let nonce_c = crypto::random_nonce();
    let hello = protocol::hello(
        PROTOCOL_VERSION,
        identity.public_key.to_vec(),
        ephemeral.public().to_vec(),
        nonce_c.to_vec(),
        platform_name().to_string(),
    );
    let payload = protocol::encode_control(&hello)?;
    framing::write_frame(&mut stream, FrameType::Control, 0, &payload).await?;

    let ack_frame = tokio::time::timeout(HANDSHAKE_TIMEOUT, framing::read_frame(&mut stream))
        .await
        .map_err(|_| Error::Protocol("handshake timed out".into()))??;
    if ack_frame.frame_type != FrameType::Control {
        return Err(Error::Protocol("expected HelloAck control frame".into()));
    }
    let ack = parse_hello_ack(protocol::decode_control(&ack_frame.payload)?)?;

    let host_pub = to_array::<32>(&ack.device_pub, "host public key")?;
    let host_eph = to_array::<32>(&ack.ephemeral_pub, "host ephemeral key")?;
    let host_nonce = to_array::<16>(&ack.nonce, "host nonce")?;
    let verifying = ed25519_dalek::VerifyingKey::from_bytes(&host_pub)
        .map_err(|e| Error::Crypto(format!("invalid host key: {e}")))?;

    let transcript = crypto::transcript(
        &identity.public_key,
        &ephemeral.public(),
        &nonce_c,
        &host_pub,
        &host_eph,
        &host_nonce,
    );
    if !crypto::verify_transcript(&verifying, &transcript, &ack.sig) {
        return Err(Error::Crypto("host signature verification failed".into()));
    }

    let shared = ephemeral.diffie_hellman(&host_eph)?;
    let key = crypto::derive_session_key(
        &shared,
        &nonce_c,
        &host_nonce,
        &identity.public_key,
        &host_pub,
    );
    let sas = crypto::sas_code(&identity.public_key, &host_pub);
    let device_id = md_core::device_code::format(&md_core::device_code::from_public_key(&host_pub));

    let (reader, writer) = split(stream, key, DIR_CONTROLLER, DIR_HOST);
    Ok(SecureConnection {
        reader,
        writer,
        peer: PeerHandshake {
            device_pub: host_pub,
            platform: ack.platform,
            sas,
            device_id,
        },
    })
}

/// Host side: reads Hello, signs the transcript and returns a secure channel.
pub async fn host_handshake(
    mut stream: TcpStream,
    identity: &Identity,
) -> Result<SecureConnection> {
    let hello_frame = tokio::time::timeout(HANDSHAKE_TIMEOUT, framing::read_frame(&mut stream))
        .await
        .map_err(|_| Error::Protocol("handshake timed out".into()))??;
    if hello_frame.frame_type != FrameType::Control {
        return Err(Error::Protocol("expected Hello control frame".into()));
    }
    let (hello, controller_pub) = parse_hello(protocol::decode_control(&hello_frame.payload)?)?;
    let controller_eph = to_array::<32>(&hello.ephemeral_pub, "controller ephemeral key")?;
    let controller_nonce = to_array::<16>(&hello.nonce, "controller nonce")?;

    let ephemeral = EphemeralKey::generate();
    let nonce_h = crypto::random_nonce();
    let transcript = crypto::transcript(
        &controller_pub,
        &controller_eph,
        &controller_nonce,
        &identity.public_key,
        &ephemeral.public(),
        &nonce_h,
    );
    let sig = identity.sign_transcript(&transcript);

    let ack = protocol::hello_ack(
        PROTOCOL_VERSION,
        identity.public_key.to_vec(),
        ephemeral.public().to_vec(),
        nonce_h.to_vec(),
        sig.to_vec(),
        platform_name().to_string(),
    );
    let payload = protocol::encode_control(&ack)?;
    framing::write_frame(&mut stream, FrameType::Control, 0, &payload).await?;

    let shared = ephemeral.diffie_hellman(&controller_eph)?;
    let key = crypto::derive_session_key(
        &shared,
        &controller_nonce,
        &nonce_h,
        &controller_pub,
        &identity.public_key,
    );
    let sas = crypto::sas_code(&controller_pub, &identity.public_key);
    let device_id =
        md_core::device_code::format(&md_core::device_code::from_public_key(&controller_pub));

    let (reader, writer) = split(stream, key, DIR_HOST, DIR_CONTROLLER);
    Ok(SecureConnection {
        reader,
        writer,
        peer: PeerHandshake {
            device_pub: controller_pub,
            platform: hello.platform,
            sas,
            device_id,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_core::pb;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn handshake_and_encrypted_control_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let host_identity = Identity::from_seed([1u8; 32]);
        let controller_identity = Identity::from_seed([2u8; 32]);

        let host_task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut conn = host_handshake(stream, &host_identity).await.unwrap();
            let control = conn.reader.read_control().await.unwrap();
            let pb::control::Msg::AuthReq(req) = control.msg.unwrap() else {
                panic!("expected auth request");
            };
            assert_eq!(req.password, "secret");
            conn.writer
                .write_control(&protocol::control(pb::control::Msg::AuthResp(
                    pb::AuthResponse {
                        ok: true,
                        error: String::new(),
                        need_2fa: false,
                        permission: "control".into(),
                        peer: None,
                    },
                )))
                .await
                .unwrap();
            conn.peer.sas.clone()
        });

        let stream = TcpStream::connect(addr).await.unwrap();
        let mut conn = client_handshake(stream, &controller_identity)
            .await
            .unwrap();
        let sas = conn.peer.sas.clone();
        conn.writer
            .write_control(&protocol::control(pb::control::Msg::AuthReq(
                pb::AuthRequest {
                    password: "secret".into(),
                    request_2fa: false,
                    totp: String::new(),
                    client_name: "test".into(),
                    permission: "control".into(),
                },
            )))
            .await
            .unwrap();
        let control = conn.reader.read_control().await.unwrap();
        let pb::control::Msg::AuthResp(resp) = control.msg.unwrap() else {
            panic!("expected auth response");
        };
        assert!(resp.ok);
        assert_eq!(sas, host_task.await.unwrap());
        assert_eq!(sas.len(), 7);
    }
}
