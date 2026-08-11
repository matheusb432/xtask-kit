use actix_web::{App, HttpResponse, HttpServer, web};

const HELLO_PAGE: &str = "<!doctype html><html><body>Hello, world!</body></html>";

fn hello() -> std::future::Ready<HttpResponse> {
    std::future::ready(
        HttpResponse::Ok()
            .content_type("text/html; charset=utf-8")
            .body(HELLO_PAGE),
    )
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    HttpServer::new(|| App::new().route("/", web::get().to(hello)))
        .bind(("127.0.0.1", 8080))?
        .run()
        .await
}

#[cfg(test)]
mod tests {
    use actix_web::{body, http::header::CONTENT_TYPE};

    use super::{HELLO_PAGE, hello};

    #[actix_web::test]
    async fn hello_returns_html_page() {
        let response = hello().await;

        assert!(response.status().is_success());
        assert_eq!(
            response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("text/html; charset=utf-8")
        );
        assert_eq!(
            body::to_bytes(response.into_body())
                .await
                .expect("response body is readable"),
            HELLO_PAGE
        );
    }
}
