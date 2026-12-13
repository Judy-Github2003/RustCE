#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "RustCE Studio currently targets Windows. Use the rustce CLI or stdio server on this platform."
    );
    std::process::exit(2);
}

#[cfg(windows)]
mod windows_app {
    use serde_json::{Value, json};
    use std::{sync::mpsc, thread, time::Duration};
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::{Icon, WindowBuilder},
    };
    use wry::{NewWindowResponse, WebContext, WebViewBuilder};

    enum Message {
        Data(String),
        Test(i32),
    }

    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        id: u64,
        action: String,
        params: Value,
    }

    // WebView2 uses JavaScript numbers. Preserve wider integers as decimal strings.
    fn for_display(data: &mut Value) {
        match data {
            Value::Array(items) => items.iter_mut().for_each(for_display),
            Value::Object(obj) => obj.values_mut().for_each(for_display),
            Value::Number(n)
                if (n.is_u64() || n.is_i64())
                    && n.as_f64().is_some_and(|v| v.abs() > 9_007_199_254_740_991.) =>
            {
                *data = Value::String(n.to_string());
            }
            _ => {}
        }
    }

    fn html(smoke: bool) -> String {
        #[cfg(feature = "desktop-test")]
        let test = if smoke {
            include_str!("../tests/desktop.js")
        } else {
            ""
        };
        #[cfg(not(feature = "desktop-test"))]
        let test = {
            let _ = smoke;
            ""
        };
        let app = include_str!("../ui/app.js");
        let css = include_str!("../ui/app.css");
        let ipc = include_str!("../ui/bridge.js");
        let inspector = include_str!("../ui/inspect.js");
        let style = include_str!("../ui/inspect.css");
        include_str!("../ui/index.html")
           .replace("<link rel=\"stylesheet\" href=\"app.css\">",&format!("<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; object-src 'none'; base-uri 'none'; form-action 'none'\"><style>{css}</style>"))
           .replace("<script src=\"app.js\"></script>", &format!("<style>{style}</style><script>{ipc}</script><script>{inspector}</script><script>{app}</script><script>{test}</script>"))
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let smoke = cfg!(feature = "desktop-test")
            && std::env::args().nth(1).as_deref() == Some("--smoke-test");
        let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
        let icon = Icon::from_rgba(
            include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
            64,
            64,
        )?;
        let window = WindowBuilder::new()
            .with_visible(!smoke)
            .with_title("RustCE")
            .with_window_icon(Some(icon))
            .with_inner_size(LogicalSize::new(1180., 800.))
            .with_min_inner_size(LogicalSize::new(840., 600.))
            .build(&event_loop)?;
        let (tx, rx) = mpsc::sync_channel::<Request>(8);
        let dispatch = event_loop.create_proxy();
        thread::spawn(move || {
            for job in rx {
                let answer = match rustce::run(&job.action, job.params) {
                    Ok(mut data) => {
                        for_display(&mut data);
                        json!({"id":job.id,"result":data})
                    }
                    Err(error) => json!({"id":job.id,"error":error}),
                };
                if dispatch
                    .send_event(Message::Data(answer.to_string()))
                    .is_err()
                {
                    break;
                }
            }
        });
        if smoke {
            let timer = event_loop.create_proxy();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(25));
                let _ = timer.send_event(Message::Test(3));
            });
        }
        let events = event_loop.create_proxy();
        let profile = std::path::PathBuf::from(
            std::env::var_os("LOCALAPPDATA").ok_or("missing local app data")?,
        )
        .join("RustCE")
        .join("WebView");
        let mut context = WebContext::new(Some(profile));
        let view = WebViewBuilder::new_with_web_context(&mut context)
            .with_devtools(false)
            .with_navigation_handler(|url| {
                matches!(
                    url.as_str(),
                    "about:blank"
                        | "http://rustce.localhost/"
                        | "rustce://localhost/"
                        | "https://rustce.localhost/"
                )
            })
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |req| {
                let body = req.body();
                if smoke && (body == "smoke-pass" || body == "smoke-fail") {
                    let _ =
                        events.send_event(Message::Test(if body == "smoke-pass" { 0 } else { 1 }));
                    return;
                }
                if body.len() <= rustce::MAX_REQUEST
                    && let Ok(job) = serde_json::from_str::<Request>(body)
                {
                    let id = job.id;
                    if tx.try_send(job).is_err() {
                        let _ = events
                            .send_event(Message::Data(json!({"id":id,"error":"Busy"}).to_string()));
                    }
                }
            })
            .with_custom_protocol("rustce".into(), move |_, req| {
                let mut reply = wry::http::Response::builder()
                    .header("Content-Type", "text/html; charset=utf-8")
                    .header("Cache-Control", "no-store");
                let data = if req.uri().path() == "/" {
                    html(smoke)
                } else {
                    reply = reply.status(404);
                    String::new()
                };
                reply
                    .body(data.into_bytes().into())
                    .expect("static headers")
            })
            .with_url("rustce://localhost/")
            .build(&window)?;
        event_loop.run(move |event, _, flow| {
            *flow = ControlFlow::Wait;
            match event {
                Event::WindowEvent {
                    window_id,
                    event: WindowEvent::CloseRequested,
                    ..
                } if window_id == window.id() => *flow = ControlFlow::Exit,
                Event::UserEvent(Message::Data(value)) => {
                    // Pass JSON through JSON.parse, keeping property names as ordinary data.
                    let encoded = Value::String(value);
                    let _ = view.evaluate_script(&format!(
                        "window.onRustceResponse(JSON.parse({encoded}));"
                    ));
                }
                Event::UserEvent(Message::Test(code)) if smoke => {
                    *flow = ControlFlow::ExitWithCode(code)
                }
                _ => {}
            }
        })
    }
}
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    windows_app::run()
}
