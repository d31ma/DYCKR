use axum::http::Method;
use tachyon_contracts::HttpMethod;

pub struct HttpMethods;

impl HttpMethods {
    #[must_use]
    pub const fn protocol(method: &Method) -> Option<HttpMethod> {
        match *method {
            Method::DELETE => Some(HttpMethod::Delete),
            Method::GET => Some(HttpMethod::Get),
            Method::HEAD => Some(HttpMethod::Head),
            Method::OPTIONS => Some(HttpMethod::Options),
            Method::PATCH => Some(HttpMethod::Patch),
            Method::POST => Some(HttpMethod::Post),
            Method::PUT => Some(HttpMethod::Put),
            _ => None,
        }
    }
}
