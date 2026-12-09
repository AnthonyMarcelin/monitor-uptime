use serde::Serialize;

#[derive(Serialize)]
pub struct Toast {
    pub kind: &'static str,
    pub message: String,
}
