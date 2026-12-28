//! Starts the real program on a small folder and talks to it over the network.
use std::{fs, io::{Read, Write}, net::TcpStream, path::PathBuf, process::{Child, Command, Stdio}, time::Duration};

struct Kinora { child: Child, port: u16, dir: PathBuf }
impl Drop for Kinora { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = fs::remove_dir_all(&self.dir); } }

fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> { [&(body.len() as u32 + 8).to_be_bytes()[..], kind, body].concat() }
fn movie(bytes: usize) -> Vec<u8> {
    let mvhd = [&[0; 12][..], &1000u32.to_be_bytes(), &60_000u32.to_be_bytes()].concat();
    let data: Vec<u8> = (0..bytes).map(|i| (i % 251) as u8).collect();
    [boxed(b"ftyp", b"isom0000"), boxed(b"moov", &boxed(b"mvhd", &mvhd)), boxed(b"mdat", &data)].concat()
}

impl Kinora {
    fn start(name: &str) -> Kinora {
        let dir = std::env::temp_dir().join(format!("kinora-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join("movies")).unwrap();
        fs::write(dir.join("secret.txt"), "secret").unwrap();
        fs::write(dir.join("movies/First (2001).mp4"), movie(300_000)).unwrap();
        fs::write(dir.join("movies/First (2001).en.srt"), "1\n00:00:01,000 --> 00:00:02,000\nHello\n").unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let child = Command::new(env!("CARGO_BIN_EXE_kinora")).env("PORT", port.to_string()).env("KINORA_MOVIES", dir.join("movies")).env("KINORA_DATA", dir.join("data")).env("KINORA_PASSWORD", "open sesame").stdout(Stdio::null()).spawn().unwrap();
        let k = Kinora { child, port, dir };
        for _ in 0..200 { if TcpStream::connect(("127.0.0.1", port)).is_ok() { return k } std::thread::sleep(Duration::from_millis(25)) }
        panic!("Kinora did not start");
    }
    fn raw(&self, request: &str) -> (String, Vec<u8>) { self.bytes(request.as_bytes()) }
    fn send(&self, method: &str, path: &str, cookie: &str, body: &[u8]) -> (String, serde_json::Value) {
        let head = format!("{method} {path} HTTP/1.1\r\nX-Kinora: 1\r\nCookie: {cookie}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
        let (head, body) = self.bytes(&[head.as_bytes(), body].concat());
        (head.split(' ').nth(1).unwrap().to_string(), serde_json::from_slice(&body).unwrap_or_default())
    }
    fn login(&self) -> String {
        let body = r#"{"password":"open sesame"}"#;
        let (head, _) = self.raw(&format!("POST /api/login HTTP/1.1\r\nX-Kinora: 1\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
        let cookie = header(&head, "Set-Cookie").expect("a cookie");
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
        cookie.split(';').next().unwrap().to_string()
    }
    fn bytes(&self, request: &[u8]) -> (String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(request).unwrap();
        let mut all = Vec::new();
        s.read_to_end(&mut all).unwrap();
        let at = all.windows(4).position(|w| w == b"\r\n\r\n").expect("an answer with a head") + 4;
        (String::from_utf8(all[..at].to_vec()).unwrap(), all[at..].to_vec())
    }
    fn get(&self, path: &str, more: &str) -> (String, Vec<u8>) { self.raw(&format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n{more}\r\n")) }
    fn list(&self) -> Vec<serde_json::Value> { serde_json::from_slice(&self.get("/api/movies", "").1).unwrap() }
}
fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> { head.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(": ")) }

#[test]
fn sends_exactly_the_part_that_was_asked_for() {
    let k = Kinora::start("parts");
    let id = k.list()[0]["id"].as_i64().unwrap();
    let (url, whole) = (format!("/video/{id}"), movie(300_000));
    let (head, body) = k.get(&url, "");
    assert!(head.starts_with("HTTP/1.1 200 ") && body == whole, "{head}");
    assert_eq!((header(&head, "Accept-Ranges"), header(&head, "Content-Type")), (Some("bytes"), Some("video/mp4")));
    let tag = header(&head, "ETag").unwrap().to_string();

    let (head, body) = k.get(&url, "Range: bytes=1000-200999\r\n");
    assert!(head.starts_with("HTTP/1.1 206 ") && body == whole[1000..201_000], "{head}");
    assert_eq!(header(&head, "Content-Range").unwrap(), format!("bytes 1000-200999/{}", whole.len()));
    assert_eq!(k.get(&url, "Range: bytes=-7\r\n").1, whole[whole.len() - 7..]);
    let (head, _) = k.get(&url, "Range: bytes=99999999-\r\n");
    assert!(head.starts_with("HTTP/1.1 416 ") && header(&head, "Content-Range").unwrap() == format!("bytes */{}", whole.len()), "{head}");

    // the file behind an old tag is another one, so the browser gets all of it
    assert!(k.get(&url, "Range: bytes=5-\r\nIf-Range: \"old\"\r\n").0.starts_with("HTTP/1.1 200 "));
    assert!(k.get(&url, &format!("Range: bytes=5-\r\nIf-Range: {tag}\r\n")).0.starts_with("HTTP/1.1 206 "));

    let (head, body) = k.raw(&format!("HEAD {url} HTTP/1.1\r\nConnection: close\r\n\r\n"));
    assert!(body.is_empty() && header(&head, "Content-Length").unwrap() == whole.len().to_string());
}

#[test]
fn keeps_the_connection_and_answers_in_order() {
    let k = Kinora::start("order");
    let (all, _) = (k.raw("GET /api/status HTTP/1.1\r\n\r\nGET /nothing HTTP/1.1\r\n\r\nGET / HTTP/1.1\r\nConnection: close\r\nAccept-Encoding: gzip\r\n\r\n"), ());
    let rest = String::from_utf8_lossy(&all.1).to_string();
    assert!(all.0.starts_with("HTTP/1.1 200 "));
    assert!(rest.find("HTTP/1.1 404 ").unwrap() < rest.find("Content-Encoding: gzip").unwrap());
}

#[test]
fn gives_away_nothing_but_movies() {
    let k = Kinora::start("closed");
    let id = k.list()[0]["id"].as_i64().unwrap();
    for path in ["/../secret.txt", "/video/../../secret.txt", "/video/%2e%2e%2fsecret.txt", "/video/999", "/video/-1", "/video/x", "/a/../../secret.txt", "/a/0/app.js", &format!("/subtitles/{id}/9"), &format!("/picture/{id}/..%2f/360"), "/picture/1/cover/99999999999", "/kinora.db", "//etc/passwd"] {
        let (head, body) = k.get(path, "");
        assert!(head.starts_with("HTTP/1.1 404 ") && !String::from_utf8_lossy(&body).contains("secret"), "{path}: {head}");
    }
    assert!(k.raw("POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc").0.starts_with("HTTP/1.1 405 "));
    assert!(k.raw("rubbish\r\n\r\n").0.starts_with("HTTP/1.1 400 "));
    assert!(k.raw(&format!("GET / HTTP/1.1\r\nX: {}", "a".repeat(20_000))).0.starts_with("HTTP/1.1 431 "));
    assert!(String::from_utf8(k.get(&format!("/subtitles/{id}/0"), "").1).unwrap().contains("Hello"));
}

#[test]
fn notices_what_happens_in_the_folder() {
    let k = Kinora::start("folder");
    let (head, _) = k.get("/api/movies", "");
    let first = &k.list()[0];
    assert_eq!((first["title"].as_str(), first["year"].as_i64(), first["seconds"].as_f64()), (Some("First"), Some(2001), Some(60.0)));
    assert!(k.get("/api/movies", &format!("If-None-Match: {}\r\n", header(&head, "ETag").unwrap())).0.starts_with("HTTP/1.1 304 "));

    let movies = k.dir.join("movies");
    let whole = movie(50_000);
    fs::write(movies.join("Second.mp4"), &whole[..20_000]).unwrap();
    fs::rename(movies.join("First (2001).mp4"), k.dir.join("away.mp4")).unwrap();
    std::thread::sleep(Duration::from_millis(4200));
    assert_eq!(k.list().len(), 0, "one is gone and the other is still being copied");

    fs::write(movies.join("Second.mp4"), &whole).unwrap();
    fs::rename(k.dir.join("away.mp4"), movies.join("First (2001).mp4")).unwrap();
    std::thread::sleep(Duration::from_millis(4200));
    let list = k.list();
    assert_eq!(list.len(), 2);
    assert!(list.iter().any(|m| m["id"] == first["id"] && m["added"] == first["added"]), "a movie that comes back is the same one");
}

#[test]
fn nobody_uploads_without_the_password() {
    let k = Kinora::start("door");
    for (method, path) in [("POST", "/api/uploads"), ("PUT", "/api/uploads/1?at=0"), ("PUT", "/api/uploads/1/cover"), ("POST", "/api/uploads/1/details"), ("DELETE", "/api/uploads/1"), ("POST", "/api/movies/1/details"), ("PUT", "/api/movies/1/cover"), ("DELETE", "/api/movies/1")] {
        for cookie in ["", "kinora=", "kinora=0000"] { assert_eq!(k.send(method, path, cookie, b"{}").0, "401", "{method} {path}") }
    }
    assert_eq!(k.send("POST", "/api/login", "", br#"{"password":"guess"}"#).0, "403");
    let cookie = k.login();
    // a page from another site can bring the cookie, but not the header
    let (head, _) = k.raw(&format!("POST /api/uploads HTTP/1.1\r\nCookie: {cookie}\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{{}}"));
    assert!(head.starts_with("HTTP/1.1 405 "), "{head}");
    let me: serde_json::Value = serde_json::from_slice(&k.get("/api/me", "").1).unwrap();
    assert_eq!(me, serde_json::json!({ "on": true, "in": false }));
}

#[test]
fn an_upload_goes_on_after_a_break() {
    let k = Kinora::start("upload");
    let c = k.login();
    let whole = movie(200_000);
    let start = serde_json::json!({ "name": "C:\\films\\Second.Film.2003.1080p.mp4", "size": whole.len(), "stamp": "7" }).to_string();
    let (status, up) = k.send("POST", "/api/uploads", &c, start.as_bytes());
    assert_eq!((status.as_str(), up["at"].as_u64(), up["title"].as_str(), up["year"].as_i64()), ("200", Some(0), Some("Second Film"), Some(2003)));
    let url = format!("/api/uploads/{}", up["id"]);

    // the connection breaks in the middle of a part: what arrived counts
    let mut s = TcpStream::connect(("127.0.0.1", k.port)).unwrap();
    s.write_all(format!("PUT {url}?at=0 HTTP/1.1\r\nX-Kinora: 1\r\nCookie: {c}\r\nContent-Length: 150000\r\n\r\n").as_bytes()).unwrap();
    s.write_all(&whole[..100_000]).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    drop(s);
    let (_, again) = k.send("POST", "/api/uploads", &c, start.as_bytes());
    assert_eq!((&again["id"], again["at"].as_u64()), (&up["id"], Some(100_000)));

    let details = br#"{"title":"Second: Film","year":2003,"genres":["Drama"],"story":"A & B"}"#;
    assert_eq!(k.send("POST", &format!("{url}/details"), &c, details).0, "409", "not complete");
    assert_eq!(k.send("PUT", &format!("{url}?at=150000"), &c, &whole[150_000..]).0, "409", "a hole");
    assert_eq!(k.send("PUT", &format!("{url}?at=100000"), &c, &[&whole[100_000..], &[0; 9]].concat()).0, "400", "too much");
    assert_eq!(k.list().len(), 1, "unfinished uploads are not shown");
    assert_eq!(k.send("PUT", &format!("{url}?at=100000"), &c, &whole[100_000..]).1["at"].as_u64(), Some(whole.len() as u64));
    assert_eq!(k.send("PUT", &format!("{url}/cover"), &c, b"<svg>").0, "415");

    let (status, done) = k.send("POST", &format!("{url}/details"), &c, details);
    assert_eq!(status, "200", "{done}");
    assert_eq!(fs::read(k.dir.join("movies/Second Film (2003).mp4")).unwrap(), whole);
    let list = k.list();
    let m = list.iter().find(|m| m["id"] == done["movie"]).expect("the new movie is in the list");
    assert_eq!((m["title"].as_str(), m["story"].as_str(), m["genres"][0].as_str()), (Some("Second: Film"), Some("A & B"), Some("Drama")));

    assert_eq!(k.send("POST", "/api/uploads", &c, start.as_bytes()).0, "409", "the same movie again");
    assert_eq!(k.send("DELETE", &url, &c, b"").0, "409", "a finished movie can't be thrown away");
    assert!(k.dir.join("movies/Second Film (2003).mp4").exists());
}

#[test]
fn an_upload_never_overwrites_and_never_leaves_the_folder() {
    let k = Kinora::start("names");
    let c = k.login();
    let put = |name: &str, title: &str, bytes: &[u8]| {
        let up = k.send("POST", "/api/uploads", &c, serde_json::json!({ "name": name, "size": bytes.len() }).to_string().as_bytes()).1;
        let url = format!("/api/uploads/{}", up["id"]);
        k.send("PUT", &format!("{url}?at=0"), &c, bytes);
        (k.send("POST", &format!("{url}/details"), &c, serde_json::json!({ "title": title, "year": 2001 }).to_string().as_bytes()), url)
    };
    let before = fs::read(k.dir.join("movies/First (2001).mp4")).unwrap();
    assert_eq!(put("x.mp4", "First", &movie(1000)).0.0, "200");
    assert_eq!(fs::read(k.dir.join("movies/First (2001).mp4")).unwrap(), before);
    assert_eq!(fs::read(k.dir.join("movies/First (2001) [2].mp4")).unwrap(), movie(1000));
    assert_eq!(put("../../y.mp4", "../../../outside", &movie(1001)).0.0, "200");
    assert!(k.dir.join("movies/outside (2001).mp4").exists());
    let ((status, _), url) = put("broken.mp4", "Broken", b"this is no movie at all");
    assert_eq!(status, "422");
    assert_eq!(k.send("DELETE", &url, &c, b"").0, "200");
    assert_eq!(fs::read_dir(k.dir.join("movies/.kinora-uploads")).unwrap().count(), 0, "nothing is left behind");
    assert_eq!(k.send("POST", "/api/uploads", &c, br#"{"name":"a.exe","size":5}"#).0, "415");
    assert_eq!(k.send("POST", "/api/uploads", &c, br#"{"name":"a.mp4","size":9000000000000000}"#).0, "507");
}

#[test]
fn movies_can_be_connected_to_a_series() {
    let k = Kinora::start("series");
    let c = k.login();
    let id = k.list()[0]["id"].clone();
    let nfo = k.dir.join("movies/First (2001).nfo");
    fs::write(&nfo, "<movie><title>First</title><actor><name>Somebody</name></actor></movie>").unwrap();
    let save = |body: serde_json::Value| k.send("POST", &format!("/api/movies/{id}/details"), &c, body.to_string().as_bytes()).0;
    // twice at once and with files of the same length: the second change must show too
    for part in [1, 2] {
        assert_eq!(save(serde_json::json!({ "title": "First", "year": 2001, "genres": ["Action"], "directors": ["Christopher Nolan"], "series": "Batman", "part": part })), "200");
        let m = &k.list()[0];
        assert_eq!((&m["id"], m["series"].as_str(), m["part"].as_i64(), m["directors"][0].as_str()), (&id, Some("Batman"), Some(part), Some("Christopher Nolan")));
    }
    assert!(fs::read_to_string(&nfo).unwrap().contains("<actor><name>Somebody</name></actor>"), "what others wrote stays");
    assert_eq!(save(serde_json::json!({ "title": "First" })), "200");
    assert!(k.list()[0].get("series").is_none() && k.list()[0].get("part").is_none());
    assert_eq!(k.send("POST", "/api/movies/999/details", &c, b"{}").0, "404");

    // a file that can't be understood is kept under another name
    fs::write(&nfo, b"\xff\xfe my own notes").unwrap();
    assert_eq!(save(serde_json::json!({ "title": "Again" })), "200");
    assert_eq!(fs::read(k.dir.join("movies/First (2001).nfo.old")).unwrap(), b"\xff\xfe my own notes");
    assert_eq!(k.list()[0]["title"].as_str(), Some("Again"));
}

#[test]
fn deleting_a_movie_touches_nothing_else() {
    let k = Kinora::start("delete");
    let c = k.login();
    let at = |n: &str| k.dir.join("movies").join(n);
    for n in ["Alien.mp4", "Alien.Covenant.mp4", "Alien 3.mp4", "Twin.mp4", "Twin.mov"] { fs::write(at(n), movie(1000)).unwrap(); }
    let mine = ["Alien.nfo", "Alien.jpg", "Alien-fanart.jpg", "Alien.en.srt", "Alien.srt"];
    let others = ["Alien.Covenant.en.srt", "Alien.Covenant.nfo", "Alien 3.jpg", "Alien.txt", "Alien-notes.jpg", "Twin.nfo"];
    for n in mine.iter().chain(&others) { fs::write(at(n), "x").unwrap(); }
    // the first look was a moment ago, and the next one comes only after some seconds
    std::thread::sleep(Duration::from_secs(5));
    k.list();
    std::thread::sleep(Duration::from_millis(500));
    let ids: Vec<(String, i64)> = k.list().iter().map(|m| (format!("{}{}", m["title"].as_str().unwrap(), m["size"]), m["id"].as_i64().unwrap())).collect();
    assert_eq!(ids.len(), 6, "{ids:?}");
    let find = |t: &str| ids.iter().find(|i| i.0.starts_with(t) && i.0[t.len()..].parse::<u32>().is_ok()).unwrap().1;

    let alien = find("Alien");
    assert_eq!(k.send("DELETE", &format!("/api/movies/{alien}"), &c, b"").0, "200");
    assert!(!at("Alien.mp4").exists());
    for n in mine { assert!(!at(n).exists(), "{n} belongs to it") }
    for n in others.iter().chain(&["Alien.Covenant.mp4", "Alien 3.mp4"]) { assert!(at(n).exists(), "{n} must stay") }
    assert!(!k.list().iter().any(|m| m["id"] == alien));
    assert_eq!(k.send("DELETE", &format!("/api/movies/{alien}"), &c, b"").0, "404");
    assert_eq!(k.send("DELETE", &format!("/api/movies/{}", find("Twin")), &c, b"").0, "200");
    assert!(at("Twin.nfo").exists(), "the other file of the same name still needs it");
}

#[test]
fn makes_its_own_folder_but_not_the_one_of_a_missing_disk() {
    let begin = |name: &str, chosen: Option<&str>| {
        let dir = std::env::temp_dir().join(format!("kinora-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut c = Command::new(env!("CARGO_BIN_EXE_kinora"));
        c.current_dir(&dir).env("PORT", port.to_string()).env("KINORA_PASSWORD", "open sesame").env_remove("KINORA_MOVIES").env_remove("KINORA_DATA").stdout(Stdio::null()).stderr(Stdio::null());
        if let Some(m) = chosen { c.env("KINORA_MOVIES", dir.join(m)); }
        let k = Kinora { child: c.spawn().unwrap(), port, dir };
        for _ in 0..200 { if TcpStream::connect(("127.0.0.1", port)).is_ok() { return k } std::thread::sleep(Duration::from_millis(25)) }
        panic!("Kinora did not start");
    };
    let up = |k: &Kinora| k.send("POST", "/api/uploads", &k.login(), br#"{"name":"a.mp4","size":5}"#).0;
    let k = begin("plain", None);
    assert_eq!((k.list().len(), up(&k).as_str()), (0, "200"));
    assert!(k.dir.join("movies").is_dir());
    let k = begin("unplugged", Some("disk/movies"));
    assert_eq!((k.list().len(), up(&k).as_str()), (0, "500"));
    assert!(!k.dir.join("disk").exists());
    // the disk comes back
    fs::create_dir_all(k.dir.join("disk/movies")).unwrap();
    assert_eq!(up(&k), "200");
}
