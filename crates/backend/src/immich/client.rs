use std::time::Duration;

use bytes::Bytes;
use reqwest::Client;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, SERVER};
use tokio::io::AsyncRead;
use url::Url;
use uuid::Uuid;

use super::dto::{
    AcceptedFiles, AlbumPatch, AlbumSummary, AssetDetail, AssetFace, AssetSummary, BulkIdResponse,
    MapMarker, MediaTypes, NewTag, PeopleResponse, PersonSummary, PlaceName, SearchAssets,
    SearchResponse, SearchStatistics, ServerVersion, StackDetail, TagAssets, TagPatch, TagSummary,
    TimeBucket, TimeBucketAssets, UploadCheck, UploadCheckResponse, UploadResponse, UserName,
    or_empty,
};
use super::original::{self, Split};
use super::playback::{self, Playback};
use super::transport::{body_err, parse_json, run, run_idempotent, send, send_post_json};
use super::upload::{self, UploadRequest};
use super::{ImmichError, ImmichResult};
use crate::config::CfAccess;
use crate::telemetry::ErrorChain;

const API_KEY_HEADER: &str = "x-api-key";

#[derive(Debug, Clone, Copy)]
pub enum ClientTimeout {
    Total(Duration),
    Unbounded,
}

#[derive(Clone)]
pub enum ImmichAuth {
    ApiKey(String),
    Bearer(String),
}

impl std::fmt::Debug for ImmichAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ApiKey(_) => f.write_str("ApiKey(***)"),
            Self::Bearer(_) => f.write_str("Bearer(***)"),
        }
    }
}

impl ImmichAuth {
    fn header(&self) -> ImmichResult<(HeaderName, HeaderValue)> {
        let (name, value_str) = match self {
            Self::ApiKey(k) => (HeaderName::from_static(API_KEY_HEADER), k.clone()),
            Self::Bearer(t) => (reqwest::header::AUTHORIZATION, format!("Bearer {t}")),
        };
        let mut value = HeaderValue::from_str(&value_str)
            .map_err(|_| ImmichError::Decode("invalid auth header".into()))?;
        value.set_sensitive(true);
        Ok((name, value))
    }
}

#[derive(Debug, Clone)]
pub struct ImmichClient {
    http: Client,
    base: Url,
    auth_name: HeaderName,
    auth_value: HeaderValue,
}

