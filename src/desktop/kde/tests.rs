use super::*;
use std::{os::unix::fs::PermissionsExt, path::Path};

fn fake(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn kde(dir: &Path) -> Kde {
    Kde {
        programs: Some(dir.to_owned()),
        bus: Some("unix:path=/nonexistent".into()),
        desktop: "KDE".into(),
        version: "6".into(),
        limit: Duration::from_secs(2),
        modules: OnceCell::new(),
    }
}

/// The list as Plasma prints it in Portuguese.
const SCHEMES: &str = "echo 'Você tem os seguintes esquemas de cores no sistema:'
echo ' * BreezeClassic'
if [ -f \"$0.dark\" ]; then
  echo ' * BreezeDark (esquema de cores atual)'; echo ' * BreezeLight'
else
  echo ' * BreezeDark'; echo ' * BreezeLight (esquema de cores atual)'
fi";

#[test]
fn only_plasma_6_is_supported() {
    let dir = tempfile::tempdir().unwrap();
    for (desktop, version, ok) in [
        ("KDE", "6", true),
        ("KDE", "5", false),
        ("GNOME", "6", false),
        ("", "", false),
    ] {
        let mut kde = kde(dir.path());
        (kde.desktop, kde.version) = (desktop.into(), version.into());
        assert_eq!(kde.supported().is_ok(), ok, "{desktop} {version}");
    }
}

#[test]
fn the_current_scheme_is_the_only_one_in_parentheses() {
    let (names, current) = color_schemes("x\n * A\n * B (atual)\n");
    assert_eq!(
        (names, current),
        (vec!["A".into(), "B".into()], Some("B".into()))
    );
    assert_eq!(color_schemes(" * A (x)\n * B (y)\n").1, None);
    assert_eq!(color_schemes(" * A\n").1, None);
    assert!(color_schemes("nada").0.is_empty());
}

#[tokio::test]
async fn a_page_is_opened_with_its_module_and_the_x11_variant_wins() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("args");
    fake(
        dir.path(),
        "kcmshell6",
        "echo 'Módulos:'; echo 'kcm_colors   - Cores'; echo 'kcm_kwinoptions - A'; echo 'kcm_kwinoptions_x11 - B'",
    );
    fake(
        dir.path(),
        "systemsettings",
        &format!("echo \"$#:$*\" >> {}", log.display()),
    );
    let kde = kde(dir.path());
    for page in ["window_behavior", "colors"] {
        let step = kde
            .prepare(KdeCommand::OpenSettings, page, None)
            .await
            .unwrap();
        assert_eq!(kde.run(step).await.unwrap(), KdeOutcome::Sent);
    }
    assert_eq!(
        std::fs::read_to_string(log).unwrap(),
        "1:kcm_kwinoptions_x11\n1:kcm_colors\n"
    );
    let missing = kde
        .prepare(KdeCommand::OpenSettings, "bluetooth", None)
        .await
        .unwrap_err()
        .to_string();
    assert!(missing.contains("window_behavior, colors"), "{missing}");
    let pages = kde
        .query(KdeQuery::SettingsPages, "", AppFilter::default())
        .await
        .unwrap();
    assert_eq!(pages["pages"], json!(["window_behavior", "colors"]));
}

#[tokio::test]
async fn maximize_and_restore_ask_for_a_state_on_the_pinned_window() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("args");
    fake(
        dir.path(),
        "wmctrl",
        &format!("echo \"$*\" >> {}", log.display()),
    );
    let kde = kde(dir.path());
    for command in [KdeCommand::WindowMaximize, KdeCommand::WindowRestore] {
        let step = kde.prepare(command, "", Some("26")).await.unwrap();
        assert_eq!(kde.run(step).await.unwrap(), KdeOutcome::Sent);
        assert!(kde.prepare(command, "", None).await.is_err());
    }
    assert_eq!(
        std::fs::read_to_string(log).unwrap(),
        "-i -r 0x1a -b add,maximized_vert,maximized_horz\n\
         -i -r 0x1a -b remove,maximized_vert,maximized_horz\n"
    );
}

#[tokio::test]
async fn the_store_gets_the_search_as_one_argument_and_survives_the_caller() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("args");
    let done = dir.path().join("done");
    fake(
        dir.path(),
        "plasma-discover",
        &format!(
            "echo \"$#:$2\" > {}; sleep 1; touch {}",
            log.display(),
            done.display()
        ),
    );
    let kde = kde(dir.path());
    let step = kde
        .prepare(KdeCommand::SearchStore, "editor de fotos; rm x", None)
        .await
        .unwrap();
    assert_eq!(kde.run(step).await.unwrap(), KdeOutcome::Sent);
    assert!(!done.exists(), "did not wait for the window to close");
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert!(done.exists(), "the window was not killed");
    assert_eq!(
        std::fs::read_to_string(log).unwrap(),
        "2:editor de fotos; rm x\n"
    );
}

