use crate::ebook::xml_escape;
use crate::model::Book;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::Duration;
use tiny_http::{Header, Response, Server};

/// Optional built-in HTTP + OPDS Content Server (Calibre Connect/Share).
/// Strictly STOPPED by default; starts only when user clicks Start Server and shuts down cleanly on drop.
pub struct ContentServer {
    running: Arc<AtomicBool>,
    requests_served: Arc<AtomicUsize>,
    books_snapshot: Arc<Mutex<Vec<Book>>>,
    port: u16,
    handle: Option<thread::JoinHandle<()>>,
}

impl ContentServer {
    pub fn new(port: u16) -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            requests_served: Arc::new(AtomicUsize::new(0)),
            books_snapshot: Arc::new(Mutex::new(Vec::new())),
            port,
            handle: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn requests_served(&self) -> usize {
        self.requests_served.load(Ordering::Relaxed)
    }

    pub fn update_snapshot(&self, books: &[Book]) {
        if let Ok(mut guard) = self.books_snapshot.lock() {
            *guard = books.to_vec();
        }
    }

    pub fn start(&mut self, port: u16, books: &[Book]) -> Result<(), String> {
        self.stop();
        self.port = port;
        self.update_snapshot(books);

        let addr = format!("127.0.0.1:{port}");
        let server = Server::http(&addr)
            .map_err(|e| format!("Could not bind content server on {addr}: {e}"))?;

        self.running.store(true, Ordering::SeqCst);
        let running = Arc::clone(&self.running);
        let req_count = Arc::clone(&self.requests_served);
        let snap = Arc::clone(&self.books_snapshot);

        let handle = thread::spawn(move || {
            while running.load(Ordering::Relaxed) {
                match server.recv_timeout(Duration::from_millis(250)) {
                    Ok(Some(req)) => {
                        req_count.fetch_add(1, Ordering::Relaxed);
                        let url = req.url().to_owned();
                        let books_list = snap
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_default();

                        if url.starts_with("/opds") {
                            let xml = render_opds(&books_list);
                            let mut resp = Response::from_string(xml);
                            if let Ok(h) = Header::from_bytes(
                                b"Content-Type",
                                b"application/atom+xml; charset=utf-8",
                            ) {
                                resp.add_header(h);
                            }
                            let _ = req.respond(resp);
                        } else {
                            let html = render_web_library(&books_list, port);
                            let mut resp = Response::from_string(html);
                            if let Ok(h) = Header::from_bytes(
                                b"Content-Type",
                                b"text/html; charset=utf-8",
                            ) {
                                resp.add_header(h);
                            }
                            let _ = req.respond(resp);
                        }
                    }
                    Ok(None) => {}
                    Err(_) => break,
                }
            }
        });

        self.handle = Some(handle);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ContentServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn render_web_library(books: &[Book], port: u16) -> String {
    let mut rows = String::new();
    for b in books {
        let fmts = b
            .formats
            .iter()
            .map(|f| format!("<span class=\"pill\">{}</span>", xml_escape(&f.format)))
            .collect::<Vec<_>>()
            .join(" ");
        rows.push_str(&format!(
            "<div class=\"card\"><div class=\"title\">{}</div><div class=\"author\">{}</div>\
             <div class=\"meta\">{} · {} pages</div><div class=\"fmts\">{fmts}</div></div>",
            xml_escape(&b.title),
            xml_escape(&b.authors_display()),
            xml_escape(&b.publisher),
            b.pages
        ));
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>FerriShelves Content Server</title>\
         <style>body{{margin:0;background:#0d0e11;color:#eceef2;font-family:Inter,system-ui,sans-serif;}}\
         header{{padding:16px 28px;border-bottom:1px solid rgba(255,255,255,0.09);display:flex;justify-content:space-between;background:#141519;}}\
         .grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:14px;padding:24px;}}\
         .card{{background:#1b1d23;border:1px solid rgba(255,255,255,0.09);border-radius:3px;padding:14px;}}\
         .title{{font-weight:600;margin-bottom:4px;}}.author{{color:#9aa0ae;font-size:13px;}}\
         .meta{{color:#626876;font-family:monospace;font-size:11px;margin:8px 0;}}\
         .pill{{display:inline-block;padding:2px 6px;border-radius:3px;background:rgba(79,139,255,0.16);color:#4f8bff;font-size:11px;font-family:monospace;}}\
         a{{color:#4f8bff;text-decoration:none;}}</style></head><body>\
         <header><strong>FERRISHELVES CONTENT SERVER</strong><span>{} books · <a href=\"/opds\">OPDS Feed</a> · :{port}</span></header>\
         <div class=\"grid\">{rows}</div></body></html>",
        books.len()
    )
}

fn render_opds(books: &[Book]) -> String {
    let mut entries = String::new();
    for b in books {
        entries.push_str(&format!(
            "  <entry><title>{}</title><id>urn:uuid:{}</id><author><name>{}</name></author>\
             <summary>{}</summary></entry>\n",
            xml_escape(&b.title),
            xml_escape(&b.uuid),
            xml_escape(&b.authors_display()),
            xml_escape(&b.comments)
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <feed xmlns=\"http://www.w3.org/2005/Atom\">\n\
           <id>urn:ferrishelves:opds</id>\n\
           <title>FerriShelves OPDS Catalog</title>\n\
           {entries}</feed>"
    )
}