impl ImmichClient {
    pub fn with_auth(
        base: Url,
        auth: ImmichAuth,
        timeout: ClientTimeout,
        cf_access: Option<&CfAccess>,
    ) -> ImmichResult<Self> {
        let mut headers = HeaderMap::new();
        headers.insert("accept", HeaderValue::from_static("application/json"));
        if let Some(cf_access) = cf_access {
            cf_access.insert_into(&mut headers);
        }
        let builder = Client::builder()
            .default_headers(headers)
            .connect_timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none());
        let http = match timeout {
            ClientTimeout::Total(limit) => builder.timeout(limit),
            ClientTimeout::Unbounded => builder,
        }
        .build()
        .map_err(|e| ImmichError::Transport(ErrorChain(&e).to_string()))?;
        let (auth_name, auth_value) = auth.header()?;
        Ok(Self {
            http,
            base,
            auth_name,
            auth_value,
        })
    }

    fn authed(&self, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        rb.header(self.auth_name.clone(), self.auth_value.clone())
    }

    fn url(&self, path: &str) -> ImmichResult<Url> {
        let path = path.trim_start_matches('/');
        let mut base = self.base.clone();
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        base.join(path)
            .map_err(|e| ImmichError::Decode(format!("url join: {e}")))
    }

    pub async fn ping(&self) -> ImmichResult<()> {
        let url = self.url("api/server/ping")?;
        send(self.authed(self.http.get(url))).await.map(|_| ())
    }

    pub async fn server_version(&self) -> ImmichResult<ServerVersion> {
        let url = self.url("api/server/version")?;
        let bytes = send(self.http.get(url)).await?;
        parse_json(&bytes)
    }

    pub async fn login_password(&self, email: &str, password: &str) -> ImmichResult<ImmichLogin> {
        let url = self.url("api/auth/login")?;
        let body = serde_json::json!({ "email": email, "password": password });
        let bytes = send_post_json(self.http.post(url).json(&body)).await?;
        parse_json(&bytes)
    }

    pub async fn me(&self) -> ImmichResult<ImmichUser> {
        self.get_json("api/users/me").await
    }

    pub async fn quota(&self) -> ImmichResult<super::dto::Quota> {
        self.get_json("api/users/me").await
    }

    pub async fn user(&self, id: Uuid) -> ImmichResult<UserName> {
        self.get_json(&format!("api/users/{id}")).await
    }

    pub async fn libraries(&self) -> ImmichResult<Vec<super::dto::Library>> {
        self.get_json("api/libraries").await
    }

    pub async fn scan_library(&self, id: Uuid) -> ImmichResult<()> {
        let url = self.url(&format!("api/libraries/{id}/scan"))?;
        send(self.authed(self.http.post(url))).await?;
        Ok(())
    }

    pub async fn server_features(&self) -> ImmichResult<ServerFeatures> {
        let url = self.url("api/server/features")?;
        let bytes = send(self.http.get(url)).await?;
        parse_json(&bytes)
    }

    pub async fn server_config(&self) -> ImmichResult<ServerConfig> {
        let url = self.url("api/server/config")?;
        let bytes = send(self.http.get(url)).await?;
        parse_json(&bytes)
    }

    pub async fn accepted_files(&self) -> ImmichResult<AcceptedFiles> {
        let url = self.url("api/server/media-types")?;
        let resp = run_idempotent(self.http.get(url)).await?;
        let cloudflare = resp
            .headers()
            .get(SERVER)
            .is_some_and(|server| server.as_bytes().eq_ignore_ascii_case(b"cloudflare"));
        let types: MediaTypes = parse_json(&resp.bytes().await.map_err(body_err)?)?;
        let extensions = [types.image, types.video, types.sidecar]
            .into_iter()
            .flatten()
            .map(|extension| extension.trim_start_matches('.').to_ascii_lowercase())
            .collect();
        Ok(AcceptedFiles {
            extensions,
            cloudflare,
        })
    }

    pub async fn oauth_authorize(
        &self,
        redirect_uri: &str,
        state: &str,
        code_challenge: &str,
    ) -> ImmichResult<String> {
        let url = self.url("api/oauth/authorize")?;
        let body = serde_json::json!({
            "redirectUri": redirect_uri,
            "state": state,
            "codeChallenge": code_challenge,
        });
        let bytes = send_post_json(self.http.post(url).json(&body)).await?;
        let parsed: OAuthAuthorize = parse_json(&bytes)?;
        Ok(parsed.url)
    }

    pub async fn oauth_callback(
        &self,
        callback_url: &str,
        state: &str,
        code_verifier: &str,
    ) -> ImmichResult<ImmichLogin> {
        let url = self.url("api/oauth/callback")?;
        let body = serde_json::json!({
            "url": callback_url,
            "state": state,
            "codeVerifier": code_verifier,
        });
        let bytes = send_post_json(self.http.post(url).json(&body)).await?;
        parse_json(&bytes)
    }

    pub async fn logout(&self) -> ImmichResult<()> {
        let url = self.url("api/auth/logout")?;
        send(self.authed(self.http.post(url))).await.map(|_| ())
    }

    pub async fn list_albums(&self) -> ImmichResult<Vec<AlbumSummary>> {
        self.get_json("api/albums").await
    }

    pub async fn albums_with_asset(&self, asset: Uuid) -> ImmichResult<Vec<AlbumSummary>> {
        self.get_json_query("api/albums", &[("assetId", &asset.to_string())])
            .await
    }

    pub async fn create_album(
        &self,
        name: &str,
        description: Option<&str>,
    ) -> ImmichResult<AlbumSummary> {
        let mut body = serde_json::json!({ "albumName": name });
        if let Some(description) = description {
            body["description"] = description.into();
        }
        self.post_json("api/albums", &body).await
    }

    pub async fn album(&self, id: Uuid) -> ImmichResult<AlbumSummary> {
        self.get_json(&format!("api/albums/{id}")).await
    }

    pub async fn update_album(&self, id: Uuid, patch: &AlbumPatch) -> ImmichResult<()> {
        let url = self.url(&format!("api/albums/{id}"))?;
        send(self.authed(self.http.patch(url).json(patch)))
            .await
            .map(|_| ())
    }

    pub async fn delete_album(&self, id: Uuid) -> ImmichResult<()> {
        let url = self.url(&format!("api/albums/{id}"))?;
        send(self.authed(self.http.delete(url))).await.map(|_| ())
    }

    pub async fn leave_album(&self, id: Uuid, user: Uuid) -> ImmichResult<()> {
        let url = self.url(&format!("api/albums/{id}/user/{user}"))?;
        send(self.authed(self.http.delete(url))).await.map(|_| ())
    }

    pub async fn asset_summary(&self, id: Uuid) -> ImmichResult<AssetSummary> {
        self.get_json(&format!("api/assets/{id}")).await
    }

    pub async fn map_markers(&self, query: &[(&str, String)]) -> ImmichResult<Vec<MapMarker>> {
        let pairs: Vec<(&str, &str)> = query.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let markers: Vec<MapMarker> = self.get_json_query("api/map/markers", &pairs).await?;
        Ok(markers.into_iter().filter(MapMarker::is_located).collect())
    }

    pub async fn reverse_geocode(&self, lat: f64, lon: f64) -> ImmichResult<Option<PlaceName>> {
        let (lat, lon) = (lat.to_string(), lon.to_string());
        let places: Vec<PlaceName> = self
            .get_json_query("api/map/reverse-geocode", &[("lat", &lat), ("lon", &lon)])
            .await?;
        Ok(places.into_iter().next())
    }

    pub async fn asset(&self, id: Uuid) -> ImmichResult<AssetDetail> {
        self.get_json(&format!("api/assets/{id}")).await
    }

    pub async fn thumbnail(&self, id: Uuid, size: ThumbSize) -> ImmichResult<(Bytes, String)> {
        let url = self.url(&format!("api/assets/{id}/thumbnail"))?;
        let req = self.authed(self.http.get(url).query(&[("size", size)]));
        self.bytes_with_content_type(req).await
    }

    pub async fn original(&self, id: Uuid) -> ImmichResult<Bytes> {
        let url = self.url(&format!("api/assets/{id}/original"))?;
        original::download(|| self.authed(self.http.get(url.clone())), Split::DEFAULT).await
    }

    pub async fn original_head(&self, id: Uuid, len: usize) -> ImmichResult<Bytes> {
        let url = self.url(&format!("api/assets/{id}/original"))?;
        original::head(self.authed(self.http.get(url)), len).await
    }

    pub async fn video_playback(
        &self,
        id: Uuid,
        headers: &HeaderMap,
        idle: Duration,
    ) -> ImmichResult<Playback> {
        let url = self.url(&format!("api/assets/{id}/video/playback"))?;
        playback::fetch(self.authed(self.http.get(url)), headers, idle).await
    }

    pub async fn list_people(&self, named_only: bool) -> ImmichResult<Vec<PersonSummary>> {
        let url = self.url("api/people")?;
        let req = self.authed(
            self.http
                .get(url)
                .query(&[("withHidden", "false"), ("size", "500")]),
        );
        let bytes = send(req).await?;
        let resp: PeopleResponse = parse_json(&bytes)?;
        let people = if named_only {
            resp.people
                .into_iter()
                .filter(|p| !p.name.is_empty())
                .collect()
        } else {
            resp.people
        };
        Ok(people)
    }

    pub async fn person_thumb(&self, id: Uuid) -> ImmichResult<(Bytes, String)> {
        let url = self.url(&format!("api/people/{id}/thumbnail"))?;
        self.bytes_with_content_type(self.authed(self.http.get(url)))
            .await
    }

    pub async fn asset_faces(&self, id: Uuid) -> ImmichResult<Vec<AssetFace>> {
        let url = self.url("api/faces")?;
        let req = self.authed(self.http.get(url).query(&[("id", id.to_string())]));
        let bytes = send(req).await?;
        parse_json(&bytes)
    }

    pub async fn list_tags(&self) -> ImmichResult<Vec<TagSummary>> {
        self.get_json("api/tags").await
    }

    pub async fn tags_of_assets(&self, asset_ids: &[Uuid]) -> ImmichResult<Vec<TagAssets>> {
        let body = serde_json::json!({ "assetIds": asset_ids });
        self.post_json("api/tags/assets/search", &body).await
    }

    pub async fn update_asset(
        &self,
        id: Uuid,
        body: &serde_json::Value,
    ) -> ImmichResult<AssetDetail> {
        self.patch_json(&format!("api/assets/{id}"), body).await
    }

    pub async fn update_assets(&self, body: &serde_json::Value) -> ImmichResult<()> {
        let url = self.url("api/assets")?;
        send(self.authed(self.http.patch(url).json(body)))
            .await
            .map(|_| ())
    }

    pub async fn trash_assets(&self, ids: &[Uuid]) -> ImmichResult<()> {
        let url = self.url("api/assets")?;
        let body = serde_json::json!({ "ids": ids, "force": false });
        send(self.authed(self.http.delete(url).json(&body)))
            .await
            .map(|_| ())
    }

    pub async fn restore_assets(&self, ids: &[Uuid]) -> ImmichResult<u64> {
        let url = self.url("api/trash/restore/assets")?;
        let body = serde_json::json!({ "ids": ids });
        let bytes = send(self.authed(self.http.post(url).json(&body))).await?;
        let resp: TrashResponse = parse_json(&bytes)?;
        Ok(resp.count)
    }

    pub async fn copy_asset(
        &self,
        source: Uuid,
        target: Uuid,
        flags: CopyFlags,
    ) -> ImmichResult<()> {
        let url = self.url("api/assets/copy")?;
        let body = serde_json::json!({
            "sourceId": source,
            "targetId": target,
            "sidecar": false,
            "albums": true,
            "sharedLinks": true,
            "favorite": flags.favorite,
            "stack": flags.stack,
        });
        run(self.authed(self.http.put(url).json(&body)))
            .await
            .map(|_| ())
    }

    pub async fn upsert_tags(&self, values: &[&str]) -> ImmichResult<Vec<TagSummary>> {
        self.put_json("api/tags", &serde_json::json!({ "tags": values }))
            .await
    }

    pub async fn create_tag(&self, tag: &NewTag) -> ImmichResult<TagSummary> {
        let url = self.url("api/tags")?;
        let bytes = send_post_json(self.authed(self.http.post(url).json(tag))).await?;
        parse_json(&bytes)
    }

    pub async fn update_tag(&self, id: Uuid, patch: &TagPatch) -> ImmichResult<TagSummary> {
        let url = self.url(&format!("api/tags/{id}"))?;
        let bytes = send(self.authed(self.http.patch(url).json(patch))).await?;
        parse_json(&bytes)
    }

    pub async fn delete_tag(&self, id: Uuid) -> ImmichResult<()> {
        let url = self.url(&format!("api/tags/{id}"))?;
        send(self.authed(self.http.delete(url))).await.map(|_| ())
    }

    pub async fn set_assets_tag(
        &self,
        tag_id: Uuid,
        asset_ids: &[Uuid],
        attach: bool,
    ) -> ImmichResult<Vec<BulkIdResponse>> {
        let path = format!("api/tags/{tag_id}/assets");
        let body = serde_json::json!({ "ids": asset_ids });
        if attach {
            self.put_json(&path, &body).await
        } else {
            self.delete_json(&path, &body).await
        }
    }

    pub async fn upload_asset<R>(&self, req: UploadRequest<'_, R>) -> ImmichResult<UploadResponse>
    where
        R: AsyncRead + Send + 'static,
    {
        let url = self.url("api/assets")?;
        parse_json(&upload::send(self.authed(self.http.post(url)), req).await?)
    }

    pub async fn add_assets_to_album(
        &self,
        album_id: Uuid,
        asset_ids: &[Uuid],
    ) -> ImmichResult<Vec<BulkIdResponse>> {
        let body = serde_json::json!({ "ids": asset_ids });
        self.put_json(&format!("api/albums/{album_id}/assets"), &body)
            .await
    }

    pub async fn remove_assets_from_album(
        &self,
        album_id: Uuid,
        asset_ids: &[Uuid],
    ) -> ImmichResult<Vec<BulkIdResponse>> {
        let body = serde_json::json!({ "ids": asset_ids });
        self.delete_json(&format!("api/albums/{album_id}/assets"), &body)
            .await
    }

    pub async fn get_stack(&self, id: Uuid) -> ImmichResult<StackDetail> {
        self.get_json(&format!("api/stacks/{id}")).await
    }

    pub async fn create_stack(&self, asset_ids: &[Uuid]) -> ImmichResult<StackDetail> {
        let url = self.url("api/stacks")?;
        let body = serde_json::json!({ "assetIds": asset_ids });
        let bytes = send(self.authed(self.http.post(url).json(&body))).await?;
        parse_json(&bytes)
    }

    pub async fn update_stack_primary(
        &self,
        stack_id: Uuid,
        primary_asset_id: Uuid,
    ) -> ImmichResult<StackDetail> {
        let body = serde_json::json!({ "primaryAssetId": primary_asset_id });
        self.patch_json(&format!("api/stacks/{stack_id}"), &body)
            .await
    }

    pub async fn folder_paths(&self) -> ImmichResult<Vec<String>> {
        self.get_json("api/view/folder/unique-paths").await
    }

    pub async fn folder_assets(&self, path: &str) -> ImmichResult<Vec<AssetDetail>> {
        let url = self.url("api/view/folder")?;
        let req = self.authed(self.http.get(url).query(&[("path", path)]));
        let bytes = send(req).await?;
        parse_json(&bytes)
    }

    pub async fn upload_check(&self, checksums: &[String]) -> ImmichResult<Vec<UploadCheck>> {
        let assets: Vec<serde_json::Value> = checksums
            .iter()
            .map(|checksum| serde_json::json!({ "id": checksum, "checksum": checksum }))
            .collect();
        let resp: UploadCheckResponse = self
            .post_json(
                "api/assets/bulk-upload-check",
                &serde_json::json!({ "assets": assets }),
            )
            .await?;
        Ok(resp.results)
    }

    pub async fn search_metadata(&self, body: &serde_json::Value) -> ImmichResult<SearchAssets> {
        let resp: SearchResponse = self.post_json("api/search/metadata", body).await?;
        Ok(resp.assets)
    }

    pub async fn search_smart(&self, body: &serde_json::Value) -> ImmichResult<SearchAssets> {
        let resp: SearchResponse = self.post_json("api/search/smart", body).await?;
        Ok(resp.assets)
    }

    pub async fn search_statistics(
        &self,
        body: &serde_json::Value,
    ) -> ImmichResult<SearchStatistics> {
        self.post_json("api/search/statistics", body).await
    }

    pub async fn search_suggestions(
        &self,
        params: &[(&str, &str)],
    ) -> ImmichResult<Vec<Option<String>>> {
        let url = self.url("api/search/suggestions")?;
        let bytes = send(self.authed(self.http.get(url).query(params))).await?;
        parse_json(&bytes)
    }

    pub async fn timeline_buckets(
        &self,
        params: &[(&str, String)],
    ) -> ImmichResult<Vec<TimeBucket>> {
        let url = self.url("api/timeline/buckets")?;
        let bytes = send(self.authed(self.http.get(url).query(params))).await?;
        parse_json(&bytes)
    }

    pub async fn timeline_bucket(
        &self,
        params: &[(&str, String)],
        bucket: &str,
    ) -> ImmichResult<TimeBucketAssets> {
        let url = self.url("api/timeline/bucket")?;
        let req = self
            .http
            .get(url)
            .query(params)
            .query(&[("timeBucket", bucket)]);
        let bytes = send(self.authed(req)).await?;
        parse_json(&bytes)
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, path: &str) -> ImmichResult<T> {
        self.get_json_query(path, &[]).await
    }

    async fn get_json_query<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> ImmichResult<T> {
        let url = self.url(path)?;
        let bytes = send(self.authed(self.http.get(url).query(query))).await?;
        parse_json(&bytes)
    }

    async fn put_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> ImmichResult<T> {
        let url = self.url(path)?;
        let bytes = send(self.authed(self.http.put(url).json(body))).await?;
        parse_json(&bytes)
    }

    async fn patch_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> ImmichResult<T> {
        let url = self.url(path)?;
        let bytes = send(self.authed(self.http.patch(url).json(body))).await?;
        parse_json(&bytes)
    }

    async fn delete_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> ImmichResult<T> {
        let url = self.url(path)?;
        let bytes = send(self.authed(self.http.delete(url).json(body))).await?;
        parse_json(&bytes)
    }

    async fn post_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> ImmichResult<T> {
        let url = self.url(path)?;
        let bytes = send_post_json(self.authed(self.http.post(url).json(body))).await?;
        parse_json(&bytes)
    }

    async fn bytes_with_content_type(
        &self,
        req: reqwest::RequestBuilder,
    ) -> ImmichResult<(Bytes, String)> {
        let resp = run(req).await?;
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("image/jpeg")
            .to_string();
        let bytes = resp.bytes().await.map_err(body_err)?;
        Ok((bytes, content_type))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CopyFlags {
    pub stack: bool,
    pub favorite: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImmichLogin {
    pub access_token: String,
    pub user_id: Uuid,
    pub user_email: String,
    #[serde(default, deserialize_with = "or_empty")]
    pub name: String,
    pub is_admin: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImmichUser {
    pub id: Uuid,
    pub email: String,
    #[serde(default, deserialize_with = "or_empty")]
    pub name: String,
    pub is_admin: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerFeatures {
    pub oauth: bool,
    pub oauth_auto_launch: bool,
    pub password_login: bool,
    pub smart_search: bool,
    pub ocr: bool,
    #[serde(default)]
    pub trash: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    #[serde(default)]
    pub oauth_button_text: String,
    #[serde(default)]
    pub trash_days: Option<u32>,
    #[serde(default)]
    pub external_domain: Option<String>,
    #[serde(default)]
    pub map_dark_style_url: Option<String>,
    #[serde(default)]
    pub map_light_style_url: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct TrashResponse {
    count: u64,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct OAuthAuthorize {
    url: String,
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThumbSize {
    Thumbnail,
    #[default]
    Preview,
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{header, header_exists, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    #[tokio::test]
    async fn cloudflare_access_headers_reach_immich() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/server/ping"))
            .and(header("cf-access-client-id", "id.access"))
            .and(header("cf-access-client-secret", "shh"))
            .and(header_exists(API_KEY_HEADER))
            .respond_with(ResponseTemplate::new(200).set_body_string("{\"res\":\"pong\"}"))
            .expect(1)
            .mount(&mock)
            .await;
        let cf_access = CfAccess::new("id.access", "shh").unwrap();
        let client = ImmichClient::with_auth(
            Url::parse(&mock.uri()).unwrap(),
            ImmichAuth::ApiKey("key".into()),
            ClientTimeout::Total(Duration::from_secs(5)),
            Some(&cf_access),
        )
        .unwrap();
        client.ping().await.unwrap();
    }

    #[tokio::test]
    async fn redirects_are_reported_distinctly() {
        let mock = MockServer::start().await;
        for code in [302u16, 307] {
            mock.reset().await;
            Mock::given(method("GET"))
                .and(path("/api/server/ping"))
                .respond_with(
                    ResponseTemplate::new(code)
                        .insert_header("location", "https://team.cloudflareaccess.com/login"),
                )
                .mount(&mock)
                .await;
            let client = ImmichClient::with_auth(
                Url::parse(&mock.uri()).unwrap(),
                ImmichAuth::ApiKey("key".into()),
                ClientTimeout::Total(Duration::from_secs(5)),
                None,
            )
            .unwrap();
            let err = client.ping().await.unwrap_err();
            assert!(
                matches!(err, ImmichError::Redirect(c) if c == code),
                "{err:?}"
            );
        }
    }
}
