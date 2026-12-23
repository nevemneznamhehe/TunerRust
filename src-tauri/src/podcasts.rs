use quick_xml::{
    events::{BytesStart, Event},
    Reader, XmlVersion,
};
use reqwest::{Client, Url};
use serde_json::{json, Value};
use std::time::Duration;

const MAX_FEED_BYTES: usize = 4 * 1024 * 1024;
const MAX_EPISODES: usize = 50;

pub async fn search(query: &Value) -> Result<Value, String> {
    let query = query.as_str().unwrap_or_default().trim();
    if query.is_empty() {
        return Ok(json!([]));
    }
    let client = client()?;
    let response = client
        .get("https://itunes.apple.com/search")
        .query(&[("term", query), ("media", "podcast"), ("limit", "20")])
        .send()
        .await
        .map_err(|error| format!("Podcast search failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Podcast search failed: {error}"))?;
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("Apple Podcasts returned invalid JSON: {error}"))?;
    let results = body
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|result| {
            let feed_url = result.get("feedUrl")?.as_str()?;
            let title = result
                .get("collectionName")
                .or_else(|| result.get("trackName"))
                .and_then(Value::as_str)
                .unwrap_or("Podcast");
            let author = result
                .get("artistName")
                .and_then(Value::as_str)
                .unwrap_or("Unknown");
            let id = result
                .get("collectionId")
                .or_else(|| result.get("trackId"))
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| value.to_string())
                })
                .unwrap_or_else(|| feed_url.to_string());
            Some(json!({
                "id": id,
                "title": title,
                "author": author,
                "feedUrl": feed_url,
                "artwork": result.get("artworkUrl600")
                    .or_else(|| result.get("artworkUrl100"))
                    .and_then(Value::as_str).unwrap_or("")
            }))
        })
        .collect::<Vec<_>>();
    Ok(Value::Array(results))
}

pub async fn get_feed(feed_url: &Value) -> Result<Value, String> {
    let feed_url = feed_url
        .as_str()
        .ok_or_else(|| "Podcast feed URL must be a string".to_string())?;
    validate_feed_url(feed_url)?;
    let client = client()?;
    let response = client
        .get(feed_url)
        .send()
        .await
        .map_err(|error| format!("Could not download podcast feed: {error}"))?;
    if response
        .content_length()
        .map(|length| length as usize > MAX_FEED_BYTES)
        .unwrap_or(false)
    {
        return Err("Podcast feed exceeds the 4 MiB size limit".to_string());
    }
    let mut response = response
        .error_for_status()
        .map_err(|error| format!("Podcast feed request failed: {error}"))?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Could not read podcast feed: {error}"))?
    {
        if bytes.len() + chunk.len() > MAX_FEED_BYTES {
            return Err("Podcast feed exceeds the 4 MiB size limit".to_string());
        }
        bytes.extend_from_slice(&chunk);
    }
    let xml = String::from_utf8_lossy(&bytes);
    parse_feed(&xml, feed_url)
}

fn client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("TuneRust/1.2")
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|error| format!("Could not create podcast client: {error}"))
}

