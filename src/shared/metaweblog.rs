//! `MetaWeblog` XML-RPC client over the shared [`ApiClient`].
//!
//! Request envelopes are hand-serialized; responses are parsed with `quick-xml`.
//! Credentials come from [`crate::shared::config`] resolvers at the call site.

use std::time::Duration;

use quick_xml::escape::unescape as unescape_xml_entities;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde_json::{Map, Value as JsonValue};

use crate::shared::error::{Error, Result};
use crate::shared::http::ApiClient;
use crate::shared::urls;

/// XML-RPC value types used by Cnblogs `MetaWeblog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RpcValue {
    String(String),
    Int(i32),
    Boolean(bool),
    Base64(Vec<u8>),
    Struct(Vec<(String, Self)>),
    Array(Vec<Self>),
}

impl RpcValue {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    pub(crate) fn as_int(&self) -> Option<i32> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// JSON view for dry-run bodies (secret keys redacted by [`crate::shared::write_guard`]).
    pub(crate) fn to_json(&self) -> JsonValue {
        match self {
            Self::String(s) => JsonValue::String(s.clone()),
            Self::Int(n) => JsonValue::Number((*n).into()),
            Self::Boolean(b) => JsonValue::Bool(*b),
            Self::Base64(bytes) => {
                let mut map = Map::new();
                map.insert("bits".into(), JsonValue::String(encode_base64(bytes)));
                JsonValue::Object(map)
            }
            Self::Struct(members) => {
                let mut map = Map::new();
                for (name, value) in members {
                    map.insert(name.clone(), value.to_json());
                }
                JsonValue::Object(map)
            }
            Self::Array(items) => JsonValue::Array(items.iter().map(Self::to_json).collect()),
        }
    }
}

/// `MetaWeblog` XML-RPC transport using the shared `reqwest` client inside [`ApiClient`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct MetaWeblogClient<'a> {
    http: &'a ApiClient,
}

impl<'a> MetaWeblogClient<'a> {
    pub(crate) const fn new(http: &'a ApiClient) -> Self {
        Self { http }
    }

    /// `{metaweblog_base}/{blog_app}` (see [`urls::metaweblog_base`]).
    pub(crate) fn endpoint(blog_app: &str) -> String {
        format!(
            "{}/{}",
            urls::metaweblog_base(),
            blog_app.trim().trim_matches('/')
        )
    }

    /// Build the XML-RPC request body without sending it (for dry-run / tests).
    pub(crate) fn serialize_call(method: &str, params: &[RpcValue]) -> String {
        serialize_method_call(method, params)
    }

    /// POST a method call and parse the XML-RPC response value.
    pub(crate) async fn call(
        &self,
        blog_app: &str,
        method: &str,
        params: &[RpcValue],
        timeout: Option<Duration>,
    ) -> Result<RpcValue> {
        self.call_url(&Self::endpoint(blog_app), method, params, timeout)
            .await
    }

    /// Same as [`Self::call`] against an absolute URL (tests / custom endpoints).
    pub(crate) async fn call_url(
        &self,
        url: &str,
        method: &str,
        params: &[RpcValue],
        timeout: Option<Duration>,
    ) -> Result<RpcValue> {
        let body = serialize_method_call(method, params);
        let mut req = self
            .http
            .post(url)
            .header("Content-Type", "text/xml; charset=utf-8")?
            .body(body);
        if let Some(request_timeout) = timeout {
            req = req.timeout(request_timeout);
        }
        let text = req.text().await?;
        parse_method_response(&text)
    }
}

