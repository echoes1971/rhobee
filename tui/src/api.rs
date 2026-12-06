use std::collections::BTreeMap;
use std::time::Duration;

use reqwest::blocking::{Client, Response};
use reqwest::header::AUTHORIZATION;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize)]
struct LoginResponse {
    access_token: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct Object {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub classname: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub father_id: String,
    #[serde(default)]
    pub language: String,
    #[serde(default, flatten)]
    pub fields: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    objects: Vec<Object>,
}

#[derive(Debug, Deserialize)]
struct ChildrenResponse {
    #[serde(default)]
    children: Vec<ChildResponse>,
}

#[derive(Debug, Deserialize)]
struct IndexesResponse {
    #[serde(default)]
    indexes: Vec<ChildResponse>,
}

#[derive(Debug, Deserialize)]
struct ChildResponse {
    data: Object,
    #[serde(default)]
    metadata: ChildMetadata,
}

#[derive(Debug, Deserialize, Default)]
struct ChildMetadata {
    classname: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ObjectResponse {
    data: Object,
    #[serde(default)]
    metadata: ObjectMetadata,
}

#[derive(Debug, Deserialize, Default)]
struct ObjectMetadata {
    classname: Option<String>,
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
        let token = self.bearer_token()?;
        let response = self
            .http
            .get(format!("{}/objects/search", self.base_url))
            .header(AUTHORIZATION, token)
            .query(&[("classname", "DBObject"), ("name", query), ("limit", "100")])
            .send()
            .map_err(|error| format!("Search request failed: {error}"))?;

        let body = response_body(response, "Search")?;
        let result: SearchResponse = serde_json::from_str(&body)
            .map_err(|error| format!("Could not read search response: {error}"))?;
        Ok(result.objects)
    }

    pub fn get_object(&self, object_id: &str) -> Result<Object, String> {
        let token = self.bearer_token()?;
        let response = self
            .http
            .get(format!("{}/content/{object_id}", self.base_url))
            .header(AUTHORIZATION, token)
            .send()
            .map_err(|error| format!("Object request failed: {error}"))?;

        let body = response_body(response, "Object request")?;
        let mut result: ObjectResponse = serde_json::from_str(&body)
            .map_err(|error| format!("Could not read object response: {error}"))?;
        if result.data.classname.is_empty() {
            result.data.classname = result.metadata.classname.unwrap_or_default();
        }
        Ok(result.data)
    }

    pub fn get_children(&self, folder_id: &str) -> Result<Vec<Object>, String> {
        let token = self.bearer_token()?;
        let response = self
            .http
            .get(format!("{}/nav/children/{folder_id}", self.base_url))
            .header(AUTHORIZATION, token)
            .send()
            .map_err(|error| format!("Folder request failed: {error}"))?;

        let body = response_body(response, "Folder request")?;
        let result: ChildrenResponse = serde_json::from_str(&body)
            .map_err(|error| format!("Could not read folder response: {error}"))?;
        Ok(result
            .children
            .into_iter()
            .map(ChildResponse::into_object)
            .collect())
    }

    pub fn get_folder_indexes(&self, folder_id: &str) -> Result<Vec<Object>, String> {
        let token = self.bearer_token()?;
        let response = self
            .http
            .get(format!("{}/nav/{folder_id}/indexes", self.base_url))
            .header(AUTHORIZATION, token)
            .send()
            .map_err(|error| format!("Folder index request failed: {error}"))?;

        let body = response_body(response, "Folder index request")?;
        let result: IndexesResponse = serde_json::from_str(&body)
            .map_err(|error| format!("Could not read folder index response: {error}"))?;
        Ok(result
            .indexes
            .into_iter()
            .map(ChildResponse::into_object)
            .collect())
    }

    fn bearer_token(&self) -> Result<String, String> {
        self.token
            .as_ref()
            .map(|token| format!("Bearer {token}"))
            .ok_or_else(|| "Log in before accessing objects".to_string())
    }
}

impl ChildResponse {
    fn into_object(mut self) -> Object {
        if self.data.classname.is_empty() {
            self.data.classname = self.metadata.classname.unwrap_or_default();
        }
        self.data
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

    use serde_json::Value;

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

            let (stream, _) = listener.accept().unwrap();
            let children_request = read_request(&stream);
            assert!(children_request.starts_with("GET /nav/children/folder-1 HTTP/1.1"));
            assert!(children_request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-token"));
            respond(
                stream,
                r#"{"children":[{"data":{"id":"child-1","name":"Child folder","father_id":"folder-1"},"metadata":{"classname":"DBFolder"}},{"data":{"id":"page-1","name":"About","father_id":"folder-1"},"metadata":{"classname":"DBPage"}}],"count":2}"#,
            );

            let (stream, _) = listener.accept().unwrap();
            let indexes_request = read_request(&stream);
            assert!(indexes_request.starts_with("GET /nav/folder-1/indexes HTTP/1.1"));
            assert!(indexes_request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-token"));
            respond(
                stream,
                r#"{"indexes":[{"data":{"id":"index-1","name":"index","language":"en_us","html":"<p>Welcome</p>"},"metadata":{"classname":"DBPage"}}],"count":1}"#,
            );

            let (stream, _) = listener.accept().unwrap();
            let object_request = read_request(&stream);
            assert!(object_request.starts_with("GET /content/object-1 HTTP/1.1"));
            assert!(object_request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-token"));
            respond(
                stream,
                r#"{"data":{"id":"object-1","name":"Needle match","description":"Detail text","html":"<p>Page text</p>"},"metadata":{"classname":"DBPage","download_token":"do-not-display"}}"#,
            );
        });

        let mut client = ApiClient::new(&format!("http://{address}")).unwrap();
        client.login("tester", "secret").unwrap();
        let objects = client.search_objects("needle").unwrap();
        let children = client.get_children("folder-1").unwrap();
        let indexes = client.get_folder_indexes("folder-1").unwrap();
        let object = client.get_object("object-1").unwrap();
        server.join().unwrap();

        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].id, "object-1");
        assert_eq!(objects[0].name, "Needle match");
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].id, "child-1");
        assert_eq!(children[0].classname, "DBFolder");
        assert_eq!(children[1].id, "page-1");
        assert_eq!(children[1].classname, "DBPage");
        assert_eq!(children[1].name, "About");
        assert_eq!(indexes.len(), 1);
        assert_eq!(indexes[0].classname, "DBPage");
        assert_eq!(indexes[0].language, "en_us");
        assert_eq!(object.classname, "DBPage");
        assert_eq!(object.description, "Detail text");
        assert_eq!(
            object.fields.get("html").and_then(Value::as_str),
            Some("<p>Page text</p>")
        );
    }
}
