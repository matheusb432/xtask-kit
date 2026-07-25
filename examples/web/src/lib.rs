use actix_web::HttpResponse;

const HELLO_PAGE: &str = "<!doctype html><html><body>Hello, world!</body></html>";

#[must_use]
pub fn foo() -> &'static str {
    "foo"
}

#[must_use]
pub fn bar() -> &'static str {
    "bar"
}

#[allow(clippy::unused_async)]
pub async fn hello() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(HELLO_PAGE)
}

#[cfg(test)]
mod tests {
    use super::{bar, foo};

    #[test]
    fn foo_returns_foo() {
        assert_eq!(foo(), "foo");
    }

    #[test]
    fn bar_returns_bar() {
        assert_eq!(bar(), "bar");
    }
}
