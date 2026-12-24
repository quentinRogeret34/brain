//! The calendars of an Apple account, over CalDAV (RFC 4791).

use super::{CalendarEvent, TIMEOUT, Window, ics, unreachable};
use anyhow::{Context, Result, bail};
use futures_util::future::try_join_all;
use reqwest::{Method, StatusCode, Url};
use roxmltree::{Document, Node};

const SERVER: &str = "https://caldav.icloud.com/";

struct Account<'a> {
    client: &'a reqwest::Client,
    username: &'a str,
    password: &'a str,
    server: Url,
}

pub(super) async fn fetch(client: &reqwest::Client, username: &str, password: &str, window: Window) -> Result<Vec<CalendarEvent>> {
    Account { client, username, password, server: Url::parse(SERVER)? }.events(window).await
}

impl Account<'_> {
    async fn events(&self, window: Window) -> Result<Vec<CalendarEvent>> {
        let principal = self.find_address(&self.server, "d:current-user-principal", "current-user-principal").await?;
        let home = self.find_address(&principal, "c:calendar-home-set", "calendar-home-set").await?;
        let list = self.ask("PROPFIND", &home, "1", &properties("<d:resourcetype/><d:displayname/><c:supported-calendar-component-set/>")).await?;
        let lists = try_join_all(read_calendars(&list)?.into_iter().map(async |(name, address)| {
            let found = self.ask("REPORT", &home.join(&address)?, "1", &events_query(window)).await?;
            read_events(&found, &name, window)
        }))
        .await?;
        Ok(lists.into_iter().flatten().collect())
    }

    async fn find_address(&self, url: &Url, property: &str, name: &str) -> Result<Url> {
        let answer = self.ask("PROPFIND", url, "0", &properties(&format!("<{property}/>"))).await?;
        let document = Document::parse(&answer).context("réponse d'iCloud illisible")?;
        let holder = document.descendants().find(|node| node.tag_name().name() == name);
        let address = holder.and_then(|node| text_of(node, "href")).context("iCloud ne dit pas où sont les calendriers.")?;
        Ok(url.join(address)?)
    }

    async fn ask(&self, method: &str, url: &Url, depth: &str, body: &str) -> Result<String> {
        // The server names the next address: the password only goes to Apple.
        let same_server = url.origin() == self.server.origin();
        let apple = url.scheme() == "https" && url.host_str().is_some_and(|host| host.ends_with(".icloud.com"));
        if !same_server && !apple {
            bail!("iCloud a donné une adresse inattendue.");
        }
        let response = self
            .client
            .request(Method::from_bytes(method.as_bytes())?, url.clone())
            .basic_auth(self.username, Some(self.password))
            .header("Depth", depth)
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(body.to_string())
            .timeout(TIMEOUT)
            .send()
            .await
            .map_err(unreachable)?;
        match response.status() {
            status if status.is_success() => Ok(response.text().await.map_err(unreachable)?),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                bail!("Apple refuse la connexion : vérifie l'adresse du compte et le mot de passe d'app.")
            }
            status => bail!("iCloud a répondu {status}."),
        }
    }
}

fn properties(names: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop>{names}</d:prop></d:propfind>"#
    )
}

fn events_query(window: Window) -> String {
    let date = "%Y%m%dT%H%M%SZ";
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{}" end="{}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#,
        window.from.format(date),
        window.to.format(date)
    )
}

fn text_of<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.descendants().find(|child| child.tag_name().name() == name)?.text().map(str::trim)
}

/// The name and the address of each calendar that holds events.
fn read_calendars(answer: &str) -> Result<Vec<(String, String)>> {
    let document = Document::parse(answer).context("réponse d'iCloud illisible")?;
    let calendars = document.descendants().filter(|node| node.tag_name().name() == "response").filter_map(|response| {
        let has = |name: &str| response.descendants().any(|node| node.tag_name().name() == name);
        let holds_events = response.descendants().any(|node| node.attribute("name") == Some("VEVENT"));
        let is_calendar = has("calendar") && (holds_events || !has("comp"));
        is_calendar.then(|| Some((text_of(response, "displayname").unwrap_or("iCloud").to_string(), text_of(response, "href")?.to_string())))?
    });
    Ok(calendars.collect())
}

