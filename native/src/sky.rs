//! Engine-owned cloud studies. Only these exact names can resolve outside the PAK.
pub(crate) fn png(key: &str) -> Option<&'static [u8]> {
    match key {
        "@sky/1" => Some(include_bytes!("../platform/ui/bg-1.png")),
        "@sky/2" => Some(include_bytes!("../platform/ui/bg-2.png")),
        "@sky/3" => Some(include_bytes!("../platform/ui/bg-3.png")),
        "@sky/light" => Some(include_bytes!("../platform/ui/bg-light.png")),
        _ => None,
    }
}

#[cfg(feature = "frontend")]
pub(crate) fn backdrop(page: crate::ui::Page) -> &'static str {
    use crate::ui::Page::*;
    match page {
        Save | Load | History => "@sky/2",
        Chart | ChartDetail | Music => "@sky/3",
        Gallery | Extras | Affection => "@sky/light",
        _ => "@sky/1",
    }
}