fn validate_feed_url(value: &str) -> Result<(), String> {
    let url = Url::parse(value).map_err(|error| format!("Invalid podcast feed URL: {error}"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("Podcast feed URL must use HTTP or HTTPS".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Podcast feed URLs must not contain credentials".to_string());
    }
    Ok(())
}

fn parse_feed(xml: &str, feed_url: &str) -> Result<Value, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut show_title = String::new();
    let mut show_author = String::new();
    let mut show_description = String::new();
    let mut show_artwork = String::new();
    let mut episodes = Vec::new();
    let mut item: Option<EpisodeBuilder> = None;
    let mut stack: Vec<String> = Vec::new();
    let mut capture_field: Option<(String, usize)> = None;

    loop {
        match reader
            .read_event()
            .map_err(|error| format!("Could not parse podcast RSS feed: {error}"))?
        {
            Event::Start(event) => {
                let name = local_name(event.local_name().as_ref());
                if name == "item" {
                    item = Some(EpisodeBuilder::default());
                } else if name == "image" {
                    if let Some(href) = attribute(&event, "href") {
                        if let Some(current) = item.as_mut() {
                            current.thumbnail = href;
                        } else {
                            show_artwork = href;
                        }
                    }
                } else if name == "enclosure" {
                    if let (Some(current), Some(url)) = (item.as_mut(), attribute(&event, "url")) {
                        current.audio_url = url;
                    }
                }
                let is_text_field = matches!(
                    name.as_str(),
                    "title" | "author" | "description" | "summary" | "duration" | "pubdate" | "url"
                );
                stack.push(name.clone());
                if is_text_field {
                    capture_field = Some((name, stack.len()));
                }
            }
            Event::Empty(event) => {
                let name = local_name(event.local_name().as_ref());
                if name == "image" {
                    if let Some(href) = attribute(&event, "href") {
                        if let Some(current) = item.as_mut() {
                            current.thumbnail = href;
                        } else {
                            show_artwork = href;
                        }
                    }
                } else if name == "enclosure" {
                    if let (Some(current), Some(url)) = (item.as_mut(), attribute(&event, "url")) {
                        current.audio_url = url;
                    }
                }
            }
            Event::Text(event) => {
                if let Some((field, depth)) = &capture_field {
                    if stack.len() >= *depth {
                        let text = event.xml10_content().to_string();
                        let text = quick_xml::escape::unescape(&text)
                            .map_err(|error| format!("Invalid text in podcast feed: {error}"))?
                            .into_owned();
                        if let Some(current) = item.as_mut() {
                            current.push(field, &text);
                        } else {
                            push_show_field(
                                field,
                                &text,
                                &mut show_title,
                                &mut show_author,
                                &mut show_description,
                                &mut show_artwork,
                            );
                        }
                    }
                }
            }
            Event::CData(event) => {
                if let Some((field, depth)) = &capture_field {
                    if stack.len() >= *depth {
                        let text = event.xml10_content().to_string();
                        if let Some(current) = item.as_mut() {
                            current.push(field, &text);
                        } else {
                            push_show_field(
                                field,
                                &text,
                                &mut show_title,
                                &mut show_author,
                                &mut show_description,
                                &mut show_artwork,
                            );
                        }
                    }
                }
            }
            Event::End(event) => {
                let name = local_name(event.local_name().as_ref());
                if let Some((_, depth)) = &capture_field {
                    if stack.len() == *depth {
                        capture_field = None;
                    }
                }
                if name == "item" {
                    if let Some(current) = item.take() {
                        if !current.audio_url.is_empty() && episodes.len() < MAX_EPISODES {
                            episodes.push(current.into_json(&show_title, &show_artwork));
                        }
                    }
                }
                stack.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }

    if show_title.trim().is_empty() {
        show_title = "Podcast".to_string();
    }
    if show_author.trim().is_empty() {
        show_author = "Unknown Creator".to_string();
    }
    if show_artwork.is_empty() {
        show_artwork = find_rss_image_url(xml).unwrap_or_default();
    }
    Ok(json!({
        "show": {
            "id": format!("feed:{feed_url}"),
            "title": show_title,
            "author": show_author,
            "feedUrl": feed_url,
            "artwork": show_artwork,
            "description": show_description
        },
        "episodes": episodes
    }))
}

#[derive(Default)]
struct EpisodeBuilder {
    title: String,
    audio_url: String,
    duration: String,
    pub_date: String,
    description: String,
    thumbnail: String,
}

impl EpisodeBuilder {
    fn push(&mut self, field: &str, value: &str) {
        let field = field.to_ascii_lowercase();
        let target = match field.as_str() {
            "title" => &mut self.title,
            "duration" => &mut self.duration,
            "pubdate" => &mut self.pub_date,
            "description" | "summary" => &mut self.description,
            _ => return,
        };
        target.push_str(value);
    }

    fn into_json(self, show_title: &str, show_artwork: &str) -> Value {
        let title = nonempty(self.title, "Untitled Episode");
        let audio_url = self.audio_url;
        let id = format!("podcast:{audio_url}");
        json!({
            "id": id,
            "title": title,
            "audioUrl": audio_url,
            "duration": parse_duration(&self.duration),
            "pubDate": self.pub_date,
            "description": strip_markup(&self.description),
            "thumbnail": if self.thumbnail.is_empty() { show_artwork } else { &self.thumbnail },
            "showTitle": show_title
        })
    }
}

fn push_show_field(
    field: &str,
    value: &str,
    title: &mut String,
    author: &mut String,
    description: &mut String,
    artwork: &mut String,
) {
    match field {
        "title" if title.is_empty() => title.push_str(value),
        "author" if author.is_empty() => author.push_str(value),
        "description" | "summary" if description.is_empty() => description.push_str(value),
        "url" if artwork.is_empty() => artwork.push_str(value),
        _ => {}
    }
}

fn attribute(event: &BytesStart<'_>, name: &str) -> Option<String> {
    event
        .attributes()
        .filter_map(Result::ok)
        .find(|attribute| {
            attribute
                .key
                .local_name()
                .as_ref()
                .eq_ignore_ascii_case(name)
        })
        .and_then(|attribute| {
            attribute
                .normalized_value(XmlVersion::default())
                .ok()
                .map(|value| value.into_owned())
        })
}

fn local_name(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn parse_duration(value: &str) -> u64 {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return seconds;
    }
    let parts = value
        .split(':')
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>();
    match parts {
        Ok(parts) if parts.len() == 2 => parts[0].saturating_mul(60).saturating_add(parts[1]),
        Ok(parts) if parts.len() == 3 => parts[0]
            .saturating_mul(3600)
            .saturating_add(parts[1].saturating_mul(60))
            .saturating_add(parts[2]),
        _ => 0,
    }
}

fn find_rss_image_url(xml: &str) -> Option<String> {
    let start = xml.find("<image")?;
    let end = xml[start..].find("</image>")? + start;
    let block = &xml[start..end];
    let url_start = block.find("<url>")? + "<url>".len();
    let url_end = block[url_start..].find("</url>")? + url_start;
    Some(block[url_start..url_end].trim().to_string())
}

fn nonempty(value: String, fallback: &str) -> String {
    if value.trim().is_empty() {
        fallback.to_string()
    } else {
        value.trim().to_string()
    }
}

fn strip_markup(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut in_tag = false;
    for character in value.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => output.push(character),
            _ => {}
        }
    }
    output.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::{parse_duration, parse_feed, validate_feed_url};

    #[test]
    fn parses_rss_show_and_episodes() {
        let xml = r#"<rss><channel><title>Show</title><itunes:author>Host</itunes:author>
            <description>About</description><image><url>https://example.test/cover.jpg</url></image>
            <item><title>Episode 1</title><enclosure url="https://example.test/ep.mp3"/>
            <itunes:duration>1:02:03</itunes:duration><description><![CDATA[<p>Notes</p>]]></description>
            </item></channel></rss>"#;
        let feed = parse_feed(xml, "https://example.test/feed.xml").unwrap();
        assert_eq!(feed["show"]["title"], "Show");
        assert_eq!(feed["show"]["author"], "Host");
        assert_eq!(feed["episodes"][0]["title"], "Episode 1");
        assert_eq!(feed["episodes"][0]["duration"], 3723);
        assert_eq!(feed["episodes"][0]["description"], "Notes");
    }

    #[test]
    fn rejects_non_http_feed_urls_and_parses_duration_formats() {
        assert!(validate_feed_url("file:///C:/feed.xml").is_err());
        assert_eq!(parse_duration("90"), 90);
        assert_eq!(parse_duration("12:34"), 754);
    }
}
