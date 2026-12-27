//! Chamada simples a um endereço da web, com o cliente HTTP do próprio Windows.

use deck_core::{is_web, Method};
use std::ffi::c_void;
use windows::core::{w, Error, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Result<Self, Error> {
        if h.is_null() { Err(Error::from_win32()) } else { Ok(Handle(h)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Devolve o código da resposta.
fn send(url: &str, method: Method, body: &str) -> Result<u32, Error> {
    let wide: Vec<u16> = url.encode_utf16().collect();
    let mut parts = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        dwHostNameLength: u32::MAX,
        dwUrlPathLength: u32::MAX,
        dwExtraInfoLength: u32::MAX,
        ..Default::default()
    };
    let verb = match method {
        Method::Get => w!("GET"),
        Method::Post => w!("POST"),
        Method::Put => w!("PUT"),
    };
    let json = body.trim_start().starts_with(['{', '[']);
    let kind = if json { "Content-Type: application/json" } else { "Content-Type: text/plain; charset=utf-8" };
    let kind: Vec<u16> = kind.encode_utf16().collect();
    unsafe {
        WinHttpCrackUrl(&wide, 0, &mut parts)?;
        let piece = |p: PWSTR, n: u32| HSTRING::from_wide(std::slice::from_raw_parts(p.0, n as usize));
        let host = piece(parts.lpszHostName, parts.dwHostNameLength);
        // O caminho e a consulta são vizinhos no mesmo texto.
        let path = piece(parts.lpszUrlPath, parts.dwUrlPathLength + parts.dwExtraInfoLength);
        let agent = w!("StreamDeckVirtual");
        let session = Handle::new(WinHttpOpen(agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 10_000)?;
        let connection = Handle::new(WinHttpConnect(session.0, &host, parts.nPort, 0))?;
        let flags = if parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle::new(WinHttpOpenRequest(connection.0, verb, &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        let data = (!body.is_empty()).then_some(body.as_ptr() as *const c_void);
        let size = body.len() as u32;
        WinHttpSendRequest(request.0, data.map(|_| kind.as_slice()), data, size, size, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let (mut status, mut len) = (0u32, 4u32);
        let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        let out = Some(&mut status as *mut u32 as *mut c_void);
        WinHttpQueryHeaders(request.0, what, PCWSTR::null(), out, &mut len, std::ptr::null_mut())?;
        Ok(status)
    }
}

pub fn call(url: &str, method: Method, body: &str) -> Result<(), String> {
    let url = url.trim();
    if !is_web(url) {
        return Err("Informe um endereço que comece com http:// ou https://".into());
    }
    match send(url, method, body) {
        Ok(200..=299) => Ok(()),
        Ok(status) => Err(format!("O endereço respondeu com o erro {status}")),
        Err(_) => Err("O endereço não respondeu".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn envia_o_corpo_e_le_o_codigo() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let seen = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for reply in ["204 No Content", "500 Erro"] {
                let (mut c, _) = server.accept().unwrap();
                let (mut got, mut buf) = (Vec::new(), [0; 2048]);
                while !got.ends_with(b"{\"a\":1}") && !(got.starts_with(b"GET") && got.ends_with(b"\r\n\r\n")) {
                    let n = c.read(&mut buf).unwrap();
                    got.extend(&buf[..n]);
                }
                write!(c, "HTTP/1.1 {reply}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                seen.push(String::from_utf8(got).unwrap());
            }
            seen
        });
        call(&format!("http://127.0.0.1:{port}/luz?cor=azul"), Method::Post, "{\"a\":1}").unwrap();
        assert!(call(&format!("http://127.0.0.1:{port}/x"), Method::Get, "").unwrap_err().contains("500"));
        let seen = seen.join().unwrap();
        assert!(seen[0].starts_with("POST /luz?cor=azul HTTP/1.1") && seen[0].contains("application/json"));
        assert!(call("file:///c:/x", Method::Get, "").is_err());
    }
}
