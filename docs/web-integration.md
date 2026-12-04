# Web Framework & Client Integration Recipes

Copy-pasteable production patterns for **Axum**, **Actix-web**, distributed **Redis `AsyncReplayStore`**, and vanilla **HTML/JS** frontends.

---

## 1. Distributed Redis `AsyncReplayStore`

In multi-instance or serverless deployments, replace `InMemoryReplayStore` with an atomic Redis `SET key 1 EX ttl NX` store:

```rust,ignore
use captcha_rs::{AsyncReplayStore, ReplayFuture, ReplayResultFuture};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct RedisReplayStore {
    client: redis::Client,
}

impl RedisReplayStore {
    pub fn new(client: redis::Client) -> Self {
        Self { client }
    }
}

impl AsyncReplayStore for RedisReplayStore {
    fn consume_async<'a>(&'a self, token_id: &'a str, expires_at_unix: u64) -> ReplayFuture<'a> {
        let fut = self.try_consume_async(token_id, expires_at_unix);
        Box::pin(async move { fut.await.unwrap_or(false) })
    }

    fn try_consume_async<'a>(
        &'a self,
        token_id: &'a str,
        expires_at_unix: u64,
    ) -> ReplayResultFuture<'a> {
        let client = self.client.clone();
        let key = format!("captcha:used:{token_id}");
        Box::pin(async move {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let ttl = expires_at_unix.saturating_sub(now).max(1);

            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| format!("redis connect failed: {e}"))?;

            // Atomic SET key "1" NX EX <ttl>: returns Some("OK") only on first use
            let res: Option<String> = redis::cmd("SET")
                .arg(&key)
                .arg("1")
                .arg("NX")
                .arg("EX")
                .arg(ttl)
                .query_async(&mut conn)
                .await
                .map_err(|e| format!("redis SET failed: {e}"))?;

            Ok(res.is_some())
        })
    }
}
```

---

## 2. Axum Full Example (SVG + Audio + Replay Protection)

```rust,ignore
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use captcha_rs::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone)]
struct AppState {
    captcha: CaptchaService<TextEngine>,
    // Swap with `RedisReplayStore` for multi-node deployments:
    replay: InMemoryReplayStore,
}

#[derive(Serialize)]
struct ChallengeResponse {
    svg_data_uri: String,
    audio_data_uri: String,
    token: String,
    expires_at: u64,
}

#[derive(Deserialize)]
struct SubmitRequest {
    token: String,
    answer: String,
}

async fn get_captcha(State(state): State<AppState>) -> Result<Json<ChallengeResponse>, StatusCode> {
    let issued = state.captcha.issue().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(ChallengeResponse {
        // Both SVG and WAV audio pay zero rasterization cost and verify with the same token
        svg_data_uri: issued.challenge.to_svg_data_uri(),
        audio_data_uri: issued.challenge.to_audio_data_uri(),
        token: issued.token,
        expires_at: issued.expires_at,
    }))
}

async fn submit_form(
    State(state): State<AppState>,
    Json(body): Json<SubmitRequest>,
) -> Result<&'static str, (StatusCode, &'static str)> {
    state
        .captcha
        .verify_async(&body.token, &body.answer, &state.replay)
        .await
        .map_err(|err| match err {
            VerifyError::WrongSolution => (StatusCode::BAD_REQUEST, "Incorrect CAPTCHA"),
            VerifyError::Expired => (StatusCode::GONE, "CAPTCHA expired — please refresh"),
            VerifyError::Replayed => (StatusCode::CONFLICT, "CAPTCHA already used"),
            VerifyError::ReplayStoreError(_) => (StatusCode::SERVICE_UNAVAILABLE, "Try again later"),
            _ => (StatusCode::BAD_REQUEST, "Invalid CAPTCHA token"),
        })?;

    Ok("Verified!")
}

fn router(secret: String) -> Router {
    let engine = TextEngine::preset(Difficulty::Medium)
        .dark_mode(true)
        .build();
    let state = AppState {
        captcha: CaptchaService::new(engine, SecretKey::new(secret))
            .ttl(Duration::from_secs(300)),
        replay: InMemoryReplayStore::new(100_000),
    };

    Router::new()
        .route("/captcha", get(get_captcha))
        .route("/submit", post(submit_form))
        .with_state(state)
}
```

---

## 3. Actix-web Full Example

