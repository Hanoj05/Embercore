//! Kühlung: liest Temperaturen und Lüfter aus CoolerControl. Geregelt wird nur dort, nie über /sys.
//! Endpunkte und Felder laut `coolercontrold openapi` (5.2.1).

use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SERVER: &str = "http://localhost:11987";

#[derive(Clone, Debug, PartialEq)]
pub struct Fan {
    /// Beschriftung in CoolerControl, dort lässt sie sich ändern
    pub name: String,
    pub rpm: Option<u64>,
    pub duty: Option<f64>,
    /// Soll sich drehen und steht trotzdem
    pub alarm: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cooling {
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub fans: Vec<Fan>,
    /// Regelt die Karte selbst
    pub gpu_fans: Vec<Fan>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    Unreachable,
    NoToken,
    /// Andere Benutzer könnten die Datei lesen
    OpenToken,
    Refused,
    Strange(String),
}

/// Darunter halten viele Lüfter absichtlich an, das ist kein Alarm
const STARTS: f64 = 20.0;

pub fn token_file() -> PathBuf {
    gtk::glib::user_config_dir().join("embercore/coolercontrol-token")
}

/// Hier steht, wo sich schon einmal etwas gedreht hat. So fällt auch eine Pumpe auf, die schon beim Start steht.
fn seen_file() -> PathBuf {
    gtk::glib::user_config_dir().join("embercore/fans")
}

/// Legt die Token-Datei zum Ausfüllen an, nur für den eigenen Benutzer lesbar. Eine vorhandene bleibt, wie sie ist.
fn prepare(file: &Path) -> std::io::Result<()> {
    if let Some(folder) = file.parent() { fs::create_dir_all(folder)? }
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file)?
        .write_all(b"# Paste your CoolerControl token into the next line and save. Lines with # are ignored.\n")
}

fn token(file: &Path) -> Result<String, Trouble> {
    let mode = fs::metadata(file).map_err(|_| Trouble::NoToken)?.permissions().mode();
    if mode & 0o077 != 0 { return Err(Trouble::OpenToken) }
    let text = fs::read_to_string(file).map_err(|_| Trouble::NoToken)?;
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let token = lines.next().ok_or(Trouble::NoToken)?.to_string();
    if lines.next().is_some() || !token.bytes().all(|b| b.is_ascii_graphic()) { return Err(Trouble::NoToken) }
    Ok(token)
}

pub struct Client {
    agent: ureq::Agent,
    server: String,
    token: PathBuf,
    /// Antwort von /devices, gilt bis zum nächsten Fehler
    devices: Option<Value>,
    /// Anschlüsse, an denen sich schon einmal etwas gedreht hat, auch bei früheren Starts
    seen: HashSet<String>,
    seen_file: PathBuf,
}

impl Client {
    pub fn new() -> Self {
        let _ = prepare(&token_file()); // gibt es sie schon oder geht es nicht, sagt das die Seite
        Self::at(SERVER, token_file(), seen_file())
    }