fn serialize_method_call(method: &str, params: &[RpcValue]) -> String {
    let mut out = String::with_capacity(256 + params.len() * 64);
    out.push_str(r#"<?xml version="1.0"?>"#);
    out.push_str("<methodCall>");
    out.push_str("<methodName>");
    out.push_str(&escape_xml(method));
    out.push_str("</methodName>");
    out.push_str("<params>");
    for param in params {
        out.push_str("<param><value>");
        write_value(&mut out, param);
        out.push_str("</value></param>");
    }
    out.push_str("</params></methodCall>");
    out
}

fn write_value(out: &mut String, value: &RpcValue) {
    match value {
        RpcValue::String(s) => {
            out.push_str("<string>");
            out.push_str(&escape_xml(s));
            out.push_str("</string>");
        }
        RpcValue::Int(n) => {
            out.push_str("<int>");
            out.push_str(&n.to_string());
            out.push_str("</int>");
        }
        RpcValue::Boolean(b) => {
            out.push_str("<boolean>");
            out.push(if *b { '1' } else { '0' });
            out.push_str("</boolean>");
        }
        RpcValue::Base64(bytes) => {
            out.push_str("<base64>");
            out.push_str(&encode_base64(bytes));
            out.push_str("</base64>");
        }
        RpcValue::Struct(members) => {
            out.push_str("<struct>");
            for (name, member) in members {
                out.push_str("<member><name>");
                out.push_str(&escape_xml(name));
                out.push_str("</name><value>");
                write_value(out, member);
                out.push_str("</value></member>");
            }
            out.push_str("</struct>");
        }
        RpcValue::Array(items) => {
            out.push_str("<array><data>");
            for item in items {
                out.push_str("<value>");
                write_value(out, item);
                out.push_str("</value>");
            }
            out.push_str("</data></array>");
        }
    }
}

/// Escape XML special characters in element text / attribute-safe strings.
pub(crate) fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn parse_method_response(xml: &str) -> Result<RpcValue> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"fault" => {
                    let fault = parse_value_after_fault(&mut reader)?;
                    return map_fault(fault);
                }
                b"param" => return parse_param_value(&mut reader),
                _ => {}
            },
            Ok(Event::Eof) => {
                return Err(Error::Decode(
                    "MetaWeblog response missing params/fault".into(),
                ));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn parse_param_value(reader: &mut Reader<&[u8]>) -> Result<RpcValue> {
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if e.local_name().as_ref() == b"value" => {
                return parse_value(reader);
            }
            Ok(Event::Eof) => {
                return Err(Error::Decode("MetaWeblog param missing value".into()));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn parse_value_after_fault(reader: &mut Reader<&[u8]>) -> Result<RpcValue> {
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if e.local_name().as_ref() == b"value" => {
                return parse_value(reader);
            }
            Ok(Event::Eof) => {
                return Err(Error::Decode("MetaWeblog fault missing value".into()));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn parse_value(reader: &mut Reader<&[u8]>) -> Result<RpcValue> {
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = e.local_name().as_ref().to_vec();
                return match tag.as_slice() {
                    b"string" | b"String" => Ok(RpcValue::String(read_text(reader, &tag)?)),
                    // Stored as string; callers parse with Cnblogs/WordPress datetime helpers.
                    b"dateTime.iso8601" | b"datetime.iso8601" => {
                        Ok(RpcValue::String(read_text(reader, &tag)?))
                    }
                    b"int" | b"i4" => {
                        let text = read_text(reader, &tag)?;
                        let n = text
                            .parse::<i32>()
                            .map_err(|err| Error::Decode(format!("MetaWeblog int: {err}")))?;
                        Ok(RpcValue::Int(n))
                    }
                    b"boolean" => {
                        let text = read_text(reader, &tag)?;
                        let b = match text.trim() {
                            "1" | "true" | "True" => true,
                            "0" | "false" | "False" => false,
                            other => {
                                return Err(Error::Decode(format!("MetaWeblog boolean: {other}")));
                            }
                        };
                        Ok(RpcValue::Boolean(b))
                    }
                    b"base64" => {
                        let text = read_text(reader, &tag)?;
                        let bytes = decode_base64(text.trim())
                            .map_err(|err| Error::Decode(format!("MetaWeblog base64: {err}")))?;
                        Ok(RpcValue::Base64(bytes))
                    }
                    b"struct" => parse_struct(reader),
                    b"array" => parse_array(reader),
                    other => Err(Error::Decode(format!(
                        "unsupported MetaWeblog value type {}",
                        String::from_utf8_lossy(other)
                    ))),
                };
            }
            Ok(Event::Text(t)) => {
                return Ok(RpcValue::String(decode_text_event(&t)?));
            }
            Ok(Event::End(_)) => return Ok(RpcValue::String(String::new())),
            Ok(Event::Eof) => {
                return Err(Error::Decode("MetaWeblog truncated value".into()));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn parse_struct(reader: &mut Reader<&[u8]>) -> Result<RpcValue> {
    let mut members = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if e.local_name().as_ref() == b"member" => {
                members.push(parse_member(reader)?);
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == b"struct" => {
                return Ok(RpcValue::Struct(members));
            }
            Ok(Event::Eof) => {
                return Err(Error::Decode("MetaWeblog truncated struct".into()));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn parse_member(reader: &mut Reader<&[u8]>) -> Result<(String, RpcValue)> {
    let mut name = None;
    let mut value = None;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"name" => name = Some(read_text(reader, b"name")?),
                b"value" => value = Some(parse_value(reader)?),
                _ => {}
            },
            Ok(Event::End(e)) if e.local_name().as_ref() == b"member" => {
                let member_name = name
                    .ok_or_else(|| Error::Decode("MetaWeblog struct member missing name".into()))?;
                let member_value = value.ok_or_else(|| {
                    Error::Decode("MetaWeblog struct member missing value".into())
                })?;
                return Ok((member_name, member_value));
            }
            Ok(Event::Eof) => {
                return Err(Error::Decode("MetaWeblog truncated member".into()));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn parse_array(reader: &mut Reader<&[u8]>) -> Result<RpcValue> {
    let mut items = Vec::new();
    let mut buf = Vec::new();
    let mut in_data = false;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"data" => in_data = true,
                b"value" if in_data => items.push(parse_value(reader)?),
                _ => {}
            },
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"data" => in_data = false,
                b"array" => return Ok(RpcValue::Array(items)),
                _ => {}
            },
            Ok(Event::Eof) => {
                return Err(Error::Decode("MetaWeblog truncated array".into()));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn read_text(reader: &mut Reader<&[u8]>, end_tag: &[u8]) -> Result<String> {
    let mut buf = Vec::new();
    let mut text = String::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Text(t)) => text.push_str(&decode_text_event(&t)?),
            Ok(Event::CData(t)) => {
                text.push_str(&String::from_utf8_lossy(&t.into_inner()));
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == end_tag => {
                return Ok(text);
            }
            Ok(Event::Eof) => {
                return Err(Error::Decode("MetaWeblog truncated text".into()));
            }
            Ok(_) => {}
            Err(err) => return Err(Error::Decode(format!("MetaWeblog XML: {err}"))),
        }
        buf.clear();
    }
}

fn decode_text_event(text: &quick_xml::events::BytesText<'_>) -> Result<String> {
    let decoded = text
        .decode()
        .map_err(|err| Error::Decode(format!("MetaWeblog text decode: {err}")))?;
    let unescaped = unescape_xml_entities(&decoded)
        .map_err(|err| Error::Decode(format!("MetaWeblog text unescape: {err}")))?;
    Ok(unescaped.into_owned())
}

fn map_fault(fault: RpcValue) -> Result<RpcValue> {
    let RpcValue::Struct(members) = fault else {
        return Err(Error::Api {
            message: "MetaWeblog fault was not a struct".into(),
            status: None,
        });
    };

    let mut code: Option<i32> = None;
    let mut message = String::from("MetaWeblog fault");
    for (name, value) in &members {
        match name.as_str() {
            "faultCode" => {
                code = value
                    .as_int()
                    .or_else(|| value.as_str().and_then(|s| s.parse::<i32>().ok()));
            }
            "faultString" => {
                if let Some(s) = value.as_str() {
                    s.clone_into(&mut message);
                }
            }
            _ => {}
        }
    }

    if is_auth_fault(code, &message) {
        return Err(Error::Auth(message));
    }
    Err(Error::Api {
        message,
        status: code.and_then(|c| u16::try_from(c).ok()),
    })
}

fn is_auth_fault(code: Option<i32>, message: &str) -> bool {
    if matches!(code, Some(401 | 403)) {
        return true;
    }
    let lower = message.to_ascii_lowercase();
    lower.contains("unauthor")
        || lower.contains("forbidden")
        || lower.contains("authenticat")
        || lower.contains("password")
        || lower.contains("login")
        || lower.contains("credential")
}

#[expect(
    clippy::as_conversions,
    reason = "base64 sextet/byte masks are inherently 6- and 8-bit truncations"
)]
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk.first().copied().unwrap_or(0);
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        let i0 = ((n >> 18) & 0x3F) as usize;
        let i1 = ((n >> 12) & 0x3F) as usize;
        let i2 = ((n >> 6) & 0x3F) as usize;
        let i3 = (n & 0x3F) as usize;
        out.push(char::from(TABLE.get(i0).copied().unwrap_or(b'A')));
        out.push(char::from(TABLE.get(i1).copied().unwrap_or(b'A')));
        match chunk.len() {
            1 => {
                out.push('=');
                out.push('=');
            }
            2 => {
                out.push(char::from(TABLE.get(i2).copied().unwrap_or(b'A')));
                out.push('=');
            }
            _ => {
                out.push(char::from(TABLE.get(i2).copied().unwrap_or(b'A')));
                out.push(char::from(TABLE.get(i3).copied().unwrap_or(b'A')));
            }
        }
    }
    out
}

#[expect(
    clippy::as_conversions,
    reason = "base64 byte masks are inherently 8-bit truncations"
)]
fn decode_base64(input: &str) -> std::result::Result<Vec<u8>, String> {
    fn val(c: u8) -> std::result::Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("invalid base64 byte {c}")),
        }
    }

    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !bytes.len().is_multiple_of(4) {
        return Err("base64 length not divisible by 4".into());
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let c0 = chunk[0];
        let c1 = chunk[1];
        let c2 = chunk[2];
        let c3 = chunk[3];
        let pad = u8::from(c2 == b'=') + u8::from(c3 == b'=');
        let n = (u32::from(val(c0)?) << 18)
            | (u32::from(val(c1)?) << 12)
            | (u32::from(if c2 == b'=' { 0 } else { val(c2)? }) << 6)
            | u32::from(if c3 == b'=' { 0 } else { val(c3)? });
        out.push(((n >> 16) & 0xFF) as u8);
        if pad < 2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if pad < 1 {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;
    use crate::shared::http::ApiClient;

    #[test]
    fn escape_xml_handles_specials() {
        assert_eq!(
            escape_xml(r#"a&b<c>d"e'f"#),
            "a&amp;b&lt;c&gt;d&quot;e&apos;f"
        );
    }

    #[test]
    fn serialize_escapes_string_and_struct() {
        let xml = serialize_method_call(
            "metaWeblog.newPost",
            &[
                RpcValue::String(String::new()),
                RpcValue::String("user".into()),
                RpcValue::String("p&ass".into()),
                RpcValue::Struct(vec![
                    ("title".into(), RpcValue::String("T <ok>".into())),
                    ("description".into(), RpcValue::String("body".into())),
                    (
                        "categories".into(),
                        RpcValue::Array(vec![RpcValue::String("[Markdown]".into())]),
                    ),
                ]),
                RpcValue::Boolean(true),
            ],
        );
        assert!(xml.contains("<methodName>metaWeblog.newPost</methodName>"));
        assert!(xml.contains("p&amp;ass"));
        assert!(xml.contains("T &lt;ok&gt;"));
        assert!(xml.contains("<boolean>1</boolean>"));
        assert!(xml.contains("<string>[Markdown]</string>"));
        assert!(!xml.contains("p&ass<"));
    }

    #[test]
    fn serialize_base64_and_int() {
        let xml = serialize_method_call(
            "metaWeblog.newMediaObject",
            &[RpcValue::Base64(b"hi".to_vec()), RpcValue::Int(7)],
        );
        assert!(xml.contains("<base64>aGk=</base64>"));
        assert!(xml.contains("<int>7</int>"));
    }

    #[test]
    fn parse_string_response() {
        let xml = r#"<?xml version="1.0"?>
<methodResponse><params><param><value><string>12345</string></value></param></params></methodResponse>"#;
        let value = parse_method_response(xml).unwrap();
        assert_eq!(value.as_str(), Some("12345"));
    }

    #[test]
    fn parse_datetime_iso8601_as_string() {
        let xml = r#"<?xml version="1.0"?>
<methodResponse><params><param><value><struct>
<member><name>dateCreated</name><value><dateTime.iso8601>20260102T03:04:05</dateTime.iso8601></value></member>
</struct></value></param></params></methodResponse>"#;
        let value = parse_method_response(xml).unwrap();
        let RpcValue::Struct(members) = value else {
            panic!("expected struct");
        };
        assert_eq!(members[0].0, "dateCreated");
        assert_eq!(members[0].1.as_str(), Some("20260102T03:04:05"));
    }

    #[test]
    fn parse_fault_auth() {
        let xml = r#"<?xml version="1.0"?>
<methodResponse><fault><value><struct>
<member><name>faultCode</name><value><int>401</int></value></member>
<member><name>faultString</name><value><string>bad password</string></value></member>
</struct></value></fault></methodResponse>"#;
        let err = parse_method_response(xml).unwrap_err();
        match err {
            Error::Auth(msg) => assert!(msg.contains("password")),
            other => panic!("expected Auth, got {other:?}"),
        }
    }

    #[test]
    fn parse_fault_api() {
        let xml = r#"<?xml version="1.0"?>
<methodResponse><fault><value><struct>
<member><name>faultCode</name><value><int>500</int></value></member>
<member><name>faultString</name><value><string>server boom</string></value></member>
</struct></value></fault></methodResponse>"#;
        let err = parse_method_response(xml).unwrap_err();
        match err {
            Error::Api { message, status } => {
                assert_eq!(message, "server boom");
                assert_eq!(status, Some(500));
            }
            other => panic!("expected Api, got {other:?}"),
        }
    }

    async fn spawn_xml_server(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0_u8; 8192];
            let mut total = Vec::new();
            loop {
                if total.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
                let n = match stream.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                total.extend_from_slice(&buf[..n]);
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn call_parses_success_over_http() {
        let base = spawn_xml_server(
            r#"<?xml version="1.0"?><methodResponse><params><param><value><string>ok-id</string></value></param></params></methodResponse>"#,
        )
        .await;
        let client = ApiClient::builder()
            .https_only(false)
            .request_timeout(Duration::from_secs(2))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap();
        let mw = MetaWeblogClient::new(&client);
        let value = mw
            .call_url(
                &format!("{base}/metaweblog/demo"),
                "metaWeblog.getPost",
                &[RpcValue::String("1".into())],
                None,
            )
            .await
            .unwrap();
        assert_eq!(value.as_str(), Some("ok-id"));
    }

    #[tokio::test]
    async fn call_maps_fault_over_http() {
        let base = spawn_xml_server(
            r#"<?xml version="1.0"?><methodResponse><fault><value><struct>
<member><name>faultCode</name><value><int>403</int></value></member>
<member><name>faultString</name><value><string>forbidden user</string></value></member>
</struct></value></fault></methodResponse>"#,
        )
        .await;
        let client = ApiClient::builder()
            .https_only(false)
            .request_timeout(Duration::from_secs(2))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap();
        let mw = MetaWeblogClient::new(&client);
        let err = mw
            .call_url(&format!("{base}/x"), "metaWeblog.getPost", &[], None)
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Auth(_)));
    }

    #[test]
    fn endpoint_joins_blog_app() {
        assert_eq!(
            MetaWeblogClient::endpoint("ada"),
            "https://rpc.cnblogs.com/metaweblog/ada"
        );
    }
}