fn read_events(answer: &str, calendar: &str, window: Window) -> Result<Vec<CalendarEvent>> {
    let document = Document::parse(answer).context("réponse d'iCloud illisible")?;
    let files = document.descendants().filter(|node| node.tag_name().name() == "calendar-data").filter_map(|node| node.text());
    let lists: Vec<_> = files.map(|file| ics::events(file, Some(calendar), window)).collect::<Result<_>>()?;
    Ok(lists.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;
    use std::io::{Read, Write};

    /// Answers each request of the exchange with what follows its first line, then gives the requests back.
    fn serve(answers: Vec<(&'static str, String)>) -> (Url, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        let server = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..answers.len() {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                while !request.windows(2).any(|end| end == b"y>") {
                    let count = stream.read(&mut buffer).unwrap();
                    request.extend_from_slice(&buffer[..count]);
                    if count == 0 || String::from_utf8_lossy(&request).trim_end().ends_with("propfind>") {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&request).to_string();
                let body = answers.iter().find(|(start, _)| request.starts_with(start)).map_or("", |(_, body)| body.as_str());
                let status = if body.is_empty() { "401 Unauthorized" } else { "207 Multi-Status" };
                write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                seen.push(request);
            }
            seen
        });
        (url, server)
    }

    fn multistatus(responses: &str) -> String {
        format!(r#"<?xml version="1.0"?><multistatus xmlns="DAV:">{responses}</multistatus>"#)
    }

    fn window() -> Window {
        Window::around(DateTime::parse_from_rfc3339("2026-12-24T09:00:00Z").unwrap().to_utc())
    }

    #[tokio::test]
    async fn finds_the_calendars_then_their_events() {
        let event = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:1\nSUMMARY:Dentiste &amp; co\nDTSTART;TZID=Europe/Paris:20261228T100000\nEND:VEVENT\nEND:VCALENDAR";
        let (server, thread) = serve(vec![
            ("PROPFIND / ", multistatus("<response><href>/</href><propstat><prop><current-user-principal><href>/42/principal/</href></current-user-principal></prop></propstat></response>")),
            ("PROPFIND /42/principal/ ", multistatus(r#"<response><href>/42/principal/</href><propstat><prop><calendar-home-set xmlns="urn:ietf:params:xml:ns:caldav"><href xmlns="DAV:">/42/calendars/</href></calendar-home-set></prop></propstat></response>"#)),
            ("PROPFIND /42/calendars/ ", multistatus(r#"<response><href>/42/calendars/</href><propstat><prop><resourcetype><collection/></resourcetype></prop></propstat></response>
                <response><href>/42/calendars/home/</href><propstat><prop><displayname>Maison</displayname><resourcetype><collection/><calendar xmlns="urn:ietf:params:xml:ns:caldav"/></resourcetype><supported-calendar-component-set xmlns="urn:ietf:params:xml:ns:caldav"><comp name="VEVENT"/></supported-calendar-component-set></prop></propstat></response>
                <response><href>/42/calendars/tasks/</href><propstat><prop><displayname>Rappels</displayname><resourcetype><collection/><calendar xmlns="urn:ietf:params:xml:ns:caldav"/></resourcetype><supported-calendar-component-set xmlns="urn:ietf:params:xml:ns:caldav"><comp name="VTODO"/></supported-calendar-component-set></prop></propstat></response>"#)),
            ("REPORT /42/calendars/home/ ", multistatus(&format!(r#"<response><href>/42/calendars/home/1.ics</href><propstat><prop><calendar-data xmlns="urn:ietf:params:xml:ns:caldav">{event}</calendar-data></prop></propstat></response>"#))),
        ]);
        let client = reqwest::Client::new();
        let account = Account { client: &client, username: "lea@icloud.com", password: "abcd", server };
        let events = account.events(window()).await.unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!((events[0].title.as_str(), events[0].calendar.as_str()), ("Dentiste & co", "Maison"));
        assert_eq!(events[0].starts_at, 1_798_448_400_000);
        let requests = thread.join().unwrap();
        assert!(requests.iter().all(|request| request.to_lowercase().contains("authorization: basic bgvhqgljbg91zc5jb206ywjjza==")), "{requests:?}");
        assert!(requests[3].contains(r#"start="20261124T090000Z" end="20270324T090000Z""#), "{}", requests[3]);
    }

    #[tokio::test]
    async fn never_sends_the_password_to_someone_else() {
        let elsewhere = "<response><href>/</href><propstat><prop><current-user-principal><href>https://icloud.com.evil.fr/42/</href></current-user-principal></prop></propstat></response>";
        let (server, thread) = serve(vec![("PROPFIND / ", multistatus(elsewhere))]);
        let client = reqwest::Client::new();
        let account = Account { client: &client, username: "lea@icloud.com", password: "abcd", server };
        assert!(account.events(window()).await.unwrap_err().to_string().contains("inattendue"));
        thread.join().unwrap();
    }
}