```rust,ignore
use actix_web::{App, HttpResponse, HttpServer, Responder, get, post, web};
use captcha_rs::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize)]
struct CaptchaPayload {
    image: String,
    token: String,
}

#[derive(Deserialize)]
struct VerifyPayload {
    token: String,
    solution: String,
}

#[get("/captcha")]
async fn issue_captcha(svc: web::Data<CaptchaService<TextEngine>>) -> impl Responder {
    match svc.issue() {
        Ok(issued) => match issued.challenge.to_jpeg_data_uri(80) {
            Ok(image) => HttpResponse::Ok().json(CaptchaPayload {
                image,
                token: issued.token,
            }),
            Err(_) => HttpResponse::InternalServerError().finish(),
        },
        Err(_) => HttpResponse::InternalServerError().finish(),
    }
}

#[post("/verify")]
async fn verify_captcha(
    svc: web::Data<CaptchaService<TextEngine>>,
    body: web::Json<VerifyPayload>,
) -> impl Responder {
    match svc.verify(&body.token, &body.solution) {
        Ok(()) => HttpResponse::Ok().body("Verified"),
        Err(VerifyError::WrongSolution) => HttpResponse::BadRequest().body("Wrong answer"),
        Err(VerifyError::Expired) => HttpResponse::Gone().body("Expired"),
        Err(VerifyError::Replayed) => HttpResponse::Conflict().body("Already used"),
        Err(_) => HttpResponse::BadRequest().body("Invalid token"),
    }
}

async fn run() -> std::io::Result<()> {
    let secret = std::env::var("CAPTCHA_SECRET").expect("CAPTCHA_SECRET must be set");
    let service = CaptchaService::new(TextEngine::medium(), SecretKey::new(secret))
        .ttl(Duration::from_secs(300))
        .replay_store(InMemoryReplayStore::new(100_000));
    let data = web::Data::new(service);

    HttpServer::new(move || {
        App::new()
            .app_data(data.clone())
            .service(issue_captcha)
            .service(verify_captcha)
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}
```

---

## 4. Frontend HTML/JS Client Snippets

### Visual + Accessible Audio Toggle

```html
<form id="form">
  <img id="captcha-img" alt="CAPTCHA verification challenge" width="190" height="64" />
  <audio id="captcha-audio" controls hidden></audio>
  <button type="button" id="toggle-audio">Listen</button>
  <button type="button" id="refresh">Refresh</button>
  <input id="answer" name="answer" autocomplete="off" required />
  <input id="token" name="token" type="hidden" />
  <button type="submit">Submit</button>
</form>

<script>
  async function loadCaptcha() {
    const res = await fetch('/captcha');
    const data = await res.json();
    document.getElementById('captcha-img').src = data.svg_data_uri;
    document.getElementById('captcha-audio').src = data.audio_data_uri;
    document.getElementById('token').value = data.token;
    document.getElementById('answer').value = '';
  }

  document.getElementById('toggle-audio').onclick = () => {
    const audio = document.getElementById('captcha-audio');
    audio.hidden = !audio.hidden;
    if (!audio.hidden) audio.play();
  };
  document.getElementById('refresh').onclick = loadCaptcha;
  loadCaptcha();
</script>
```

### Drop-in `<altcha-widget>` (Proof-of-Work)

```html
<script async defer src="https://cdn.jsdelivr.net/npm/altcha/dist/altcha.min.js" type="module"></script>
<form method="POST" action="/submit">
  <!-- Point challengeurl at your GET handler returning PowEngine::issue_altcha(...) JSON -->
  <altcha-widget challengeurl="/altcha-challenge"></altcha-widget>
  <button type="submit">Submit</button>
</form>
```

### Slider Jigsaw Client Positioning

```html
<div style="position:relative; width:300px; height:150px;">
  <img id="slider-bg" style="display:block; width:300px; height:150px;" />
  <img id="slider-piece" style="position:absolute; left:0; pointer-events:none;" />
</div>
<input id="slider-range" type="range" min="0" max="240" value="0" />

<script>
  // After fetching `{ background, piece, y, token }` from your server:
  // sliderBg.src = data.background;
  // sliderPiece.src = data.piece;
  // sliderPiece.style.top = `${data.y}px`;
  document.getElementById('slider-range').addEventListener('input', (e) => {
    document.getElementById('slider-piece').style.left = `${e.target.value}px`;
  });
  // Submit `{ token, x: Number(sliderRange.value) }` to your POST endpoint!
</script>
```
