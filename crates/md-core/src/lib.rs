use prost::Message;

pub mod crypto;
pub mod device_code;
pub mod error;
pub mod framing;
pub mod identity;
pub mod settings;
pub mod util;

pub mod pb {
    include!(concat!(env!("OUT_DIR"), "/md.v1.rs"));
}

pub mod protocol {
    use super::*;

    pub fn encode_control(control: &pb::Control) -> Result<Vec<u8>> {
        let mut buf = Vec::new();
        control.encode(&mut buf).map_err(error::Error::from)?;
        Ok(buf)
    }

    pub fn decode_control(payload: &[u8]) -> Result<pb::Control> {
        pb::Control::decode(payload).map_err(error::Error::from)
    }

    pub fn control(msg: pb::control::Msg) -> pb::Control {
        pb::Control { msg: Some(msg) }
    }

    pub fn hello(
        version: u32,
        device_pub: Vec<u8>,
        ephemeral_pub: Vec<u8>,
        nonce: Vec<u8>,
        platform: String,
    ) -> pb::Control {
        control(pb::control::Msg::Hello(pb::Hello {
            version,
            device_pub,
            ephemeral_pub,
            nonce,
            platform,
            caps: vec!["h264".into(), "clipboard".into()],
        }))
    }

    pub fn hello_ack(
        version: u32,
        device_pub: Vec<u8>,
        ephemeral_pub: Vec<u8>,
        nonce: Vec<u8>,
        sig: Vec<u8>,
        platform: String,
    ) -> pb::Control {
        control(pb::control::Msg::HelloAck(pb::HelloAck {
            version,
            device_pub,
            ephemeral_pub,
            nonce,
            sig,
            platform,
            caps: vec!["h264".into(), "clipboard".into()],
        }))
    }

    pub fn ping(t_ms: u64) -> pb::Control {
        control(pb::control::Msg::Ping(pb::Ping { t_ms }))
    }

    pub fn pong(t_ms: u64) -> pb::Control {
        control(pb::control::Msg::Pong(pb::Pong { t_ms }))
    }

    pub fn bye(reason: &str) -> pb::Control {
        control(pb::control::Msg::Bye(pb::Bye {
            reason: reason.to_string(),
        }))
    }
}

pub use error::{Error, Result};
