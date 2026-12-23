//! Mises à jour automatiques depuis les releases GitHub.
//!
//! Le nouvel exécutable n'est installé que si son empreinte SHA-256 correspond à
//! celle publiée par GitHub. Windows autorise à renommer un programme en cours
//! d'exécution : on le met de côté, et il est supprimé au démarrage suivant.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub const REPO: &str = "mathisadv-cpu/calcurust";
const ASSET: &str = "calcurust.exe";
const MAX_SIZE: u64 = 100 * 1024 * 1024;

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Downloading(String),
    Ready(String),
    Failed(String),
}

#[derive(Clone)]
pub struct Updater(Arc<Mutex<State>>);

impl Updater {
    pub fn new() -> Self {
        cleanup();
        Self(Arc::new(Mutex::new(State::Idle)))
    }

    pub fn state(&self) -> State {
        self.0.lock().unwrap().clone()
    }

    /// Lance la vérification en arrière-plan ; `notify` est appelé à chaque changement d'état.
    pub fn start(&self, notify: impl Fn() + Send + 'static) {
        {
            let mut s = self.0.lock().unwrap();
            if matches!(*s, State::Checking | State::Downloading(_) | State::Ready(_)) {
                return;
            }
            *s = State::Checking;
        }
        let state = self.0.clone();
        std::thread::spawn(move || {
            let set = |s: State| {
                *state.lock().unwrap() = s;
                notify();
            };
            let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
            let result = std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| {
                run(&url, env!("CARGO_PKG_VERSION"), &exe, |v| set(State::Downloading(v.into())))
            });
            set(match result {
                Ok(Some(v)) => State::Ready(v),
                Ok(None) => State::UpToDate,
                Err(e) => State::Failed(e),
            });
        });
    }
}

fn old_path(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
}

fn parse_version(s: &str) -> Option<[u64; 3]> {
    let mut parts = s.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

fn get(url: &str) -> Result<Vec<u8>, String> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(std::time::Duration::from_secs(10)))
        .timeout_global(Some(std::time::Duration::from_secs(300)))
        .build()
        .into();
    agent
        .get(url)
        .header("User-Agent", "calcurust")
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(MAX_SIZE).read_to_vec())
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => "aucune version publiée".into(),
            ureq::Error::StatusCode(c) => format!("réponse {c} de GitHub"),
            _ => "connexion impossible".into(),
        })
}

/// Renvoie la version installée, ou `None` si l'application est déjà à jour.
fn run(url: &str, current: &str, exe: &Path, downloading: impl Fn(&str)) -> Result<Option<String>, String> {
    let json: serde_json::Value =
        serde_json::from_slice(&get(url)?).map_err(|_| "réponse illisible")?;
    let tag = json["tag_name"].as_str().ok_or("réponse incomplète")?;
    let latest = parse_version(tag).ok_or("numéro de version illisible")?;
    if Some(latest) <= parse_version(current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v').to_string();
    let asset = json["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|a| a["name"] == ASSET))
        .ok_or("exécutable absent de la version publiée")?;
    let link = asset["browser_download_url"].as_str().ok_or("lien absent")?;
    let expected = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("empreinte SHA-256 absente")?;

    downloading(&version);
    let data = get(link)?;
    let actual: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if !actual.eq_ignore_ascii_case(expected) {
        return Err("empreinte SHA-256 incorrecte, fichier refusé".into());
    }
    replace(exe, &data).map_err(|e| format!("écriture impossible ({e})"))?;
    Ok(Some(version))
}

fn replace(exe: &Path, data: &[u8]) -> std::io::Result<()> {
    let new = exe.with_extension(format!("new{}", std::process::id()));
    let old = old_path(exe);
    let result = std::fs::write(&new, data).and_then(|()| {
        let _ = std::fs::remove_file(&old);
        std::fs::rename(exe, &old)?;
        std::fs::rename(&new, exe).inspect_err(|_| {
            // On remet l'ancienne version en place.
            let _ = std::fs::rename(&old, exe);
        })
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Mini-serveur : /latest décrit la release, /exe renvoie le binaire.
    fn serve(tag: &'static str, digest: String) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let b = base.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut buf = [0; 2048];
                let n = s.read(&mut buf).unwrap();
                let body = if buf[..n].starts_with(b"GET /latest") {
                    format!(
                        r#"{{"tag_name":"{tag}","assets":[{{"name":"{ASSET}","browser_download_url":"{b}/exe","digest":"sha256:{digest}"}}]}}"#
                    )
                } else {
                    "nouveau".into()
                };
                write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                    .unwrap();
            }
        });
        format!("{base}/latest")
    }

    fn fake_exe(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("calcurust-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("calcurust.exe");
        std::fs::write(&exe, "ancien").unwrap();
        exe
    }

    fn sha(s: &str) -> String {
        Sha256::digest(s).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn installs_newer_version() {
        let exe = fake_exe("ok");
        let r = run(&serve("v1.10.0", sha("nouveau")), "1.9.0", &exe, |_| {});
        assert_eq!(r, Ok(Some("1.10.0".into())));
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nouveau");
        assert_eq!(std::fs::read_to_string(old_path(&exe)).unwrap(), "ancien");
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }

    #[test]
    fn rejects_bad_digest_and_ignores_same_version() {
        let exe = fake_exe("bad");
        assert!(run(&serve("v2.0.0", sha("autre")), "1.0.0", &exe, |_| {}).is_err());
        assert_eq!(run(&serve("v1.0.0", sha("nouveau")), "1.0.0", &exe, |_| {}), Ok(None));
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "ancien");
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }
}