#[tokio::test]
async fn failing_missing_hung_and_chatty_programs() {
    let dir = tempfile::tempdir().unwrap();
    let kde = kde(dir.path());
    let missing = kde
        .prepare(KdeCommand::SearchStore, "x", None)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        missing.contains("plasma-discover is not installed"),
        "{missing}"
    );
    fake(dir.path(), "plasma-discover", "exit 3");
    let step = kde
        .prepare(KdeCommand::SearchStore, "x", None)
        .await
        .unwrap();
    assert!(kde.run(step).await.is_err());
    fake(dir.path(), "wmctrl", "sleep 30");
    let step = kde
        .prepare(KdeCommand::WindowClose, "", Some("42"))
        .await
        .unwrap();
    assert_eq!(step, KdeStep::Close("0x2a".into()));
    let error = kde.run(step).await.unwrap_err().to_string();
    assert!(error.contains("uncertain"), "{error}");
    fake(dir.path(), "kcmshell6", "head -c 300000 /dev/zero; echo");
    assert!(kde.pages().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_color_scheme_is_applied_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    fake(
        dir.path(),
        "plasma-apply-colorscheme",
        &format!(
            "if [ \"$1\" = --list-schemes ]; then\n{SCHEMES}\nelif [ \"$1\" = BreezeDark ]; then touch \"$0.dark\"; fi"
        ),
    );
    let kde = kde(dir.path());
    let set = |name| kde.prepare(KdeCommand::SetColorScheme, name, None);
    assert_eq!(
        set("BreezeLight").await.unwrap(),
        KdeStep::SchemeInUse("BreezeLight".into())
    );
    let unknown = set("Nope").await.unwrap_err().to_string();
    assert!(unknown.contains("BreezeClassic"), "{unknown}");
    // A change that does not take is not reported as confirmed.
    let step = set("BreezeClassic").await.unwrap();
    assert_eq!(kde.run(step).await.unwrap(), KdeOutcome::Sent);
    let step = set("BreezeDark").await.unwrap();
    assert_eq!(
        kde.run(step).await.unwrap(),
        KdeOutcome::Applied("Color scheme is now BreezeDark".into())
    );
    let listed = kde
        .query(KdeQuery::ColorSchemes, "", AppFilter::default())
        .await
        .unwrap();
    assert_eq!(listed["current"], "BreezeDark");
    fake(
        dir.path(),
        "plasma-apply-colorscheme",
        "echo \" * $(printf 'a%.0s' $(seq 500))\"",
    );
    let long = set("Nope").await.unwrap_err().to_string();
    assert!(long.len() < 200, "{long}");
    fake(dir.path(), "plasma-apply-colorscheme", "echo ?");
    assert!(set("BreezeDark").await.is_err());
}

#[cfg(feature = "tray")]
mod kwin {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        sync::{Arc, Mutex},
    };

    struct Component(Arc<Mutex<Vec<String>>>);

    #[zbus::interface(name = "org.kde.kglobalaccel.Component")]
    impl Component {
        #[zbus(name = "shortcutNames")]
        fn shortcut_names(&self) -> Vec<String> {
            vec!["Window Minimize".into(), "Overview".into()]
        }

        #[zbus(name = "invokeShortcut")]
        async fn invoke_shortcut(&self, name: String) {
            if name == "Overview" {
                std::future::pending::<()>().await;
            }
            self.0.lock().unwrap().push(name);
        }
    }

    struct Daemon(std::process::Child);

    impl Drop for Daemon {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[tokio::test]
    async fn the_named_kwin_shortcut_is_invoked_on_the_bus() {
        let mut child = std::process::Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut address = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let _daemon = Daemon(child);
        let address = address.trim().to_owned();
        let invoked = Arc::new(Mutex::new(Vec::new()));
        let _server = zbus::connection::Builder::address(address.as_str())
            .name("org.kde.kglobalaccel")
            .serve_at("/component/kwin", Component(invoked.clone()))
            .build()
            .await
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut kde = kde(dir.path());
        kde.bus = Some(address);
        let step = kde
            .prepare(KdeCommand::WindowMinimize, "", Some("1"))
            .await
            .unwrap();
        assert_eq!(kde.run(step).await.unwrap(), KdeOutcome::Sent);
        assert_eq!(*invoked.lock().unwrap(), ["Window Minimize"]);
        let missing = kde
            .prepare(KdeCommand::ShowDesktop, "", None)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            missing.contains("no action named Show Desktop"),
            "{missing}"
        );
        let step = kde.prepare(KdeCommand::Overview, "", None).await.unwrap();
        let error = kde.run(step).await.unwrap_err().to_string();
        assert!(error.contains("uncertain"), "{error}");
    }
}
