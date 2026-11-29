pub(crate) fn ntfy_url(target: &str) -> String {
    format!("https://ntfy.sh/{}", target)
}

pub async fn send_ntfy(target: &str, title: &str, body: &str) -> anyhow::Result<()> {
    if std::env::var("AUTODEV_NOTIFY_DRY_RUN").as_deref() == Ok("1") {
        return Ok(());
    }
    let _ = (title, body);
    let url = ntfy_url(target);
    let truncated = if body.len() > 200 { &body[..200] } else { body };
    reqwest::Client::new()
        .post(&url)
        .header("Title", title)
        .header("Priority", "default")
        .header("Tags", "white_check_mark")
        .body(truncated.to_string())
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("ntfy request failed: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ntfy_url_format() {
        assert_eq!(ntfy_url("my-topic"), "https://ntfy.sh/my-topic");
    }
}
