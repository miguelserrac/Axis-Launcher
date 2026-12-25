//! Transporte sobre WinHTTP: usa el proxy (también automático) y los certificados de Windows.

use super::wide;
use crate::net::{Method, Response, Transport, Url};
use crate::{Error, Result};
use std::ffi::c_void;
use std::io::{self, Read};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

// SAFETY: los manejadores de WinHTTP se pueden usar desde cualquier hilo.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: manejador válido que solo se cierra aquí.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

impl Handle {
    fn new(raw: *mut c_void) -> Result<Handle> {
        if raw.is_null() {
            Err(last_error())
        } else {
            Ok(Handle(raw))
        }
    }

    fn set_u32(&self, option: u32, value: u32) -> bool {
        // SAFETY: se pasan 4 bytes válidos.
        unsafe { WinHttpSetOption(self.0, option, (&raw const value).cast(), 4) != 0 }
    }
}

pub struct WinHttp {
    session: Arc<Handle>,
}

impl WinHttp {
    pub fn new() -> Result<WinHttp> {
        let agent = wide(format!("AxisHub/{}", crate::VERSION));
        // SAFETY: `agent` termina en cero; el resto son nulos admitidos.
        let session =
            Handle::new(unsafe { WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0) })?;
        // SAFETY: sesión válida. Tiempos en milisegundos: nombre, conexión, envío y recepción.
        unsafe { WinHttpSetTimeouts(session.0, 10_000, 10_000, 30_000, 30_000) };
        // Los Windows 10 antiguos no conocen TLS 1.3.
        if !session
            .set_u32(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3)
        {
            session.set_u32(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2);
        }
        Ok(WinHttp { session: Arc::new(session) })
    }
}

impl Transport for WinHttp {
    fn request(&self, method: Method, url: &Url) -> Result<Response> {
        let (host, path) = (wide(&url.host), wide(&url.path));
        let verb = wide(if method == Method::Head { "HEAD" } else { "GET" });
        // SAFETY: las cadenas viven durante las llamadas y cada manejador se comprueba.
        unsafe {
            let connection = Handle::new(WinHttpConnect(self.session.0, host.as_ptr(), url.port, 0))?;
            let flags = if url.https { WINHTTP_FLAG_SECURE } else { 0 };
            let request =
                Handle::new(WinHttpOpenRequest(connection.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), flags))?;
            // Las redirecciones las sigue `net::fetch`, que comprueba cada destino.
            if !request.set_u32(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES) {
                return Err(last_error());
            }
            if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
                || WinHttpReceiveResponse(request.0, null_mut()) == 0
            {
                return Err(last_error());
            }
            let status = header(&request, WINHTTP_QUERY_STATUS_CODE).and_then(|s| s.parse().ok()).unwrap_or(0);
            Ok(Response {
                status,
                location: header(&request, WINHTTP_QUERY_LOCATION),
                content_length: header(&request, WINHTTP_QUERY_CONTENT_LENGTH).and_then(|s| s.trim().parse().ok()),
                body: Box::new(Body { request, _connection: connection, _session: self.session.clone() }),
            })
        }
    }
}

fn header(request: &Handle, which: u32) -> Option<String> {
    let mut size = 0u32;
    // SAFETY: la primera llamada solo pide el tamaño en bytes; la segunda usa ese búfer.
    unsafe {
        WinHttpQueryHeaders(request.0, which, null(), null_mut(), &mut size, null_mut());
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0u16; size as usize / 2 + 1];
        size = (buffer.len() * 2) as u32;
        if WinHttpQueryHeaders(request.0, which, null(), buffer.as_mut_ptr().cast(), &mut size, null_mut()) == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buffer[..size as usize / 2]))
    }
}

/// Los campos se sueltan en orden: primero la petición y al final la sesión.
struct Body {
    request: Handle,
    _connection: Handle,
    _session: Arc<Handle>,
}

impl Read for Body {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut read = 0u32;
        let len = buffer.len().min(u32::MAX as usize) as u32;
        // SAFETY: `buffer` tiene al menos `len` bytes.
        if unsafe { WinHttpReadData(self.request.0, buffer.as_mut_ptr().cast(), len, &mut read) } == 0 {
            return Err(io::Error::other(last_error().to_string()));
        }
        Ok(read as usize)
    }
}

fn last_error() -> Error {
    // SAFETY: llamada sin argumentos.
    let code = unsafe { GetLastError() };
    match code {
        ERROR_WINHTTP_SECURE_FAILURE
        | ERROR_WINHTTP_SECURE_CHANNEL_ERROR
        | ERROR_WINHTTP_SECURE_INVALID_CA
        | ERROR_WINHTTP_SECURE_CERT_CN_INVALID
        | ERROR_WINHTTP_SECURE_CERT_DATE_INVALID => Error::Tls(format!("WinHTTP {code}")),
        _ => Error::Offline(format!("WinHTTP {code}")),
    }
}