    fn at(server: &str, token: PathBuf, seen_file: PathBuf) -> Self {
        let config = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(4)))
            .max_redirects(0).http_status_as_error(false).build(); // der Token geht nirgendwo anders hin
        let seen = fs::read_to_string(&seen_file).unwrap_or_default().lines().map(str::to_string).collect();
        Self { agent: config.into(), server: server.into(), token, devices: None, seen, seen_file }
    }

    fn get(&self, path: &str, token: Option<&str>) -> Result<Value, Trouble> {
        let mut request = self.agent.get(format!("{}{path}", self.server));
        if let Some(token) = token { request = request.header("Authorization", format!("Bearer {token}")) }
        let mut response = request.call().map_err(|_| Trouble::Unreachable)?;
        match response.status().as_u16() {
            200 => {}
            401 | 403 => return Err(Trouble::Refused),
            code => return Err(Trouble::Strange(format!("Answer {code} to {path}"))),
        }
        let text = response.body_mut().read_to_string().map_err(|_| Trouble::Unreachable)?;
        serde_json::from_str(&text).map_err(|_| Trouble::Strange(format!("Unreadable answer to {path}")))
    }

    pub fn read(&mut self) -> Result<Cooling, Trouble> {
        let result = self.try_read();
        if result.is_err() { self.devices = None }
        result
    }

    fn try_read(&mut self) -> Result<Cooling, Trouble> {
        // Zuerst ohne Token: läuft CoolerControl nicht, hilft auch kein Token
        if self.devices.is_none() { self.get("/handshake", None)?; }
        let token = token(&self.token)?;
        if self.devices.is_none() { self.devices = Some(self.get("/devices", Some(&token))?) }
        let status = self.get("/status", Some(&token))?;
        let known = self.seen.len();
        let cooling = evaluate(self.devices.as_ref().unwrap_or(&Value::Null), &status, &mut self.seen);
        if self.seen.len() > known {
            // Klappt das Merken nicht, gilt es wenigstens bis zum Beenden
            let lines: String = self.seen.iter().map(|key| format!("{key}\n")).collect();
            let _ = fs::write(&self.seen_file, lines);
        }
        Ok(cooling)
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn evaluate(devices: &Value, status: &Value, seen: &mut HashSet<String>) -> Cooling {
    let mut out = Cooling::default();
    for device in list(&devices["devices"]) {
        let uid = device["uid"].as_str().unwrap_or_default();
        // status_history: älteste zuerst
        let Some(now) = list(&status["devices"]).iter().find(|d| d["uid"] == uid).and_then(|d| list(&d["status_history"]).last())
        else { continue };
        let info = &device["info"];
        let kind = device["type"].as_str().unwrap_or_default();
        let temp = |wanted: &[&str]| {
            let temps = list(&now["temps"]);
            let label = |t: &Value| info["temps"][t["name"].as_str().unwrap_or_default()]["label"].as_str().unwrap_or_default().to_lowercase();
            temps.iter().find(|t| wanted.iter().any(|w| label(t).contains(w))).or(temps.first())?["temp"].as_f64()
        };
        match kind {
            "CPU" if out.cpu.is_none() => out.cpu = temp(&["package", "tctl", "tdie"]),
            "GPU" if out.gpu.is_none() => out.gpu = temp(&["gpu"]),
            _ => {}
        }
        for channel in list(&now["channels"]) {
            let id = channel["name"].as_str().unwrap_or_default();
            let (rpm, duty) = (channel["rpm"].as_u64(), channel["duty"].as_f64());
            // Auch CPU-Takt, Leistung und Auslastung sind Kanäle; nur Lüfter haben eine Drehzahl oder sind regelbar
            if rpm.is_none() && info["channels"][id]["speed_options"].is_null() { continue }
            let name = info["channels"][id]["label"].as_str().unwrap_or(id).to_string();
            if kind == "GPU" {
                out.gpu_fans.push(Fan { name, rpm, duty, alarm: false });
                continue;
            }
            let key = format!("{uid}/{id}");
            if rpm.unwrap_or(0) > 0 { seen.insert(key.clone()); }
            if rpm == Some(0) && !seen.contains(&key) { continue } // leerer Anschluss
            out.fans.push(Fan { name, rpm, duty, alarm: rpm == Some(0) && duty.is_none_or(|d| d >= STARTS) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    /// Aufbau nach den Schemas DevicesResponse und StatusResponse
    fn devices(pump: &str) -> Value {
        let fan = |label: &str| json!({"label": label, "speed_options": {"min_duty": 0, "max_duty": 100, "fixed_enabled": true, "extension": null}});
        json!({"devices": [
            {"uid": "c", "type": "CPU", "system_name": "cpu", "info": {"temps": {"temp2": {"label": "Core 0", "number": 2}, "temp1": {"label": "Package id 0", "number": 1}},
                "channels": {"CPU Load": {"label": "CPU Load", "speed_options": null}}}},
            {"uid": "g", "type": "GPU", "system_name": "gpu", "info": {"temps": {"gpu": {"label": "GPU Temp", "number": 1}}, "channels": {"fan1": fan("Fan 1"), "fan2": fan("Fan 2")}}},
            {"uid": "b", "type": "Hwmon", "system_name": "board", "info": {"driver_info": {"name": "board", "drv_type": "Kernel"}, "temps": {},
                "channels": {"fan1": fan("CPU Fan"), "fan2": fan(pump), "fan3": fan("System Fan #1"), "fan4": fan("System Fan #2"), "fan8": fan("System Fan #6")}}},
        ]})
    }

    fn status(pump: u64, rear: u64, duty: f64) -> Value {
        let ch = |name: &str, rpm: u64, duty: f64| json!({"name": name, "rpm": rpm, "duty": duty});
        let old = json!({"timestamp": "", "temps": [{"name": "temp1", "temp": 1.0}], "channels": []});
        json!({"devices": [
            {"uid": "c", "type": "CPU", "status_history": [old, {"timestamp": "", "temps": [{"name": "temp2", "temp": 50.0}, {"name": "temp1", "temp": 63.5}],
                "channels": [{"name": "CPU Load", "duty": 12.0}]}]},
            {"uid": "g", "type": "GPU", "status_history": [{"timestamp": "", "temps": [{"name": "gpu", "temp": 48.0}], "channels": [ch("fan1", 0, 0.0), ch("fan2", 0, 0.0)]}]},
            {"uid": "b", "type": "Hwmon", "status_history": [{"timestamp": "", "channels": [
                ch("fan8", 1023, 40.0), ch("fan1", 922, 33.0), ch("fan2", pump, duty), ch("fan3", rear, 60.0), ch("fan4", 0, 60.0)]}]},
        ]})
    }

    #[test]
    fn reads_fans() {
        let mut seen = HashSet::new();
        let names = |c: &Cooling| c.fans.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        let c = evaluate(&devices("Pump Fan"), &status(3092, 0, 75.0), &mut seen);
        assert_eq!((c.cpu, c.gpu), (Some(63.5), Some(48.0)));
        // Leere Anschlüsse fehlen und lösen keinen Alarm aus
        assert_eq!(names(&c), ["System Fan #6", "CPU Fan", "Pump Fan"]);
        assert_eq!((c.fans[2].rpm, c.fans[2].duty), (Some(3092), Some(75.0)));
        assert_eq!(c.gpu_fans.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Fan 1", "Fan 2"]);
        assert!(!c.fans.iter().chain(&c.gpu_fans).any(|f| f.alarm));
        // Eine stehende Pumpe darf nie als leerer Anschluss gelten
        let c = evaluate(&devices("Pump Fan"), &status(0, 0, 75.0), &mut seen);
        assert_eq!(names(&c).len(), 3);
        assert_eq!(c.fans.iter().map(|f| f.alarm).collect::<Vec<_>>(), [false, false, true]);
        // Wer kaum angesteuert wird, darf stehen
        assert!(!evaluate(&devices("Pump Fan"), &status(0, 0, 10.0), &mut seen).fans[2].alarm);
        // Ein weiterer Lüfter taucht auf, sobald er sich dreht, und bleibt dann
        assert_eq!(names(&evaluate(&devices("Pump Fan"), &status(3092, 700, 75.0), &mut seen))[3], "System Fan #1");
        assert_eq!(names(&evaluate(&devices("Pump Fan"), &status(3092, 0, 75.0), &mut seen)).len(), 4);
        // In CoolerControl umbenannt
        assert_eq!(evaluate(&devices("AIO"), &status(3092, 0, 75.0), &mut HashSet::new()).fans[2].name, "AIO");
        // Unsinn stürzt nicht ab
        assert_eq!(evaluate(&json!([1]), &json!("x"), &mut seen), Cooling::default());
    }

    /// Eine Pumpe, die schon beim Start steht, muss nach einem Neustart von Embercore auffallen
    #[test]
    fn remembers_fans() {
        let folder = std::env::temp_dir().join(format!("embercore-fans-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (token, seen) = (folder.join("token"), folder.join("fans"));
        fs::write(&token, "cc_x").unwrap();
        fs::set_permissions(&token, fs::Permissions::from_mode(0o600)).unwrap();
        let read = |pump: u64| {
            let (address, _) = server("200 OK", status(pump, 0, 75.0).to_string(), 1);
            let mut client = Client::at(&address, token.clone(), seen.clone());
            client.devices = Some(devices("Pump Fan"));
            client.read().unwrap()
        };
        assert_eq!(read(0).fans.len(), 2);
        assert_eq!(read(3092).fans.len(), 3);
        assert!(read(0).fans[2].alarm);
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Kleiner Server, der alle Anfragen gleich beantwortet und die Kopfzeilen zurückgibt
    fn server(code: &'static str, body: String, count: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        (address, std::thread::spawn(move || (0..count).map(|_| {
            let (mut stream, _) = listener.accept().unwrap();
            let head: Vec<String> = BufReader::new(&stream).lines().map(Result::unwrap).take_while(|l| !l.is_empty()).collect();
            write!(stream, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            head.join("\n")
        }).collect()))
    }

    #[test]
    fn troubles() {
        let folder = std::env::temp_dir().join(format!("embercore-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("token");
        // Port 1: dort lauscht niemand
        assert_eq!(Client::at("http://127.0.0.1:1", file.clone(), folder.join("fans")).read(), Err(Trouble::Unreachable));
        let (address, _) = server("200 OK", "{}".into(), 1);
        assert_eq!(Client::at(&address, file.clone(), folder.join("fans")).read(), Err(Trouble::NoToken));

        // Die angelegte Datei ist noch kein Token; darunter eingefügt oder ganz ersetzt zählt er, überschrieben wird er nie
        prepare(&file).unwrap();
        assert_eq!((fs::metadata(&file).unwrap().permissions().mode() & 0o777, token(&file)), (0o600, Err(Trouble::NoToken)));
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, format!("{text}\n cc_geheim \n")).unwrap();
        assert!(prepare(&file).is_err());
        assert_eq!(token(&file), Ok("cc_geheim".into()));
        fs::write(&file, "cc_geheim\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(token(&file), Err(Trouble::OpenToken));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let (address, heads) = server("200 OK", "{\"devices\": []}".into(), 3);
        assert_eq!(Client::at(&address, file.clone(), folder.join("fans")).read(), Ok(Cooling::default()));
        let heads = heads.join().unwrap();
        assert!(heads[0].starts_with("GET /handshake") && !heads[0].contains("cc_geheim"));
        assert!(heads[1].starts_with("GET /devices") && heads[1].to_lowercase().contains("authorization: bearer cc_geheim"));
        assert!(heads[2].starts_with("GET /status"));

        let (address, _) = server("401 Unauthorized", "{}".into(), 1);
        assert_eq!(Client::at(&address, file.clone(), folder.join("fans")).get("/devices", Some("x")), Err(Trouble::Refused));
        let (address, _) = server("200 OK", "<html>".into(), 1);
        assert!(matches!(Client::at(&address, file.clone(), folder.join("fans")).get("/status", None), Err(Trouble::Strange(_))));
        fs::write(&file, "a\nb").unwrap();
        assert_eq!(token(&file), Err(Trouble::NoToken));
        fs::remove_file(&file).unwrap();
        fs::remove_dir(&folder).unwrap();
    }
}
