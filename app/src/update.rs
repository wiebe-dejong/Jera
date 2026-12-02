//! De updater. Bij de start haalt Jera.app de nieuwste versie bij GitHub Releases, controleert
//! die, zet hem op de plek van de oude en start opnieuw. Lukt er iets niet, dan start de versie
//! die er staat. `app/uitbrengen.sh` brengt een versie uit.

use std::{path::Path, process::Command, time::Duration};

use self_update::backends::github::{Update, UpdateBuilder};

/// De versie van deze build, uit `Cargo.toml`.
pub const VERSIE: &str = env!("CARGO_PKG_VERSION");

/// De publieke helft van de sleutel waarmee `uitbrengen.sh` een release ondertekent.
const SLEUTEL: self_update::VerifyingKey = *include_bytes!("../update.pub");

/// Hoe lang de vraag naar de nieuwste versie mag duren: zo lang wacht de start hooguit zonder
/// internet.
const VRAAG: Duration = Duration::from_secs(3);
/// Hoe lang het ophalen van een nieuwe versie mag duren.
const OPHALEN: Duration = Duration::from_secs(120);

/// Zet een nieuwere versie neer en start die. Draait voor het venster opent, dus er is nog geen
/// sessie die een herstart kan breken. De test-Jera (een debug-build) doet niets.
pub fn bij_start() {
    if cfg!(debug_assertions) {
        return;
    }
    // Ook een panic in de updater mag de start niet tegenhouden.
    match std::panic::catch_unwind(haal) {
        Ok(Ok(false)) | Err(_) => {}
        Ok(Ok(true)) => {
            // Keert alleen terug als het starten mislukt; dan draait deze versie door.
            let Err(fout) = self_update::restart::restart();
            eprintln!("jera: herstart na update: {fout}");
        }
        Ok(Err(fout)) => eprintln!("jera: geen update: {fout}"),
    }
}

/// Haalt een nieuwere versie op en zet hem neer. `true` als Jera.app vervangen is.
fn haal() -> self_update::Result<bool> {
    let Some(nieuw) = updater(VRAAG).build()?.is_update_available()? else {
        return Ok(false);
    };
    let versie = nieuw.version().to_string();
    let status = updater(OPHALEN)
        // De nieuwe build moet hier draaien en zijn eigen versie noemen voor hij de oude vervangt.
        .verify_binary(move |app: &Path| {
            let uit = Command::new(app.join("Contents/MacOS/Jera")).arg("--version").output()?;
            if String::from_utf8_lossy(&uit.stdout).trim() == versie {
                Ok(())
            } else {
                Err(self_update::Error::verification_rejected("de nieuwe build start niet"))
            }
        })
        .build()?
        .update()?;
    Ok(status.is_updated())
}

/// De updater: de release van `uitbrengen.sh` bij GitHub, met de handtekening en het
/// controlegetal gecontroleerd, in de plaats van de Jera.app waarin deze build draait.
fn updater(wacht: Duration) -> UpdateBuilder {
    let mut updater = Update::configure();
    updater
        .repo_owner("wiebe-dejong")
        .repo_name("Jera")
        .bin_name("jera")
        .current_version(VERSIE)
        .bundle_path_in_archive("Jera.app")
        .verifying_keys([SLEUTEL])
        .unattended()
        .timeout(wacht);
    updater
}
