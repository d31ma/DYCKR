use axum::body::Body;
use axum::http::Response;

pub enum MiddlewareOutcome {
    Continue,
    Respond(Response<Body>),
}
