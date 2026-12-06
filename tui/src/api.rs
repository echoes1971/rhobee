use std::time::Duration;

use reqwest::blocking::{Client, Response};
use reqwest::header::AUTHORIZATION;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct LoginResponse {
    access_token: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Object {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub classname: String,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    objects: Vec<Object>,
}

pub struct ApiClient {
    base_url: String,
    token: Option<String>,
    http: Client,
}

impl ApiClient {
    pub fn new(base_url: &str) -> Result<Self, String> {
        let base_url = base_url.trim().trim_end_matches('/');
        if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err("API URL must start with http:// or https://".to_string());
        }

        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| format!("Could not create HTTP client: {error}"))?;

        Ok(Self {
            base_url: base_url.to_string(),
            token: None,
            http,
        })
    }

    pub fn login(&mut self, username: &str, password: &str) -> Result<(), String> {
        let response = self
            .http
            .post(format!("{}/login", self.base_url))
            .json(&serde_json::json!({ "login": username, "pwd": password }))
            .send()
            .map_err(|error| format!("Login request failed: {error}"))?;

        let body = response_body(response, "Login")?;
        let login: LoginResponse = serde_json::from_str(&body)
            .map_err(|error| format!("Could not read login response: {error}"))?;
        self.token = Some(login.access_token);
        Ok(())
    }

    pub fn search_objects(&self, query: &str) -> Result<Vec<Object>, String> {
        let token = self
            .token
            .as_ref()
            .ok_or_else(|| "Log in before searching".to_string())?;
        let response = self
            .http
            .get(format!("{}/objects/search", self.base_url))
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .query(&[("classname", "DBObject"), ("name", query), ("limit", "100")])
            .send()
            .map_err(|error| format!("Search request failed: {error}"))?;

        let body = response_body(response, "Search")?;
        let result: SearchResponse = serde_json::from_str(&body)
            .map_err(|error| format!("Could not read search response: {error}"))?;
        Ok(result.objects)
    }
}

fn response_body(response: Response, action: &str) -> Result<String, String> {
    let status = response.status();
    let body = response
        .text()
        .map_err(|error| format!("{action} response could not be read: {error}"))?;

    if !status.is_success() {
        let detail = if body.is_empty() {
            status.to_string()
        } else {
            format!("{status}: {body}")
        };
        return Err(format!("{action} failed ({detail})"));
    }

    Ok(body)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        thread,
    };

    use super::ApiClient;

    fn read_request(stream: &TcpStream) -> String {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request = String::new();
        let mut content_length = 0;

        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    content_length = value.trim().parse().unwrap();
                }
            }
            request.push_str(&line);
        }

        let mut body = vec![0; content_length];
        reader.read_exact(&mut body).unwrap();
        request.push_str(&String::from_utf8(body).unwrap());
        request
    }

    fn respond(mut stream: TcpStream, body: &str) {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    }

    #[test]
    fn login_token_is_used_for_object_search() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let login_request = read_request(&stream);
            assert!(login_request.starts_with("POST /login HTTP/1.1"));
            assert!(login_request.contains(r#""login":"tester""#));
            assert!(login_request.contains(r#""pwd":"secret""#));
            respond(stream, r#"{"access_token":"test-token"}"#);

            let (stream, _) = listener.accept().unwrap();
            let search_request = read_request(&stream);
            assert!(search_request.starts_with(
                "GET /objects/search?classname=DBObject&name=needle&limit=100 HTTP/1.1"
            ));
            assert!(search_request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-token"));
            respond(
                stream,
                r#"{"success":true,"objects":[{"id":"object-1","name":"Needle match","classname":"DBPage"}]}"#,
            );
        });

        let mut client = ApiClient::new(&format!("http://{address}")).unwrap();
        client.login("tester", "secret").unwrap();
        let objects = client.search_objects("needle").unwrap();
        server.join().unwrap();

        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].id, "object-1");
        assert_eq!(objects[0].name, "Needle match");
    }
}
